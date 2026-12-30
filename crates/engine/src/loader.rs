// Ported from starfish-rs crates/net/src/{loader,router,resolve}.rs @ a905b2d (MIT, Copyright (c) 2026 bwikbs).
//! Loads what a page asks for. The page is not trusted: all that it names is read here, within the limits of the page.

use std::net::IpAddr;
use std::path::{Component, Path};
use std::time::{Duration, Instant};

use starfish_dom::{Document, NodeId};
use starfish_http::{Failed, Limits, Response, is_public};
use starfish_url::{Url, decode_data};

use crate::charset::decode_html;
use crate::files::read;

/// The limit of the text of all sheets of a page, in bytes, as they came and as UTF-8. That of `<style>` counts, but is never
/// left out.
pub const MAX_PAGE_SHEETS: u64 = 8 * 1024 * 1024;
/// The limit of a page that a server sends, in bytes, as it came and as UTF-8.
pub const MAX_PAGE_HTML: u64 = 8 * 1024 * 1024;
/// The limit of one image, in bytes.
pub const MAX_IMAGE_FILE: u64 = 64 * 1024 * 1024;
/// The limit of all bytes read for images of a page. Those of one that failed count, too, also what a server sent of it.
pub const MAX_PAGE_FILES: u64 = 256 * 1024 * 1024;
/// The limit of the file of one font, in bytes.
pub const MAX_FONT_FILE: u64 = 8 * 1024 * 1024;
/// The limit of all bytes read for fonts of a page, which count as those of images.
pub const MAX_PAGE_FONTS: u64 = 16 * 1024 * 1024;

/// How many files, `data:` and `http:` URLs a page may ask for. Those that failed count, too, and each redirect.
pub const MAX_PAGE_REQUESTS: u32 = 5000;
/// As in Chrome.
const MAX_REDIRECTS: u32 = 20;
/// How long an address may take, with all its redirects.
const MAX_REQUEST_TIME: Duration = Duration::from_secs(10);
/// How long all that a page asks of servers may take, from the first of it on.
const MAX_PAGE_TIME: Duration = Duration::from_secs(30);
/// A `<base>` that is longer is as one from which nothing can be loaded. No file has a longer path, each of its bytes
/// escaped, and all addresses after it take its length.
const MAX_BASE: usize = 3 * 4096;

/// What a page or a sheet may ask for, besides `data:` and what is on the internet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rights {
    pub files: bool,
    /// What servers on this computer and in a private network have.
    pub private: bool,
}

/// Loads what a page asks for. It holds what is left of the page's limits, so each page needs one of its own.
#[derive(Debug)]
pub struct Loader {
    page: Url,
    /// Those of the page itself. A sheet has its own.
    pub(crate) rights: Rights,
    /// What the server said of the page. It is 200 for a file.
    status: u16,
    /// When servers are asked for nothing more.
    until: Option<Instant>,
    pub(crate) requests: u32,
    /// How many bytes the page itself may have, if it is from a server.
    html: u64,
    /// How many bytes of sheets the page may still have. One that is larger is as a missing one, and takes nothing, unless
    /// it is only its text that is.
    pub(crate) text: u64,
    /// And of images. One that goes over it leaves nothing for those after it.
    pub(crate) images: u64,
    /// And of fonts, in the same way.
    pub(crate) fonts: u64,
}

#[derive(Debug)]
pub(crate) struct Resource {
    /// What the addresses in it start from.
    pub url: Url,
    pub content_type: Option<String>,
    pub bytes: Vec<u8>,
    /// For what it imports.
    pub rights: Rights,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind { Page, Sheet, Image, Font }

impl Loader {
    /// A `page` from a server may reach only the internet, as nothing says here where the server is. `load_page` knows it.
    pub fn new(page: Url) -> Loader {
        let rights = Rights { files: page.is_file(), private: !matches!(page, Url::Http { .. }) };
        let (requests, html, text) = (MAX_PAGE_REQUESTS, MAX_PAGE_HTML, MAX_PAGE_SHEETS);
        let (images, fonts) = (MAX_PAGE_FILES, MAX_PAGE_FONTS);
        Loader { page, rights, status: 200, until: None, requests, html, text, images, fonts }
    }

    /// What the server said of the page, if that is an error. The page is what it sent with it.
    pub fn error_status(&self) -> Option<u16> {
        Some(self.status).filter(|status| !is_success(*status))
    }

    pub(crate) fn page(&self) -> &Url {
        &self.page
    }

    /// Whether the page may ask for nothing more.
    pub(crate) fn is_spent(&self) -> bool {
        self.requests == 0
    }

    /// The only way to what a page names. `kind` decides the limit, and which type will do, and `rights` are of what
    /// names it. The error is a message for people.
    pub(crate) fn get(&mut self, url: &Url, kind: Kind, rights: Rights) -> Result<Resource, String> {
        let (content_type, bytes) = match url {
            Url::Http { .. } => return self.get_http(url, kind, rights, starfish_http::get),
            Url::File(path) => {
                self.count_request()?;
                if !rights.files {
                    return Err("only a page that is a file may read one, and its own sheets".to_string());
                }
                // The name as it is written, with its escapes, tells the type of a file.
                if kind == Kind::Sheet && !path.to_ascii_lowercase().ends_with(".css") {
                    return Err("the name of a style sheet ends with .css".to_string());
                }
                let path = url.to_path().ok_or("no file can have this name")?;
                let (max, left) = self.left(kind);
                (None, read(&path, max, left).ok_or("it is no file that can be read, or too large")?)
            }
            Url::Data(rest) => {
                self.count_request()?;
                let (media_type, bytes) = decode_data(rest).ok_or("the data: URL is malformed")?;
                let is_css = media_type.split(';').next().unwrap_or("").trim_end().eq_ignore_ascii_case("text/css");
                if kind == Kind::Sheet && !is_css {
                    return Err(format!("{media_type} is no style sheet"));
                }
                let len = bytes.len() as u64;
                let (max, left) = self.left(kind);
                let fits = len <= max.min(*left);
                if len <= max {
                    *left = left.saturating_sub(len);
                }
                if !fits {
                    return Err("it is too large".to_string());
                }
                (Some(media_type), bytes)
            }
        };
        Ok(Resource { url: url.clone(), content_type, bytes, rights })
    }

    fn count_request(&mut self) -> Result<(), String> {
        self.requests = self.requests.checked_sub(1).ok_or("the page asks for too much")?;
        Ok(())
    }

    /// How large one of this `kind` can be, and what is left for all of them.
    fn left(&mut self, kind: Kind) -> (u64, &mut u64) {
        match kind {
            Kind::Page => (MAX_PAGE_HTML, &mut self.html),
            Kind::Sheet => (self.text, &mut self.text),
            Kind::Image => (MAX_IMAGE_FILE, &mut self.images),
            Kind::Font => (MAX_FONT_FILE, &mut self.fonts),
        }
    }

    /// Follows redirects, with all checks for each. `fetch` is `starfish_http::get`, but in tests.
    fn get_http(
        &mut self,
        url: &Url,
        kind: Kind,
        rights: Rights,
        mut fetch: impl FnMut(&str, u16, &str, &Limits) -> Result<(Response, IpAddr), Failed>,
    ) -> Result<Resource, String> {
        let now = Instant::now();
        let until = *self.until.get_or_insert(now + MAX_PAGE_TIME);
        let (max, left) = self.left(kind);
        let mut limits = Limits { body: max.min(*left), until: until.min(now + MAX_REQUEST_TIME), public_only: !rights.private };
        let (mut next, mut place) = (Some(url.clone()), String::new());
        // Whether another server than that of the page had to do with it.
        let mut is_foreign = false;
        for _ in 0..=MAX_REDIRECTS {
            let Some(url @ Url::Http { host, port, target }) = &next else {
                return Err(format!("it redirects to {:?}, which cannot be loaded", place.chars().take(200).collect::<String>()));
            };
            self.count_request()?;
            let result = fetch(host, *port, target, &limits);
            // Also of one that is of no use, else a page could have a server send without an end.
            let received = result.as_ref().map_or_else(|failed| failed.received, |(response, _)| response.body.len() as u64);
            let (_, left) = self.left(kind);
            *left = left.saturating_sub(received);
            let (response, address) = result.map_err(|failed| failed.message)?;
            // Else a server on the internet could send us to one in the network around us.
            limits.public_only |= is_public(address);
            // The page decides, also for a sheet of another server.
            is_foreign |= origin(url) != origin(&self.page);
            if kind == Kind::Font && is_foreign && !self.may_use(response.allow_origin.as_deref()) {
                return Err("the server does not let this page use it".to_string());
            }
            if let Some(location) = response.location {
                next = Url::parse(&location, Some(url));
                place = location;
                continue;
            }
            let rights = Rights { files: false, private: !limits.public_only };
            match kind {
                Kind::Page => (self.rights, self.status) = (rights, response.status),
                Kind::Font if !is_success(response.status) => return Err(format!("the server answered {}", response.status)),
                Kind::Sheet if response.status >= 400 => return Err(format!("the server answered {}", response.status)),
                Kind::Sheet if !response.content_type.as_deref().is_none_or(is_css) => return Err("it is no style sheet".to_string()),
                _ => {}
            }
            return Ok(Resource { url: url.clone(), content_type: response.content_type, bytes: response.body, rights });
        }
        Err("it redirects too often".to_string())
    }

    /// Whether a server says so to the page, which is of another one (<https://fetch.spec.whatwg.org/#cors-check>).
    // shortcut: a page is not named to the server, as Chrome does by `Origin`; do it if one answers only then.
    fn may_use(&self, allowed: Option<&str>) -> bool {
        allowed.is_some_and(|allowed| allowed == "*" || allowed == origin(&self.page).as_deref().unwrap_or("null"))
    }
}

/// The scheme, host and port. `None` for a page that is not of a server.
fn origin(url: &Url) -> Option<String> {
    let Url::Http { host, port, .. } = url else { return None };
    Some(if *port == 80 { format!("http://{host}") } else { format!("http://{host}:{port}") })
}

fn is_success(status: u16) -> bool {
    (200..300).contains(&status)
}

/// Of a `Content-Type`.
fn is_css(content_type: &str) -> bool {
    content_type.split([' ', '\t', ';', '(']).next().is_some_and(|name| name.eq_ignore_ascii_case("text/css"))
}

/// The document that the command line names by `input`, a path or a `file:` or `http:` URL, and the loader for what it asks
/// for. The user is trusted: it can be a pipe or a device, too. The error is a message for people.
pub fn load_page(input: &str) -> Result<(String, Loader), String> {
    let has_scheme = |scheme: &str| input.get(..scheme.len()).is_some_and(|start| start.eq_ignore_ascii_case(scheme));
    if has_scheme("https:") {
        return Err(format!("reading {input}: https: is not supported, only http: and files"));
    }
    if has_scheme("http:") {
        let url = Url::parse(input, None).ok_or_else(|| format!("reading {input}: it is no address that can be loaded"))?;
        let mut loader = Loader::new(url.clone());
        // What the user names can be anywhere.
        loader.rights.private = true;
        let page = loader.get(&url, Kind::Page, loader.rights).map_err(|e| format!("reading {input}: {e}"))?;
        // The time for what is in it starts anew.
        loader.until = None;
        loader.page = page.url;
        let html = decode_html(&page.bytes, page.content_type.as_deref(), false);
        if html.len() as u64 > MAX_PAGE_HTML {
            return Err(format!("reading {input}: its text is too large"));
        }
        return Ok((html, loader));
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
    use std::io::{Read, Write};
    use std::net::{Ipv4Addr, TcpListener};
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
        let resource = loader.get(&url, kind, loader.rights)?;
        assert_eq!(resource.url, url);
        Ok(resource.bytes)
    }

    fn draw(html: &str, width: f32, loader: &mut Loader) -> Pixmap {
        let mut fonts = load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, ..FontPaths::default() }).unwrap();
        render(html, None, width, Some(loader), &mut fonts)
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
        assert_eq!(get(&mut data_loader(), "https://h/x", Kind::Image), Err("no URL".to_string()));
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
        (loader.text, loader.images, loader.fonts) = (3, 3, 3);
        assert!(get(&mut loader, "data:,a", Kind::Font).is_ok());
        assert!(get(&mut loader, "data:,abc", Kind::Font).is_err());
        assert_eq!(loader.fonts, 0);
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
        assert!(loader.get(&large, Kind::Image, loader.rights).is_err());
        assert_eq!(loader.images, MAX_PAGE_FILES);
        let mut font = |n: u64| loader.get(&Url::Data(format!(",{}", "a".repeat(n as usize))), Kind::Font, loader.rights).is_ok();
        assert_eq!([MAX_FONT_FILE + 1, MAX_FONT_FILE, MAX_FONT_FILE, 1].map(|n| font(n)), [false, true, true, false]);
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
            ("HTTPS://h/", "https: is not supported, only http: and files"),
            ("HTTP://", "it is no address that can be loaded"),
            ("http://127.1/", "it is no address that can be loaded"),
            ("http://127.0.0.1:22/", "port 22 is for something else than web pages"),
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

    /// A server for these paths, for as long as the process runs. Other paths are a 404 without a body.
    fn serve(answers: Vec<(&'static str, Vec<u8>)>) -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                stream.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
                let (mut request, mut byte) = (Vec::new(), [0]);
                while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|n| n == 1) {
                    request.push(byte[0]);
                }
                let request = String::from_utf8_lossy(&request).into_owned();
                let path = request.split(' ').nth(1).unwrap_or("");
                let answer = answers.iter().find(|(p, _)| *p == path).map(|(_, answer)| answer.clone());
                let _ = stream.write_all(&answer.unwrap_or_else(|| answer_with("404 x", "", b"")));
            }
        });
        port
    }

    fn answer_with(status: &str, header: &str, body: &[u8]) -> Vec<u8> {
        [format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n{header}\r\n\r\n", body.len()).as_bytes(), body].concat()
    }

    fn ok(content_type: &str, body: &[u8]) -> Vec<u8> {
        answer_with("200 OK", &format!("Content-Type: {content_type}"), body)
    }

    fn redirect(location: &str) -> Vec<u8> {
        answer_with("302 x", &format!("Location: {location}"), b"")
    }

    /// The loader of a page on this port, which was asked for.
    fn page_at(port: u16, path: &str) -> (String, Loader) {
        load_page(&format!("http://127.0.0.1:{port}{path}")).unwrap()
    }

    // From starfish-rs crates/net/src/{http,router}.rs and crates/paint/tests/render_over_http.rs @ a905b2d.

    #[test]
    fn http_scheme_routes_to_http() {
        let port = serve(vec![("/x", ok("text/css", b"http-bytes")), ("/", ok("text/html", b"page"))]);
        let folder = folder("http");
        // Also for a page that is a file, as in Chrome.
        for mut loader in [page_at(port, "/").1, loader(&folder)] {
            assert_eq!(get(&mut loader, &format!("http://127.0.0.1:{port}/x"), Kind::Sheet).unwrap(), b"http-bytes");
            assert_eq!(get(&mut loader, &format!("http://localhost:{port}/x"), Kind::Image).unwrap(), b"http-bytes");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn redirect_302_is_followed() {
        let port = serve(vec![("/", redirect("/b")), ("/b", ok("text/plain", b"ok"))]);
        let (html, loader) = page_at(port, "/");
        assert_eq!((html.as_str(), loader.page().to_string()), ("ok", format!("http://127.0.0.1:{port}/b")));
        assert_eq!(loader.requests, MAX_PAGE_REQUESTS - 2);
    }

    /// Also `redirect_final_url_resolves_relative_subresource`.
    #[test]
    fn renders_redirected_page_resolving_relative_css_against_final_url() {
        let port = serve(vec![
            ("/", redirect("/sub/page.html")),
            ("/sub/page.html", ok("text/html", b"<link rel=stylesheet href=theme.css>")),
            ("/sub/theme.css", ok("text/css", b"body{background:#0000ff}")),
            ("/theme.css", ok("text/css", b"body{background:#ff0000}")),
        ]);
        let (html, mut loader) = page_at(port, "/");
        assert_eq!(draw(&html, 10.0, &mut loader).pixel(0, 0), Some([0, 0, 255, 255]));
    }

    #[test]
    fn renders_remote_page_with_http_css_and_image() {
        let html = b"<html><head><link rel='stylesheet' href='theme.css'><style>body{margin:0} img{display:block}</style></head>
            <body><p>hi</p><img src='px.png' width='4' height='4'></body></html>";
        let port = serve(vec![("/", ok("text/html", html)), ("/theme.css", ok("text/css", b"p{color:blue}")), ("/px.png", ok("image/png", &px_png()))]);
        let (html, mut loader) = page_at(port, "/");
        let pm = draw(&html, 200.0, &mut loader);
        assert!(has_color(&pm, |r, g, b| b > 120 && r < 80 && g < 80));
        assert!(has_color(&pm, |r, g, b| r > 200 && g < 80 && b < 80));
        assert_eq!(loader.requests, MAX_PAGE_REQUESTS - 3);
    }

    /// From crates/net/src/http.rs @ 8866dd1.
    #[test]
    fn redirect_loop_is_network_error() {
        let port = serve(vec![("/", ok("text/html", b"")), ("/again", redirect("/again"))]);
        let mut loader = page_at(port, "/").1;
        let before = loader.requests;
        assert_eq!(get(&mut loader, "/again", Kind::Image), Err("it redirects too often".to_string()));
        assert_eq!(before - loader.requests, 1 + MAX_REDIRECTS);
        assert_eq!(load_page(&format!("http://127.0.0.1:{port}/again")).unwrap_err(), format!("reading http://127.0.0.1:{port}/again: it redirects too often"));
    }

    // Not from there.

    const LOCAL: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
    const PUBLIC: IpAddr = IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8));

    fn response(location: Option<&str>) -> Response {
        Response { status: if location.is_some() { 302 } else { 200 }, content_type: None, allow_origin: None, location: location.map(str::to_string), body: b"abc".to_vec() }
    }

    /// Asks for `http://h/0` without a network. Each answer has its address and where it redirects to. Gives what was asked for,
    /// each with the limits.
    fn follow(loader: &mut Loader, answers: &[(IpAddr, Option<&str>)]) -> (Result<String, String>, Vec<(String, Limits)>) {
        let mut asked = Vec::new();
        let url = Url::parse("http://h/0", None).unwrap();
        let result = loader.get_http(&url, Kind::Image, loader.rights, |host, port, target, limits| {
            let (address, location) = answers[asked.len()];
            asked.push((format!("{host}:{port}{target}"), *limits));
            if limits.public_only && !is_public(address) { Err("not public".to_string().into()) } else { Ok((response(location), address)) }
        });
        (result.map(|resource| resource.url.to_string()), asked)
    }

    #[test]
    fn where_redirects_go() {
        for (location, expected) in [
            ("1", "http://h/1"), ("//g:81/1#x", "http://g:81/1"), ("http://g", "http://g/"), ("?x", "http://h/0?x"), ("\\1", "http://h/1"), ("a b", "http://h/a%20b"),
        ] {
            assert_eq!(follow(&mut data_loader(), &[(LOCAL, Some(location)), (LOCAL, None)]).0, Ok(expected.to_string()), "{location}");
        }
        // Not even a page that is a file may go from a server to a file.
        let mut file = Loader::new(Url::parse("file:///a", None).unwrap());
        for location in ["file:///etc/hosts", "data:,x", "https://h/", "about:blank", "http://", "https://h/\x1B[31m"] {
            let (result, asked) = follow(&mut file, &[(LOCAL, Some(location)), (LOCAL, None)]);
            assert_eq!((result, asked.len()), (Err(format!("it redirects to {location:?}, which cannot be loaded")), 1));
        }
        let (result, _) = follow(&mut file, &[(LOCAL, Some(&format!("data:{}", "x".repeat(1000))))]);
        assert!(result.unwrap_err().len() < 300);
        // Each starts from the one before it.
        let (result, asked) = follow(&mut file, &[(LOCAL, Some("/a/b")), (LOCAL, Some("c")), (LOCAL, None)]);
        assert_eq!(result, Ok("http://h/a/c".to_string()));
        assert_eq!(asked.iter().map(|(place, _)| place.as_str()).collect::<Vec<&str>>(), ["h:80/0", "h:80/a/b", "h:80/a/c"]);
    }

    /// 20 are followed, as in Chrome. All of them have the time of one, and each is a request.
    #[test]
    fn redirects_have_limits() {
        for (redirects, fits) in [(20, true), (21, false)] {
            let mut loader = data_loader();
            let start = Instant::now();
            let mut answers = vec![(LOCAL, Some("0")); redirects];
            answers.push((LOCAL, None));
            let (result, asked) = follow(&mut loader, &answers);
            assert_eq!((result.is_ok(), asked.len()), (fits, 21));
            assert_eq!(loader.requests, MAX_PAGE_REQUESTS - 21);
            let until = asked[0].1.until;
            assert!(asked.iter().all(|(_, limits)| limits.until == until));
            assert!((start + MAX_REQUEST_TIME..=Instant::now() + MAX_REQUEST_TIME).contains(&until));
        }
        let mut loader = data_loader();
        loader.requests = 2;
        let (result, asked) = follow(&mut loader, &[(LOCAL, Some("0")); 3]);
        assert_eq!((result, asked.len()), (Err("the page asks for too much".to_string()), 2));
    }

    /// PLAN-M3, 2.2: 10 seconds for each address, and 30 for all.
    #[test]
    fn a_page_has_a_limit_of_time() {
        let mut loader = data_loader();
        assert_eq!(loader.until, None);
        let start = Instant::now();
        assert!(follow(&mut loader, &[(LOCAL, None)]).0.is_ok());
        let until = loader.until.unwrap();
        assert!((start + MAX_PAGE_TIME..=Instant::now() + MAX_PAGE_TIME).contains(&until));
        // Later ones do not move it, and have no more than is left.
        assert!(follow(&mut loader, &[(LOCAL, None)]).0.is_ok());
        assert_eq!(loader.until, Some(until));
        let soon = Instant::now() + Duration::from_secs(1);
        loader.until = Some(soon);
        assert_eq!(follow(&mut loader, &[(LOCAL, None)]).1[0].1.until, soon);
        // When it is over, no server is asked. Files have no such limit.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let folder = folder("late");
        std::fs::write(folder.join("a.css"), "a{}").unwrap();
        let mut loader = self::loader(&folder);
        loader.until = Some(Instant::now());
        let url = format!("http://{}/", listener.local_addr().unwrap());
        assert_eq!(get(&mut loader, &url, Kind::Image), Err("the server took too long".to_string()));
        listener.set_nonblocking(true).unwrap();
        assert!(listener.accept().is_err());
        assert!(get(&mut loader, "a.css", Kind::Sheet).is_ok());
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// The time in which the page came is not taken from what is in it.
    #[test]
    fn the_time_of_a_page_starts_anew_after_it() {
        let port = serve(vec![("/", ok("text/html", b""))]);
        assert_eq!(page_at(port, "/").1.until, None);
    }

    /// PLAN-M3, 2.1.
    #[test]
    fn a_page_from_the_internet_reaches_nothing_here() {
        let mut public = Loader::new(Url::parse("http://h/", None).unwrap());
        assert!(!public.rights.private);
        assert_eq!(follow(&mut public, &[(PUBLIC, None)]).0, Ok("http://h/0".to_string()));
        assert_eq!(follow(&mut public, &[(LOCAL, None)]).0, Err("not public".to_string()));
        assert_eq!(follow(&mut public, &[(PUBLIC, Some("/1")), (LOCAL, None)]).0, Err("not public".to_string()));
        // One from here reaches both, but no server on the internet sends it back.
        let mut local = Loader::new(Url::parse("file:///a", None).unwrap());
        assert!(follow(&mut local, &[(LOCAL, Some("/1")), (LOCAL, Some("/2")), (PUBLIC, None)]).0.is_ok());
        assert_eq!(follow(&mut local, &[(LOCAL, Some("/1")), (PUBLIC, Some("/2")), (LOCAL, None)]).0, Err("not public".to_string()));
        assert!(follow(&mut local, &[(LOCAL, None)]).0.is_ok());

        // Whatever way the page names it, nobody connects.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = listener.local_addr().unwrap().to_string();
        let html = format!(
            "<link rel=stylesheet href='http://{at}/'><style>@import 'http://{at}/a';</style><img src='http://{at}/b'><img src='http://{}/c'>
            <link rel=stylesheet href='data:text/css,@import &quot;http://{at}/d&quot;'><base href='http://{at}/'><img src=e><link rel=stylesheet href=f>
            <style>@font-face{{font-family:G;src:url(g)}}*{{font-family:G,H}}</style><link rel=stylesheet href='data:text/css,@font-face{{font-family:H;src:url(http://{at}/h)}}'>x",
            at.replace("127.0.0.1", "localhost")
        );
        draw(&html, 10.0, &mut public);
        listener.set_nonblocking(true).unwrap();
        assert!(listener.accept().is_err());
        // They were all asked for.
        assert_eq!(public.requests, MAX_PAGE_REQUESTS - 4 - 8 - 3);
    }

    #[test]
    fn a_page_is_from_where_its_last_address_is() {
        let url = Url::parse("http://h/0", None).unwrap();
        for (address, is_from_internet) in [(LOCAL, false), (PUBLIC, true)] {
            let mut loader = data_loader();
            loader.get_http(&url, Kind::Page, loader.rights, |_, _, _, _| Ok((response(None), address))).unwrap();
            assert_eq!(loader.rights, Rights { files: false, private: !is_from_internet });
        }
        // What is in a page does not change where the page is from.
        let mut loader = data_loader();
        assert!(follow(&mut loader, &[(PUBLIC, None)]).0.is_ok());
        assert!(loader.rights.private);
        let port = serve(vec![("/", ok("text/html", b""))]);
        assert!(page_at(port, "/").1.rights.private);
    }

    /// A sheet may ask for no more than the server that sent it could, nor than what imports it.
    #[test]
    fn a_sheet_has_the_rights_of_where_it_is_from() {
        let url = Url::parse("http://h/0", None).unwrap();
        for (places, private, expected) in [
            (vec![LOCAL], true, true), (vec![PUBLIC], true, false), (vec![PUBLIC], false, false), (vec![LOCAL, PUBLIC], true, false),
        ] {
            let mut loader = Loader::new(Url::parse("file:///a", None).unwrap());
            let (mut asked, last) = (0, places.len() - 1);
            let sheet = loader.get_http(&url, Kind::Sheet, Rights { files: true, private }, |_, _, _, limits| {
                assert_eq!(limits.public_only, !private || places[..asked].contains(&PUBLIC));
                asked += 1;
                Ok((response(if asked <= last { Some("/1") } else { None }), places[asked - 1]))
            });
            assert_eq!(sheet.unwrap().rights, Rights { files: false, private: expected }, "{places:?}");
            // The page keeps its own.
            assert_eq!(loader.rights, Rights { files: true, private: true });
        }
    }

    /// Chrome reads the file. The same file is there for the page, before and after.
    #[test]
    fn a_sheet_from_a_server_imports_no_file() {
        let folder = folder("sheet-rights");
        std::fs::write(folder.join("r.css"), "@import 'sub/r.css';").unwrap();
        std::fs::write(folder.join("sub/r.css"), "a{}").unwrap();
        let file = format!("file://{}/r.css", folder.display());
        let all = format!("@import '{file}';@import \"data:text/css,@import '{file}'\";@import 'deep.css';");
        let port = serve(vec![("/s.css", ok("text/css", all.as_bytes())), ("/deep.css", ok("text/css", format!("@import '{file}';").as_bytes())), ("/to", redirect("/s.css"))]);
        let sheets = |html: String| {
            let mut loader = self::loader(&folder);
            let found = crate::sheets::author_sheets(&starfish_html::parse(&html), &starfish_css::Media::default(), Some(&mut loader));
            (found.0.len(), MAX_PAGE_REQUESTS - loader.requests)
        };
        let (own, others) = ("<link rel=stylesheet href=r.css>", format!("<link rel=stylesheet href=http://127.0.0.1:{port}/s.css>"));
        assert_eq!(sheets(own.to_string()), (2, 2));
        // It, the `data:` one and `deep.css`. The three imports of the file are asked for, and refused.
        assert_eq!(sheets(others.clone()), (3, 6));
        assert_eq!(sheets(others.replace("s.css", "to")), (3, 7));
        assert_eq!(sheets(format!("{own}{others}{own}")), (2 + 3 + 2, 2 + 6 + 2));
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Each as in Chrome.
    #[test]
    fn which_status_and_type_will_do() {
        let port = serve(vec![
            ("/", ok("text/html", b"")), ("/ok", ok("Text/CSS;charset=utf-8", b"a{}")), ("/odd", ok("text/css x", b"a{}")), ("/none", answer_with("201 x", "X: y", b"a{}")),
            ("/plain", ok("text/plain", b"a{}")), ("/cssx", ok("text/cssx", b"a{}")), ("/404", answer_with("404 x", "Content-Type: text/css", b"a{}")),
            ("/399", answer_with("399 x", "Content-Type: text/css", b"a{}")), ("/400", answer_with("400 x", "Content-Type: text/css", b"a{}")), ("/204", answer_with("204 x", "Content-Type: text/css", b"")),
        ]);
        for (path, is_sheet) in [("/ok", true), ("/odd", true), ("/none", true), ("/204", true), ("/plain", false), ("/cssx", false), ("/399", true), ("/400", false), ("/404", false)] {
            let mut loader = page_at(port, "/").1;
            assert_eq!(get(&mut loader, path, Kind::Sheet).is_ok(), is_sheet, "{path}");
            // What came is counted, of use or not.
            assert_eq!(loader.text, MAX_PAGE_SHEETS - if path != "/204" { 3 } else { 0 }, "{path}");
            // An image is told by its bytes.
            assert!(get(&mut loader, path, Kind::Image).is_ok(), "{path}");
        }
    }

    #[test]
    fn an_error_page_is_drawn() {
        let port = serve(vec![("/", ok("text/html", b"")), ("/no", answer_with("404 x", "Content-Type: text/html", b"nope")), ("/broken", answer_with("500 x", "X: y", b"oh"))]);
        for (path, html, status) in [("/", "", None), ("/no", "nope", Some(404)), ("/broken", "oh", Some(500))] {
            let (found, loader) = page_at(port, path);
            assert_eq!((found.as_str(), loader.error_status()), (html, status), "{path}");
        }
        assert_eq!(load_page("Cargo.toml").unwrap().1.error_status(), None);
        // What is in the page does not count.
        let mut loader = page_at(port, "/").1;
        get(&mut loader, "/no", Kind::Image).unwrap();
        assert_eq!(loader.error_status(), None);
    }

    #[test]
    fn servers_have_the_limits_of_files() {
        let port = serve(vec![
            ("/", ok("text/html", b"")), ("/3", ok("text/css", b"a{}")), ("/4", ok("text/css", b"a{} ")),
            ("/cut", b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nabc".to_vec()), ("/endless", b"HTTP/1.1 200 OK\r\n\r\nabcdefghi".to_vec()),
            ("/large", b"HTTP/1.1 200 OK\r\nContent-Length: 8388609\r\n\r\n".to_vec()), ("/fits", b"HTTP/1.1 200 OK\r\nContent-Length: 8388608\r\n\r\n".to_vec()),
        ]);
        let mut loader = page_at(port, "/").1;
        (loader.text, loader.images) = (6, 6);
        assert!(get(&mut loader, "/3", Kind::Sheet).is_ok());
        // One that is too large takes nothing.
        assert_eq!(get(&mut loader, "/4", Kind::Sheet), Err("it is too large".to_string()));
        assert!(get(&mut loader, "/3", Kind::Sheet).is_ok());
        assert!(get(&mut loader, "/4", Kind::Image).is_ok());
        assert!(get(&mut loader, "/3", Kind::Image).is_err());
        assert_eq!((loader.text, loader.images), (0, 2));
        // One that is cut off takes what came of it, and one that goes over all that is left takes it.
        for kind in [Kind::Sheet, Kind::Image, Kind::Font] {
            (loader.text, loader.images, loader.fonts) = (8, 8, 8);
            for (path, left) in [("/cut", 5), ("/cut", 2), ("/endless", 0)] {
                assert!(get(&mut loader, path, kind).is_err());
                assert_eq!(*loader.left(kind).1, left, "{path}");
            }
        }
        let load = |path: &str| load_page(&format!("http://127.0.0.1:{port}{path}")).unwrap_err();
        assert!(load("/large").ends_with(": it is too large"));
        assert!(!load("/fits").ends_with(": it is too large"));
    }

    /// PLAN-M5, 1.6: each row as in Chrome.
    #[test]
    fn which_fonts_a_page_may_use() {
        let allowed = |who: &str| answer_with("200 x", &format!("Access-Control-Allow-Origin: {who}"), b"font");
        let moved = |to: &str, header: &str| answer_with("302 x", &format!("Location: {to}{header}"), b"");
        let star = "\r\nAccess-Control-Allow-Origin: *";
        let folder = folder("fonts");
        std::fs::write(folder.join("f.ttf"), "font").unwrap();
        let file = format!("file://{}/f.ttf", folder.display());
        // The port of the page is not known before.
        let other = serve(vec![
            ("/plain", ok("font/ttf", b"font")), ("/star", allowed("*")), ("/null", allowed("null")), ("/else", allowed("http://127.0.0.1:1")),
            ("/two", allowed("*, *")), ("/404", answer_with("404 x", "Access-Control-Allow-Origin: *", b"font")), ("/to-star", redirect("/star")),
            ("/star-to-star", moved("/star", star)), ("/star-to-plain", moved("/plain", star)),
        ]);
        let at = format!("http://127.0.0.1:{other}");
        let port = serve(vec![
            ("/", ok("text/html", b"")), ("/ttf", ok("font/ttf", b"font")), ("/text", ok("text/plain", b"font")), ("/none", answer_with("200 x", "X: y", b"font")),
            ("/404", answer_with("404 x", "Content-Type: font/ttf", b"font")), ("/to-own", redirect("/ttf")), ("/to-plain", redirect(&format!("{at}/plain"))),
            ("/to-star", redirect(&format!("{at}/star"))), ("/to-back", redirect(&format!("{at}/back"))), ("/to-file", redirect(&file)),
        ]);
        let back = serve(vec![
            ("/own", moved(&format!("http://127.0.0.1:{port}/ttf"), star)), ("/page", allowed(&format!("http://127.0.0.1:{port}"))),
        ]);
        let can_use = |loader: &mut Loader, address: &str| {
            let url = Url::parse(address, Some(loader.page())).unwrap();
            loader.get(&url, Kind::Font, loader.rights).is_ok_and(|file| file.bytes == b"font")
        };
        let mut server = page_at(port, "/").1;
        for (address, is_used) in [
            ("/ttf", true), ("/text", true), ("/none", true), ("/404", false), ("/no-such", false), ("/to-own", true), ("/to-plain", false), ("/to-star", true),
            ("/to-file", false), (&file, false), (&format!("{at}/plain"), false), (&format!("{at}/star"), true), (&format!("{at}/null"), false),
            (&format!("{at}/else"), false), (&format!("{at}/two"), false), (&format!("{at}/404"), false), (&format!("{at}/to-star"), false),
            (&format!("{at}/star-to-star"), true), (&format!("{at}/star-to-plain"), false), (&format!("http://localhost:{port}/ttf"), false),
            // From another one back to that of the page.
            (&format!("http://127.0.0.1:{back}/own"), false), (&format!("http://127.0.0.1:{back}/page"), true), ("data:,font", true),
        ] {
            assert_eq!(can_use(&mut server, address), is_used, "{address}");
        }
        // One that is a file.
        let mut local = loader(&folder);
        for (address, is_used) in [
            ("f.ttf", true), (&file, true), (&format!("{at}/plain"), false), (&format!("{at}/star"), true), (&format!("{at}/null"), true),
            (&format!("{at}/star-to-star"), true), ("data:,font", true),
        ] {
            assert_eq!(can_use(&mut local, address), is_used, "{address}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// The origin of the page counts, and not that of the sheet, but the sheet decides what can be reached.
    #[test]
    fn fonts_of_a_sheet_of_another_server() {
        const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/m5/fonts");
        let font = std::fs::read(format!("{FONTS}/900.ttf")).unwrap();
        let folder = folder("sheet-fonts");
        std::fs::write(folder.join("f.ttf"), &font).unwrap();
        // At 100 px an `x` with the font is 90 px wide.
        let has_font = |html: &str, loader: &mut Loader| has_color(&draw(&format!("{html}<style>body{{margin:0;font:100px F}}span{{background:#f00}}</style><span>x</span>"), 85.0, loader), |r, g, _| r > 200 && g < 80)
            && draw(&format!("{html}<style>body{{margin:0;font:100px F}}span{{background:#f00}}</style><span>x</span>"), 90.0, loader).pixel(89, 60) == Some([255, 0, 0, 255]);
        let rule = |address: &str| format!("@font-face{{font-family:F;src:url({address})}}");
        let page = serve(vec![("/", ok("text/html", b"")), ("/f", ok("a/b", &font))]);
        let own = format!("http://127.0.0.1:{page}/f");
        let sheets = serve(vec![
            ("/f", ok("a/b", &font)), ("/own.css", ok("text/css", rule("f").as_bytes())), ("/page.css", ok("text/css", rule(&own).as_bytes())),
            ("/file.css", ok("text/css", rule(&format!("file://{}/f.ttf", folder.display())).as_bytes())),
        ]);
        let link = |name: &str| format!("<link rel=stylesheet href=http://127.0.0.1:{sheets}/{name}.css>");
        let mut server = page_at(page, "/").1;
        assert!(has_font("<style>@font-face{font-family:F;src:url(/f)}</style>", &mut server));
        assert!(!has_font(&link("own"), &mut server));
        assert!(has_font(&link("page"), &mut server));
        let mut local = loader(&folder);
        assert!(has_font("<style>@font-face{font-family:F;src:url(f.ttf)}</style>", &mut local));
        assert!(!has_font(&link("file"), &mut local));
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// PLAN-M3, promise 4: text without a name is broken in the way of Chrome.
    #[test]
    fn a_page_from_a_server_is_read_by_its_encoding() {
        let text = "\u{E9}".as_bytes();
        let port = serve(vec![
            ("/named", ok("text/html;charset=utf-8", text)), ("/none", ok("text/html", text)), ("/wins", ok("text/html;charset=latin1", b"<meta charset=utf-8>\xE9")),
            ("/twice", answer_with("200 x", "Content-Type: a/b;charset=latin1\r\nContent-Type: text/html;charset=utf-8", text)),
        ]);
        for (path, html) in [("/named", "\u{E9}"), ("/none", "\u{C3}\u{A9}"), ("/wins", "<meta charset=utf-8>\u{E9}"), ("/twice", "\u{E9}")] {
            assert_eq!(page_at(port, path).0, html, "{path}");
        }
    }

    /// PLAN-M3, 2.1, with a server.
    #[test]
    fn a_page_from_a_server_reads_no_file() {
        let folder = folder("server-rights");
        std::fs::write(folder.join("r.css"), "body{background:#ff0000}").unwrap();
        std::fs::write(folder.join("page.html"), "secret").unwrap();
        std::fs::write(folder.join("p.png"), starfish_png::encode_rgba8(1, 1, &[255, 0, 0, 255]).unwrap()).unwrap();
        let at = format!("file://{}", folder.display());
        let html = format!(
            "<style>@import '{at}/r.css';@import '/imports.css';@import '/to-r.css';img{{width:9px;height:9px}}</style><link rel=stylesheet href='{at}/r.css'>
            <link rel=stylesheet href='data:text/css,@import &quot;{at}/r.css&quot;'><link rel=stylesheet href=/to-r.css><img src='{at}/p.png'><img src=/to-p.png>
            <base href='{at}/'><img src=p.png><link rel=stylesheet href=r.css>"
        );
        let port = serve(vec![
            ("/", ok("text/html", html.as_bytes())), ("/imports.css", ok("text/css", format!("@import '{at}/r.css';").as_bytes())),
            ("/to-r.css", redirect(&format!("{at}/r.css"))), ("/to-p.png", redirect(&format!("{at}/p.png"))), ("/to-page", redirect(&format!("{at}/page.html"))),
        ]);
        let (html, mut loader) = page_at(port, "/");
        let pm = draw(&html, 100.0, &mut loader);
        assert!(!has_color(&pm, |r, g, _| r > 200 && g < 80));
        assert!(load_page(&format!("http://127.0.0.1:{port}/to-page")).unwrap_err().ends_with("which cannot be loaded"));
        // The same page is red if it is a file, as then its images and sheets are there.
        let pm = draw(&html, 100.0, &mut self::loader(&folder));
        assert!(has_color(&pm, |r, g, _| r > 200 && g < 80));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
