// Ported from starfish-rs crates/net/src/{loader,router,resolve}.rs @ a905b2d (MIT, Copyright (c) 2026 bwikbs).
//! Loads what a page asks for. The page is not trusted: all that it names is read here, within the limits of the page.

use std::path::{Component, Path};

use starfish_dom::{Document, NodeId};
use starfish_url::{Url, decode_data};

use crate::charset::decode_html;
use crate::files::read;

/// The limit of the text of all sheets of a page, in bytes. That of `<style>` counts, but is never left out.
pub const MAX_PAGE_SHEETS: u64 = 8 * 1024 * 1024;
/// The limit of one image, in bytes.
pub const MAX_IMAGE_FILE: u64 = 64 * 1024 * 1024;
/// The limit of all bytes read for images of a page. Those that failed count, too.
pub const MAX_PAGE_FILES: u64 = 256 * 1024 * 1024;

/// How many files and `data:` URLs a page may ask for. Those that failed count, too.
pub const MAX_PAGE_REQUESTS: u32 = 5000;
/// A `<base>` that is longer is as one from which nothing can be loaded. No file has a longer path, each of its bytes
/// escaped, and all addresses after it take its length.
const MAX_BASE: usize = 3 * 4096;

/// Loads what a page asks for. It holds what is left of the page's limits, so each page needs one of its own.
#[derive(Debug)]
pub struct Loader {
    page: Url,
    requests: u32,
    /// How many bytes of sheets the page may still have. One that is larger is as a missing one, and takes nothing.
    pub(crate) text: u64,
    /// And of images. One that goes over it leaves nothing for those after it.
    pub(crate) images: u64,
}

#[derive(Debug)]
pub(crate) struct Resource {
    /// What the addresses in it start from.
    pub url: Url,
    pub content_type: Option<String>,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind { Sheet, Image }

impl Loader {
    pub fn new(page: Url) -> Loader {
        Loader { page, requests: MAX_PAGE_REQUESTS, text: MAX_PAGE_SHEETS, images: MAX_PAGE_FILES }
    }

    pub(crate) fn page(&self) -> &Url {
        &self.page
    }

    /// Whether the page may ask for nothing more.
    pub(crate) fn is_spent(&self) -> bool {
        self.requests == 0
    }

    /// The only way to what a page names. `kind` decides the limit, and which type will do. The error is a message for people.
    pub(crate) fn get(&mut self, url: &Url, kind: Kind) -> Result<Resource, String> {
        self.requests = self.requests.checked_sub(1).ok_or("the page asks for too much")?;
        let (max, left) = match kind {
            Kind::Sheet => (self.text, &mut self.text),
            Kind::Image => (MAX_IMAGE_FILE, &mut self.images),
        };
        let (content_type, bytes) = match url {
            Url::File(path) => {
                if !self.page.is_file() {
                    return Err("only a page that is a file may read one".to_string());
                }
                // The name as it is written, with its escapes, tells the type of a file.
                if kind == Kind::Sheet && !path.to_ascii_lowercase().ends_with(".css") {
                    return Err("the name of a style sheet ends with .css".to_string());
                }
                let path = url.to_path().ok_or("no file can have this name")?;
                (None, read(&path, max, left).ok_or("it is no file that can be read, or too large")?)
            }
            Url::Data(rest) => {
                let (media_type, bytes) = decode_data(rest).ok_or("the data: URL is malformed")?;
                let is_css = media_type.split(';').next().unwrap_or("").trim_end().eq_ignore_ascii_case("text/css");
                if kind == Kind::Sheet && !is_css {
                    return Err(format!("{media_type} is no style sheet"));
                }
                let len = bytes.len() as u64;
                let fits = len <= max.min(*left);
                if len <= max {
                    *left = left.saturating_sub(len);
                }
                if !fits {
                    return Err("it is too large".to_string());
                }
                (Some(media_type), bytes)
            }
            Url::Http { .. } => return Err("nothing is loaded over http:".to_string()),
        };
        Ok(Resource { url: url.clone(), content_type, bytes })
    }
}

/// The document that the command line names by `input`, a path or a `file:` URL, and the loader for what it asks for. The
/// user is trusted: it can be a pipe or a device, too. The error is a message for people.
pub fn load_page(input: &str) -> Result<(String, Loader), String> {
    let has_scheme = |scheme: &str| input.get(..scheme.len()).is_some_and(|start| start.eq_ignore_ascii_case(scheme));
    if has_scheme("http:") || has_scheme("https:") {
        return Err(format!("reading {input}: only files can be read, nothing over the network"));
    }
    let named = if has_scheme("file:") {
        let path = Url::parse(input, None).and_then(|url| url.to_path());
        Some(path.ok_or_else(|| format!("reading {input}: it is not the address of a file on this computer"))?)
    } else {
        None
    };
    let path = named.as_deref().unwrap_or(Path::new(input));
    let failed = |e: std::io::Error| format!("reading {input}: {e}");
    let html = decode_html(&std::fs::read(path).map_err(failed)?, None, true);
    let mut absolute = if path.is_absolute() { path.to_path_buf() } else { std::env::current_dir().map_err(failed)?.join(path) };
    // The system has followed a link before a `..`, which `from_path` takes away as text.
    if let (Some(folder), Some(name)) = (absolute.parent(), absolute.file_name())
        && folder.components().any(|part| part == Component::ParentDir)
    {
        absolute = folder.canonicalize().map_err(failed)?.join(name);
    }
    let page = Url::from_path(&absolute).ok_or_else(|| format!("reading {input}: its path is no URL"))?;
    Ok((html, Loader::new(page)))
}

/// The elements of a page in document order, without those in a `<template>`. Each with whether it is one of SVG, where a
/// `<link>` or `<base>` is none of HTML.
pub(crate) fn elements(doc: &Document) -> Vec<(NodeId, bool)> {
    let mut found = Vec::new();
    let mut stack = vec![(doc.root(), false)];
    while let Some((id, in_svg)) = stack.pop() {
        let tag = doc.tag_name(id);
        if tag.is_some() {
            found.push((id, in_svg));
        }
        if tag != Some("template") {
            let holds_svg = match tag {
                Some("svg") => true,
                Some("desc" | "foreignobject" | "title") => false,
                _ => in_svg,
            };
            stack.extend(doc.children(id).into_iter().rev().map(|c| (c, holds_svg)));
        }
    }
    found
}

/// The first `<base href>`, and what the addresses after it start from. Those before it start from the page, as Chrome loads
/// them before it gets there.
pub(crate) fn find_base(doc: &Document, page: &Url) -> Option<(NodeId, Option<Url>)> {
    let is_base = |(id, in_svg): &(NodeId, bool)| !in_svg && doc.tag_name(*id) == Some("base");
    let mut hrefs = elements(doc).into_iter().filter(is_base).filter_map(|(id, _)| Some((id, doc.get_attribute(id, "href")?)));
    hrefs.next().map(|(id, href)| (id, page.base(href).filter(|url| url.to_string().len() <= MAX_BASE)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FontPaths, Pixmap, load_fonts, render};
    use starfish_font::DEFAULT_REGULAR_PATH;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("starfish-loader-{}-{name}", std::process::id()));
        std::fs::create_dir_all(folder.join("sub")).unwrap();
        folder
    }

    fn loader(folder: &Path) -> Loader {
        Loader::new(Url::from_path(&folder.join("page.html")).unwrap())
    }

    /// The page is one from a `data:` URL, as there.
    fn data_loader() -> Loader {
        Loader::new(Url::parse("data:text/html,", None).unwrap())
    }

    fn get(loader: &mut Loader, url: &str, kind: Kind) -> Result<Vec<u8>, String> {
        let page = loader.page().clone();
        let url = Url::parse(url, Some(&page)).ok_or("no URL")?;
        let resource = loader.get(&url, kind)?;
        assert_eq!(resource.url, url);
        Ok(resource.bytes)
    }

    fn draw(html: &str, width: f32, loader: &mut Loader) -> Pixmap {
        let fonts = load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, ..FontPaths::default() }).unwrap();
        render(html, None, width, Some(loader), &fonts)
    }

    /// 2 x 2 pixels: red, green, blue, white.
    fn px_png() -> Vec<u8> {
        let rgba = [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255];
        starfish_png::encode_rgba8(2, 2, &rgba).unwrap()
    }

    fn escaped(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("%{b:02X}")).collect()
    }

    const PX_BASE64: &str =
        "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAEklEQVR4nGP4z8DwHwyBNBgAAEnICff5q7YNAAAAAElFTkSuQmCC";

    fn has_color(pixmap: &Pixmap, test: impl Fn(u8, u8, u8) -> bool) -> bool {
        let pixels = (0..pixmap.height()).flat_map(|y| (0..pixmap.width()).map(move |x| (x, y)));
        pixels.into_iter().any(|(x, y)| pixmap.pixel(x, y).is_some_and(|[r, g, b, _]| test(r, g, b)))
    }

    // From starfish-rs crates/net/src/{resolve,loader,router,data}.rs @ a905b2d.

    #[test]
    fn relative_path_becomes_cwd_joined_file_url() {
        // The tests run in the folder of the crate.
        let (html, loader) = load_page("Cargo.toml").unwrap();
        assert!(html.starts_with("[package]"));
        let path = std::env::current_dir().unwrap().join("Cargo.toml");
        assert_eq!(loader.page().to_path(), Some(path));
        assert!(loader.page().to_string().starts_with("file:///"));
    }

    #[test]
    fn absolute_path_becomes_file_url() {
        let folder = folder("absolute");
        std::fs::write(folder.join("page 1%.html"), "x").unwrap();
        let path = folder.join("page 1%.html");
        let (html, loader) = load_page(path.to_str().unwrap()).unwrap();
        assert_eq!((html.as_str(), loader.page().to_path()), ("x", Some(path)));
        assert!(loader.page().to_string().ends_with("/page%201%25.html"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn local_loader_reads_temp_file() {
        let folder = folder("reads");
        std::fs::write(folder.join("hello.css"), "hi there").unwrap();
        let url = format!("file://{}/hello.css", folder.display());
        assert_eq!(get(&mut loader(&folder), &url, Kind::Sheet).unwrap(), b"hi there");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn local_loader_missing_file_is_not_found() {
        let folder = folder("not-found");
        let message = get(&mut loader(&folder), "nope.css", Kind::Sheet).unwrap_err();
        assert!(message.starts_with("it is no file"), "{message}");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn unsupported_scheme_is_rejected() {
        assert_eq!(get(&mut data_loader(), "ftp://h/x", Kind::Image), Err("no URL".to_string()));
        // Until there is something to load it with.
        let message = get(&mut data_loader(), "http://h/x", Kind::Image).unwrap_err();
        assert!(message.ends_with("http:"), "{message}");
    }

    #[test]
    fn file_scheme_routes_to_local() {
        let folder = folder("routes");
        std::fs::write(folder.join("r.txt"), "local-bytes").unwrap();
        assert_eq!(get(&mut loader(&folder), "r.txt", Kind::Image).unwrap(), b"local-bytes");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn data_scheme_routes_to_data() {
        assert_eq!(get(&mut data_loader(), "data:,hi", Kind::Image).unwrap(), b"hi");
    }

    /// `over_cap_is_bad_data_url` there. The limits are those of files.
    #[test]
    fn data_urls_have_the_limits_of_files() {
        let mut loader = data_loader();
        (loader.text, loader.images) = (3, 3);
        assert!(get(&mut loader, "data:text/css,a{}b", Kind::Sheet).is_err());
        assert_eq!(loader.text, 3);
        assert!(get(&mut loader, "data:text/css,a{}", Kind::Sheet).is_ok());
        assert_eq!((loader.text, loader.images), (0, 3));
        assert!(get(&mut loader, "data:,a", Kind::Image).is_ok());
        assert_eq!(loader.images, 2);
        // It leaves nothing for a smaller one.
        assert!(get(&mut loader, "data:,abc", Kind::Image).is_err());
        assert_eq!(loader.images, 0);
        assert!(get(&mut loader, "data:,a", Kind::Image).is_err());
        // One that is too large in itself takes nothing.
        let mut loader = data_loader();
        let large = Url::Data(format!(",{}", "a".repeat(MAX_IMAGE_FILE as usize + 1)));
        assert!(loader.get(&large, Kind::Image).is_err());
        assert_eq!(loader.images, MAX_PAGE_FILES);
    }

    // From starfish-rs crates/paint/src/lib.rs @ a905b2d.

    #[test]
    fn render_document_relative_img_resolves_and_loads() {
        let folder = folder("relative");
        std::fs::write(folder.join("px.png"), px_png()).unwrap();
        let html = "<style>body{margin:0} img{display:block}</style><img src='px.png' width='4' height='4'>";
        let pm = draw(html, 50.0, &mut loader(&folder));
        let corners = [(0, 0), (3, 0), (0, 3), (3, 3)].map(|(x, y)| pm.pixel(x, y).unwrap());
        assert_eq!(corners, [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [255; 4]]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn render_document_subdir_img_resolves() {
        let folder = folder("subdir");
        std::fs::write(folder.join("sub/px.png"), px_png()).unwrap();
        let html = "<style>body{margin:0} img{display:block}</style><img src='sub/px.png' width='4' height='4'>";
        assert_eq!(draw(html, 50.0, &mut loader(&folder)).pixel(0, 0), Some([255, 0, 0, 255]));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn data_img_renders_pixels() {
        for src in [format!("data:image/png;base64,{PX_BASE64}"), format!("data:image/png,{}", escaped(&px_png()))] {
            let html = format!("<style>body{{margin:0}} img{{display:block}}</style><img src='{src}' width='4' height='4'>");
            let pm = draw(&html, 50.0, &mut data_loader());
            let corners = [(0, 0), (3, 0), (0, 3), (3, 3)].map(|(x, y)| pm.pixel(x, y).unwrap());
            assert_eq!(corners, [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [255; 4]], "{src}");
        }
    }

    #[test]
    fn data_css_link_applies_plain() {
        let html = "<link rel='stylesheet' href='data:text/css,p{color:blue}'><p>hi</p>";
        assert!(has_color(&draw(html, 200.0, &mut data_loader()), |r, g, b| b > 120 && r < 80 && g < 80));
    }

    #[test]
    fn data_css_link_applies_base64() {
        let html = "<link rel='stylesheet' href='data:text/css;base64,cHtjb2xvcjpibHVlfQ=='><p>hi</p>";
        assert!(has_color(&draw(html, 200.0, &mut data_loader()), |r, g, b| b > 120 && r < 80 && g < 80));
    }

    #[test]
    fn malformed_data_subresources_no_panic() {
        let html = "<link rel='stylesheet' href='data:text/plain'><style>p{color:green}</style><p>hi</p>
            <img src='data:image/png;base64,@@@' width='10' height='10'>";
        assert!(has_color(&draw(html, 200.0, &mut data_loader()), |r, g, b| g > 120 && r < 80 && b < 80));
    }

    // Not from there.

    #[test]
    fn what_the_command_line_can_name() {
        let folder = folder("command");
        std::fs::write(folder.join("a b.html"), "x").unwrap();
        let path = folder.display();
        for input in [format!("file://{path}/a%20b.html"), format!("FILE:{path}/sub/../a b.html?x#y"), format!("file://localhost{path}/a b.html")] {
            let (html, loader) = load_page(&input).unwrap();
            assert_eq!((html.as_str(), loader.page().to_path()), ("x", Some(folder.join("a b.html"))), "{input}");
        }
        for (input, message) in [
            ("http://h/", "only files can be read, nothing over the network"),
            ("HTTPS://h/", "only files can be read, nothing over the network"),
            ("file://h/a", "it is not the address of a file on this computer"),
            ("file:///a%2Fb", "it is not the address of a file on this computer"),
        ] {
            assert_eq!(load_page(input).unwrap_err(), format!("reading {input}: {message}"));
        }
        for input in ["file:///nonexistent.html", "/nonexistent.html", "data:,x", ""] {
            assert!(load_page(input).unwrap_err().starts_with(&format!("reading {input}: ")), "{input}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_page_is_read_by_its_encoding() {
        let folder = folder("encoding");
        let path = folder.join("page.html");
        for (bytes, html) in [
            (&b"<p>caf\xE9"[..], "<p>caf\u{E9}"),
            ("<p>caf\u{E9}".as_bytes(), "<p>caf\u{E9}"),
            ("<meta charset=latin1>\u{E9}".as_bytes(), "<meta charset=latin1>\u{C3}\u{A9}"),
            (b"\xFF\xFEa\0\x5C\xD5", "a\u{D55C}"),
        ] {
            std::fs::write(&path, bytes).unwrap();
            assert_eq!(load_page(path.to_str().unwrap()).unwrap().0, html);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_link_before_dots_is_followed() {
        let folder = folder("links").canonicalize().unwrap();
        std::fs::create_dir_all(folder.join("real/in")).unwrap();
        for name in ["real/page.html", "real/in/page.html", "page.html"] {
            std::fs::write(folder.join(name), name).unwrap();
        }
        std::os::unix::fs::symlink("real/in", folder.join("in")).unwrap();
        std::os::unix::fs::symlink("real/page.html", folder.join("one.html")).unwrap();
        // The page that is read, and where it says it is: only `..` changes how it is written.
        for (input, html, page) in [
            ("in/../page.html", "real/page.html", "real/page.html"),
            ("in/../in/page.html", "real/in/page.html", "real/in/page.html"),
            ("sub/../page.html", "page.html", "page.html"),
            ("in/page.html", "real/in/page.html", "in/page.html"),
            ("one.html", "real/page.html", "one.html"),
            ("sub/../one.html", "real/page.html", "one.html"),
        ] {
            let (found, loader) = load_page(&folder.join(input).display().to_string()).unwrap();
            assert_eq!((found.as_str(), loader.page().to_path()), (html, Some(folder.join(page))), "{input}");
        }
        for input in ["in/..", "in/", "in/../", "page.html/"] {
            assert!(load_page(&folder.join(input).display().to_string()).is_err(), "{input}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// PLAN-M3, 2.1: a page from elsewhere reads no file, whatever way it names it.
    #[test]
    fn only_a_file_reads_files() {
        let folder = folder("rights");
        std::fs::write(folder.join("r.css"), "body{background:#ff0000}").unwrap();
        std::fs::write(folder.join("page.html"), "").unwrap();
        let at = format!("file://{}", folder.display());
        let html = format!(
            "<link rel=stylesheet href='{at}/r.css'><style>@import '{at}/r.css';</style><base href='{at}/'>
            <link rel=stylesheet href=r.css><link rel=stylesheet href='data:text/css,@import &quot;{at}/r.css&quot;'>"
        );
        assert_eq!(draw(&html, 10.0, &mut loader(&folder)).pixel(0, 0), Some([255, 0, 0, 255]));
        for page in ["http://127.0.0.1/", "data:text/html,"] {
            let mut loader = Loader::new(Url::parse(page, None).unwrap());
            assert!(get(&mut loader, &format!("{at}/r.css"), Kind::Sheet).is_err());
            assert_eq!(draw(&html, 10.0, &mut loader).pixel(0, 0), Some([255; 4]), "{page}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_page_has_a_limit_of_requests() {
        let folder = folder("requests");
        for (name, color) in [("a", "#ff0000"), ("b", "#0000ff")] {
            std::fs::write(folder.join(format!("{name}.css")), format!("body{{margin:0;background:{color}}}")).unwrap();
        }
        std::fs::write(folder.join("sub/b.css"), "@import '../b.css';").unwrap();
        let image = format!("data:image/png;base64,{PX_BASE64}");
        // Missing files, wrong types, imports and images count, each once. What there is already is no request.
        let html = |name: &str| {
            format!(
                "<link rel=stylesheet href=a.css><link rel=stylesheet href=no.css><link rel=stylesheet href=a.txt>
                <link rel=stylesheet href='data:text/css,'><style>@import 'no.css'</style><link rel=stylesheet href='{name}'>
                <img src='{image}' style='display:block'><img src='no.png' alt=''><img src='{image}' style='display:block'>"
            )
        };
        let loaded = |name: &str, requests: u32| {
            let mut loader = loader(&folder);
            loader.requests = requests;
            let pm = draw(&html(name), 9.0, &mut loader);
            (pm.pixel(8, 0).unwrap()[2] == 255, pm.pixel(1, 0) == Some([0, 255, 0, 255]), pm.pixel(1, 2) == Some([0, 255, 0, 255]), loader.requests)
        };
        assert_eq!(loaded("b.css", 5), (false, false, false, 0));
        assert_eq!(loaded("b.css", 6), (true, false, false, 0));
        assert_eq!(loaded("b.css", 7), (true, true, true, 0));
        assert_eq!(loaded("b.css", 10), (true, true, true, 2));
        assert_eq!(loaded("sub/b.css", 6), (false, false, false, 0));
        assert_eq!(loaded("sub/b.css", 7), (true, false, false, 0));
        assert_eq!(loader(&folder).requests, 5000);
        // Chrome does not load these.
        let mut loader = loader(&folder);
        draw(&format!("<template><img src='{image}'><link rel=stylesheet href=b.css></template>"), 9.0, &mut loader);
        assert_eq!(loader.requests, 5000);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_base_has_a_limit() {
        for (names, found) in [(MAX_BASE / 2 - 4, true), (MAX_BASE / 2, false)] {
            let doc = starfish_html::parse(&format!("<base href='/{}'>", "a/".repeat(names)));
            let base = find_base(&doc, &Url::parse("file:///a/page.html", None).unwrap()).unwrap().1;
            assert_eq!(base.is_some(), found, "{names}");
        }
    }

    #[test]
    fn a_base_in_a_select_is_for_sheets_and_images() {
        let folder = folder("select");
        std::fs::write(folder.join("sub/x.css"), "body{margin:0;background:#0000ff}img{display:block}select{display:none}").unwrap();
        std::fs::write(folder.join("sub/pic.png"), px_png()).unwrap();
        let html = "<select><base href=sub/></select><link rel=stylesheet href=x.css><img src=pic.png>";
        let pm = draw(html, 9.0, &mut loader(&folder));
        assert_eq!((pm.pixel(0, 0), pm.pixel(8, 0)), (Some([255, 0, 0, 255]), Some([0, 0, 255, 255])));
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Each as in Chrome. The page is `file:///a/page.html`.
    #[test]
    fn which_base_counts() {
        let sub = "<base href=sub/>";
        for (html, expected) in [
            (sub.to_string(), Some("file:///a/sub/")),
            (format!("<base>{sub}"), Some("file:///a/sub/")),
            (format!("<base target=x>{sub}"), Some("file:///a/sub/")),
            (format!("{sub}<base href=other/>"), Some("file:///a/sub/")),
            (format!("<base href>{sub}"), Some("file:///a/page.html")),
            (format!("<base href='data:,x'>{sub}"), Some("file:///a/page.html")),
            (format!("<base href='https://h/'>{sub}"), Some("nowhere")),
            (format!("<body><div>{sub}"), Some("file:///a/sub/")),
            (format!("<svg><desc>{sub}"), Some("file:///a/sub/")),
            (format!("<svg>{sub}"), None),
            (format!("<template>{sub}"), None),
            (format!("<!--{sub}"), None),
        ] {
            let page = Url::parse("file:///a/page.html", None).unwrap();
            let base = find_base(&starfish_html::parse(&html), &page);
            let base = base.map(|(_, url)| url.map_or("nowhere".to_string(), |url| url.to_string()));
            assert_eq!(base.as_deref(), expected, "{html}");
        }
    }

    /// Chrome loads what is before it from the folder of the page.
    #[test]
    fn a_base_is_for_what_comes_after_it() {
        let folder = folder("base");
        for (name, color) in [("", [255, 0, 0, 255]), ("sub/", [0, 0, 255, 255])] {
            std::fs::write(folder.join(name).join("p.png"), starfish_png::encode_rgba8(1, 1, &color).unwrap()).unwrap();
            let css = format!("body{{margin:0;background:rgb({},{},{})}}", color[0], color[1], color[2]);
            std::fs::write(folder.join(name).join("s.css"), css).unwrap();
        }
        let (image, link, base) = ("<img src=p.png width=9 height=9 style='display:block'>", "<link rel=stylesheet href=s.css>", "<base href=sub/>");
        let style = "<style>@import 's.css';</style>";
        let (red, blue) = (Some([255, 0, 0, 255]), Some([0, 0, 255, 255]));
        for (html, first, second, page) in [
            (format!("{link}{image}{base}{image}"), red, blue, red),
            (format!("{image}{base}{link}{image}"), red, blue, blue),
            (format!("{style}{base}{image}{image}"), blue, blue, red),
            (format!("{base}{style}{image}{image}"), blue, blue, blue),
            // With one that cannot be loaded from, only what is absolute is loaded.
            (format!("<base href='https://h/'>{link}{image}<link rel=stylesheet href='file://{}/s.css'>", folder.display()), red, red, red),
        ] {
            let pm = draw(&html, 50.0, &mut loader(&folder));
            let expected = if html.contains("https") { (Some([0x80, 0x80, 0x80, 255]), page, page) } else { (first, second, page) };
            assert_eq!((pm.pixel(0, 0), pm.pixel(5, 13), pm.pixel(40, 5)), expected, "{html}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
