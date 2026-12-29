// Ported from starfish-rs crates/paint/src/lib.rs @ a905b2d (MIT, Copyright (c) 2026 bwikbs).
//! The style sheets of a page: `<style>`, and the files that `<link>` names. What cannot be read is left out, without a
//! message.

use std::path::Path;

use starfish_css::{Media, Stylesheet, media_matches, parse_stylesheet_for};
use starfish_dom::{Document, NodeId, NodeKind};

use crate::files::{read, resolve, url_path};

/// The limit of the text of all sheets of a page, in bytes. That of `<style>` counts, but is never left out.
pub const MAX_PAGE_SHEETS: u64 = 8 * 1024 * 1024;

/// The sheets whose `media` is true of `media`, in document order. Each `<style>` is one of its own, so that an unclosed
/// comment or block ends with its element. `base` is the folder that the paths of sheets start from. Without it no file
/// is read.
pub(crate) fn author_sheets(doc: &Document, media: &Media, base: Option<&Path>) -> Vec<Stylesheet> {
    let mut left = MAX_PAGE_SHEETS;
    let texts = sheet_texts(doc, media, base, &mut left);
    texts.iter().map(|css: &String| parse_stylesheet_for(css, media)).collect()
}

/// `left` is how many bytes the page may still have. A file that is larger is as a missing one, and takes nothing.
fn sheet_texts(doc: &Document, media: &Media, base: Option<&Path>, left: &mut u64) -> Vec<String> {
    let mut sheets = Vec::new();
    // Each with whether it is an element of SVG, where a `<link>` is none of HTML.
    let mut stack = vec![(doc.root(), false)];
    while let Some((id, in_svg)) = stack.pop() {
        let children = doc.children(id);
        let tag = doc.tag_name(id);
        if tag == Some("style") && media_matches(doc.get_attribute(id, "media").unwrap_or(""), media) {
            let mut css = String::new();
            for &c in &children {
                if let NodeKind::Text(t) = doc.kind(c) {
                    css.push_str(t);
                }
            }
            *left = left.saturating_sub(css.len() as u64);
            sheets.push(css);
        }
        if tag == Some("link") && !in_svg {
            sheets.extend(base.and_then(|base| linked_text(doc, id, media, base, left)));
        }
        // What is in a template is no part of the page.
        if tag != Some("template") {
            let holds_svg = match tag {
                Some("svg") => true,
                Some("desc" | "foreignobject" | "title") => false,
                _ => in_svg,
            };
            stack.extend(children.into_iter().rev().map(|c| (c, holds_svg)));
        }
    }
    sheets
}

/// The text of the sheet that a `<link>` names, if it is for `media` and Chrome would use it.
// shortcut: the `title` does not choose among the sheets; upgrade when a page has two sets of them.
// shortcut: all files are read as UTF-8, and a byte order mark is a part of the text; upgrade when other encodings are read.
fn linked_text(doc: &Document, link: NodeId, media: &Media, base: &Path, left: &mut u64) -> Option<String> {
    let value = |name: &str| doc.get_attribute(link, name).unwrap_or("");
    let has_rel = |word: &str| value("rel").split_ascii_whitespace().any(|w| w.eq_ignore_ascii_case(word));
    let kind = value("type").split(';').next().unwrap_or("").trim();
    let is_sheet = has_rel("stylesheet")
        && !has_rel("alternate")
        && doc.get_attribute(link, "disabled").is_none()
        && (kind.is_empty() || kind.eq_ignore_ascii_case("text/css"))
        && media_matches(value("media"), media);
    // The name as it is written, with its escapes, tells the type of a file.
    if !is_sheet || !url_path(value("href")).to_ascii_lowercase().ends_with(".css") {
        return None;
    }
    let max = *left;
    let data = read(&resolve(value("href"), base)?, max, left)?;
    Some(String::from_utf8_lossy(&data).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FontPaths, load_fonts, render};
    use starfish_font::DEFAULT_REGULAR_PATH;
    use std::path::PathBuf;

    /// A folder of its own for the test `name`, with `r.css`, which makes the page red.
    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("starfish-sheets-{}-{name}", std::process::id()));
        std::fs::create_dir_all(folder.join("sub")).unwrap();
        std::fs::write(folder.join("r.css"), RED).unwrap();
        folder
    }

    const RED: &str = "body{background:#ff0000}";
    const BLUE: &str = "<style>body{background:#0000ff}</style>";

    /// The texts of the sheets of `html`, and what is left of `left`.
    fn texts_within(html: &str, base: Option<&Path>, mut left: u64) -> (Vec<String>, u64) {
        let doc = starfish_html::parse(html);
        let texts = sheet_texts(&doc, &Media::default(), base, &mut left);
        (texts, left)
    }

    fn texts(html: &str, folder: &Path) -> Vec<String> {
        texts_within(html, Some(folder), 1000).0
    }

    /// The red, green and blue of the corner of the page.
    fn corner(html: &str, folder: &Path) -> [u8; 3] {
        let fonts = load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, ..FontPaths::default() }).unwrap();
        let [r, g, b, _] = render(html, None, 10.0, Some(folder), &fonts).pixel(0, 0).unwrap();
        [r, g, b]
    }

    // From starfish-rs crates/paint/src/lib.rs @ a905b2d. There the colour is that of the text.

    #[test]
    fn collect_author_sheets_inline_only() {
        let folder = folder("inline");
        let html = "<html><head><style>p{color:red}</style></head><body><div><style>a{}</style></div><style>b{}</style></body></html>";
        assert_eq!(texts(html, &folder), ["p{color:red}", "a{}", "b{}"]);
        assert!(texts("<p>style</p>", &folder).is_empty());
        assert_eq!(texts("<template><style>p{color:red}</style></template><style>a{}</style>", &folder), ["a{}"]);
        let queries = "<style media=print>a{}</style><style media='(min-width:800px)'>b{}</style><style media=' '>c{}</style>
            <style media>d{}</style><style media='foo('>e{}</style>";
        assert_eq!(texts(queries, &folder), ["b{}", "c{}", "d{}"]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn linked_then_inline_inline_wins() {
        let folder = folder("linked-inline");
        let html = format!("<link rel=stylesheet href=r.css>{BLUE}");
        assert_eq!(texts(&html, &folder).len(), 2);
        assert_eq!(corner(&html, &folder), [0, 0, 255]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn inline_then_linked_linked_wins() {
        let folder = folder("inline-linked");
        assert_eq!(corner(&format!("{BLUE}<link rel=stylesheet href=r.css>"), &folder), [255, 0, 0]);
        // Also one that comes after what it is for.
        assert_eq!(corner(&format!("{BLUE}<p>x</p><div><link rel=stylesheet href=r.css></div>"), &folder), [255, 0, 0]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn missing_link_is_skipped_no_panic() {
        let folder = folder("missing");
        let html = format!("<link rel=stylesheet href=nope.css>{BLUE}<link rel=stylesheet href=nope/r.css>");
        assert_eq!(texts(&html, &folder).len(), 1);
        assert_eq!(corner(&html, &folder), [0, 0, 255]);
        // Those after it are read.
        assert_eq!(corner(&(html + "<link rel=stylesheet href=r.css>"), &folder), [255, 0, 0]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn link_without_href_or_non_stylesheet_rel_skipped() {
        let folder = folder("rel");
        let html = "<link rel=stylesheet><link rel=icon href=r.css><link href=r.css><style>p{}</style>";
        assert_eq!(texts(html, &folder), ["p{}"]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn invalid_utf8_css_is_lossy_no_panic() {
        let folder = folder("lossy");
        std::fs::write(folder.join("bad.css"), b"body{background:#ff0000}\xFF\xFE").unwrap();
        assert_eq!(corner("<link rel=stylesheet href=bad.css>", &folder), [255, 0, 0]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    // Not from there.

    /// Each as Chrome does it, but for those that say so.
    #[test]
    fn which_links_count() {
        let folder = folder("forms");
        let others = ["upper.CSS", ".css", "a b.css", "sub/s.css", "q?.css", "r.txt", "r", "rcss", "r.css.map"];
        for name in others {
            std::fs::write(folder.join(name), RED).unwrap();
        }
        for attributes in [
            "REL=StyleSheet HREF=r.css", "rel='preload stylesheet' href=r.css", "rel='\n stylesheet\tx\u{c}' href=r.css",
            "rel=stylesheet href=r.css type=''", "rel=stylesheet href=r.css type=TEXT/css",
            "rel=stylesheet href=r.css type=' text/css ; charset=x'", "rel=stylesheet href=r.css title=a",
            "rel=stylesheet href=r.css media=''", "rel=stylesheet href=r.css media='print, (width: 800px)'",
            "rel=stylesheet href=' r.\ncss '", "rel=stylesheet href=%72.css?v=1.txt#x", "rel=stylesheet href=upper.CSS",
            "rel=stylesheet href=.css", "rel=stylesheet href='a b.css'", "rel=stylesheet href=a%20b.css",
            "rel=stylesheet href='sub\\s.css'", "rel=stylesheet href=q%3F.css",
        ] {
            assert_eq!(texts(&format!("<link {attributes}>"), &folder), [RED], "{attributes}");
        }
        for attributes in [
            "rel=stylesheets href=r.css", "rel='x,stylesheet' href=r.css", "rel='x&nbsp;stylesheet' href=r.css",
            "rel='alternate stylesheet' href=r.css", "rel='stylesheet alternate' title=a href=r.css",
            // Chrome reads this one, unless it has a title.
            "rel='ALTERNATE stylesheet' href=r.css",
            "rel=stylesheet href=r.css disabled", "rel=stylesheet href=r.css disabled=false",
            "rel=stylesheet href=r.css type=text/plain", "rel=stylesheet href=r.css type=css",
            "rel=stylesheet href=r.css type='text/css x'", "rel=stylesheet href=r.css media=print",
            "rel=stylesheet href=r.css media='(min-width: 801px)'", "rel=stylesheet href=r.css media='foo('",
            "rel=stylesheet href", "rel=stylesheet href=' '", "rel=stylesheet href='?r.css'", "rel=stylesheet href='#r.css'",
            "rel=stylesheet href=r.txt", "rel=stylesheet href=r.txt?.css", "rel=stylesheet href=r", "rel=stylesheet href=rcss",
            "rel=stylesheet href=r.css.map", "rel=stylesheet href='r.css/'", "rel=stylesheet href=q?.css",
            // The file is there, but its type is told by the name as it is written.
            "rel=stylesheet href=r.%63ss", "rel=stylesheet href=r%2Ecss",
            "rel=stylesheet href=file:r.css", "rel=stylesheet href=//localhost/r.css", "rel=stylesheet href=sub%2Fs.css",
        ] {
            assert!(texts(&format!("<link {attributes}>"), &folder).is_empty(), "{attributes}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn where_links_count() {
        let folder = folder("places");
        let link = "<link rel=stylesheet href=r.css>";
        for (before, after) in [
            ("<head>", ""), ("<body>", ""), ("<table>", ""), ("<noscript>", "</noscript>"), ("<svg></svg>", ""),
            ("<svg><desc>", ""), ("<svg><title>", ""), ("<svg><foreignObject><div>", ""), ("<div style='display:none'>", ""),
        ] {
            assert_eq!(texts(&format!("{before}{link}{after}"), &folder), [RED], "{before}");
        }
        for before in [
            "<template>", "<div><template><div>", "<svg>", "<svg><g>", "<svg><foreignObject><svg>", "<title>", "<textarea>", "<!--",
        ] {
            assert!(texts(&format!("{before}{link}"), &folder).is_empty(), "{before}");
        }
        assert_eq!(texts("<svg><style>a{}</style></svg>", &folder), ["a{}"]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn without_a_base_no_sheet_is_read() {
        let folder = folder("no-base");
        let absolute = format!("<link rel=stylesheet href='{}/r.css'>", folder.display());
        assert_eq!(texts_within(&absolute, Some(Path::new("elsewhere")), 1000).0, [RED]);
        assert_eq!(texts_within(&absolute, None, 1000), (vec![], 1000));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn images_do_not_start_from_the_folder_of_a_sheet() {
        let folder = folder("image");
        std::fs::write(folder.join("sub/s.css"), "body{margin:0} img{display:block;width:10px;height:10px}").unwrap();
        std::fs::write(folder.join("p.png"), starfish_png::encode_rgba8(1, 1, &[255, 0, 0, 255]).unwrap()).unwrap();
        std::fs::write(folder.join("sub/p.png"), starfish_png::encode_rgba8(1, 1, &[0, 0, 255, 255]).unwrap()).unwrap();
        assert_eq!(corner("<link rel=stylesheet href=sub/s.css><img src=p.png>", &folder), [255, 0, 0]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_text_of_all_sheets_has_a_limit() {
        let folder = folder("limit");
        for (name, text) in [("a.css", "a{}  "), ("b.css", "b{}  "), ("c.css", "c{}")] {
            std::fs::write(folder.join(name), text).unwrap();
        }
        let all = ["a.css", "b.css", "c.css"].map(|name| format!("<link rel=stylesheet href={name}>")).join("");
        assert_eq!(texts_within(&all, Some(&folder), 13), (vec!["a{}  ".into(), "b{}  ".into(), "c{}".into()], 0));
        // The second does not fit, which takes nothing from the third.
        assert_eq!(texts_within(&all, Some(&folder), 9), (vec!["a{}  ".into(), "c{}".into()], 1));
        assert_eq!(texts_within(&all, Some(&folder), 2), (vec![], 2));
        // `<style>` counts, but it is always there. One that is not for this medium does not count.
        let html = format!("<style media=print>123456789</style><style>123456</style>{all}<style>12345678</style>");
        assert_eq!(texts_within(&html, Some(&folder), 9), (vec!["123456".into(), "c{}".into(), "12345678".into()], 0));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_page_has_the_limit() {
        let folder = folder("page-limit");
        for (more, count) in [(0, 1), (1, 0)] {
            let file = std::fs::File::create(folder.join("large.css")).unwrap();
            file.set_len(MAX_PAGE_SHEETS + more).unwrap();
            let doc = starfish_html::parse("<link rel=stylesheet href=large.css>");
            assert_eq!(author_sheets(&doc, &Media::default(), Some(&folder)).len(), count);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn only_regular_files_are_read() {
        use std::os::fd::AsRawFd;
        let folder = folder("special");
        // Its writer stays open, so reading it would wait forever.
        let (reader, _writer) = std::io::pipe().unwrap();
        let pipe = format!("/proc/self/fd/{}", reader.as_raw_fd());
        let mut html = String::new();
        for (i, target) in ["/dev/zero", "/dev/stdin", "/proc/self/mem", "/proc/self/pagemap", "/", &pipe].iter().enumerate() {
            std::os::unix::fs::symlink(target, folder.join(format!("link{i}.css"))).unwrap();
            html += &format!("<link rel=stylesheet href=link{i}.css>");
        }
        std::os::unix::fs::symlink("loop.css", folder.join("loop.css")).unwrap();
        std::fs::create_dir(folder.join("folder.css")).unwrap();
        std::fs::write(folder.join("empty.css"), "").unwrap();
        for name in ["loop", "folder", "empty"] {
            html += &format!("<link rel=stylesheet href={name}.css>");
        }
        html += "<link rel=stylesheet href=r.css>";
        assert_eq!(texts_within(&html, Some(&folder), 1000), (vec![RED.to_string()], 1000 - RED.len() as u64));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
