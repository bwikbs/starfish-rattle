// Ported from starfish-rs crates/paint/src/lib.rs @ a905b2d (MIT, Copyright (c) 2026 bwikbs).
//! The style sheets of a page: `<style>`, and those that `<link>` and `@import` name, with their
//! `@font-face`s. What cannot be read is left out, without a message.

use starfish_css::{FontFace, Media, Stylesheet, media_matches, parse_stylesheet_within};
use starfish_dom::{Document, NodeId, NodeKind};
use starfish_font::MAX_PAGE_FACES;
use starfish_url::Url;

use crate::charset::decode_css;
use crate::loader::{Kind, Loader, Rights, elements, find_base};

/// The limit of the compound selectors, declarations and ranges of characters of all sheets of a page together, which take far more memory than
/// their text. The first rule that goes over it is dropped, and all after it, also those of a `<style>`. A sheet counts before
/// those that it imports.
pub const MAX_PAGE_PARTS: usize = 500_000;

/// How many `@import`s deep a file can be.
const MAX_IMPORT_DEPTH: usize = 32;

/// The sheets whose `media` is true of `media`, in document order, each after those that it imports. Each `<style>` is
/// one of its own, so that an unclosed comment or block ends with its element. Without a loader there is only `<style>`.
/// And the `@font-face`s in them.
pub(crate) fn author_sheets(doc: &Document, media: &Media, loader: Option<&mut Loader>) -> (Vec<Stylesheet>, Vec<PageFont>) {
    let mut sheets = Sheets { media, loader, left: MAX_PAGE_PARTS, open: Vec::new(), done: Vec::new(), fonts: Vec::new() };
    sheets.add_all(doc);
    (sheets.done, sheets.fonts)
}

/// An `@font-face`, and where its files are.
pub(crate) struct PageFont {
    pub rule: FontFace,
    pub sources: Vec<Url>,
    /// Of the sheet that it is in.
    pub rights: Rights,
}

struct Sheets<'a> {
    media: &'a Media,
    loader: Option<&'a mut Loader>,
    /// How many compound selectors and declarations the page may still have.
    left: usize,
    /// The sheet that is being added, after those that import it.
    open: Vec<Url>,
    done: Vec<Stylesheet>,
    fonts: Vec<PageFont>,
}

impl Sheets<'_> {
    fn add_all(&mut self, doc: &Document) {
        let mut base = self.loader.as_ref().map(|loader| loader.page().clone());
        let rights = self.loader.as_ref().map_or(Rights { files: false, private: false }, |loader| loader.rights);
        let new_base = base.as_ref().and_then(|page| find_base(doc, page));
        for (id, in_svg) in elements(doc) {
            if let Some((at, url)) = &new_base
                && *at == id
            {
                base = url.clone();
            }
            let tag = doc.tag_name(id);
            if tag == Some("style") && media_matches(doc.get_attribute(id, "media").unwrap_or(""), self.media) {
                let mut css = String::new();
                for c in doc.children(id) {
                    if let NodeKind::Text(t) = doc.kind(c) {
                        css.push_str(t);
                    }
                }
                if let Some(loader) = &mut self.loader {
                    loader.text = loader.text.saturating_sub(css.len() as u64);
                }
                self.add(css, base.as_ref(), rights);
            }
            if tag == Some("link") && !in_svg && names_sheet(doc, id, self.media)
                && let Some(href) = doc.get_attribute(id, "href")
            {
                self.add_linked(href, base.as_ref(), rights);
            }
        }
    }

    /// The addresses in `css` start from `base`, and `rights` say what they can reach.
    fn add(&mut self, css: String, base: Option<&Url>, rights: Rights) {
        let mut sheet = parse_stylesheet_within(&css, self.media, &mut self.left);
        // It is not needed while the others are read.
        drop(css);
        for address in &sheet.imports {
            self.add_linked(address, base, rights);
        }
        let room = MAX_PAGE_FACES - self.fonts.len();
        self.fonts.extend(sheet.font_faces.drain(..).take(room).map(|rule| {
            let sources = rule.sources.iter().filter_map(|address| Url::parse(address, base)).collect();
            PageFont { rule, sources, rights }
        }));
        self.done.push(sheet);
    }

    /// The sheet that `address` names. One that imports itself is not loaded again.
    fn add_linked(&mut self, address: &str, base: Option<&Url>, rights: Rights) {
        let Some(loader) = &mut self.loader else { return };
        if self.open.len() > MAX_IMPORT_DEPTH || loader.is_spent() || self.left == 0 {
            return;
        }
        let Some(url) = Url::parse(address, base).filter(|url| !self.open.contains(url)) else { return };
        let Ok(sheet) = loader.get(&url, Kind::Sheet, rights) else { return };
        let css = decode_css(&sheet.bytes, sheet.content_type.as_deref());
        // What is one byte there can be three here.
        let Some(left) = (loader.text + sheet.bytes.len() as u64).checked_sub(css.len() as u64) else { return };
        loader.text = loader.text.min(left);
        drop(sheet.bytes);
        self.open.push(url);
        // The only address that is relative to a `data:` is its own, and it can be long.
        self.add(css, Some(&sheet.url).filter(|url| !matches!(url, Url::Data(_))), sheet.rights);
        self.open.pop();
    }
}

/// Whether Chrome would use the sheet that a `<link>` names, by all but its address.
// shortcut: the `title` does not choose among the sheets; upgrade when a page has two sets of them.
fn names_sheet(doc: &Document, link: NodeId, media: &Media) -> bool {
    let value = |name: &str| doc.get_attribute(link, name).unwrap_or("");
    let has_rel = |word: &str| value("rel").split_ascii_whitespace().any(|w| w.eq_ignore_ascii_case(word));
    let kind = value("type").split(';').next().unwrap_or("").trim();
    has_rel("stylesheet")
        && !has_rel("alternate")
        && doc.get_attribute(link, "disabled").is_none()
        && (kind.is_empty() || kind.eq_ignore_ascii_case("text/css"))
        && media_matches(value("media"), media)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loader::MAX_PAGE_SHEETS;
    use crate::{FontPaths, load_fonts, render};
    use starfish_css::SelectorPart;
    use starfish_font::DEFAULT_REGULAR_PATH;
    use std::io::{Read, Write};
    use std::path::{Path, PathBuf};

    /// A folder of its own for the test `name`, with `r.css`, which makes the page red.
    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("starfish-sheets-{}-{name}", std::process::id()));
        std::fs::create_dir_all(folder.join("sub")).unwrap();
        std::fs::write(folder.join("r.css"), RED).unwrap();
        folder
    }

    const RED: &str = "body{background:#ff0000}";
    const BLUE: &str = "<style>body{background:#0000ff}</style>";

    fn loader(folder: &Path) -> Loader {
        Loader::new(Url::from_path(&folder.join("page.html")).unwrap())
    }

    /// The sheets of `html`, and what is left of `left`. The rules are written without spaces, and only with the tag.
    fn texts_within(html: &str, folder: &Path, left: u64) -> (Vec<String>, u64) {
        let mut loader = loader(folder);
        loader.text = left;
        let (sheets, _) = author_sheets(&starfish_html::parse(html), &Media::default(), Some(&mut loader));
        let text = |sheet: &Stylesheet| {
            let mut out = String::new();
            for rule in &sheet.rules {
                if let Some(SelectorPart::Compound(c)) = rule.selectors[0].parts.first() {
                    out += c.tag.as_deref().unwrap_or("*");
                }
                let declarations: Vec<String> = rule.declarations.iter().map(|d| format!("{}:{}", d.name, d.value.raw)).collect();
                out += &format!("{{{}}}", declarations.join(";"));
            }
            out
        };
        (sheets.iter().map(text).collect(), loader.text)
    }

    fn texts(html: &str, folder: &Path) -> Vec<String> {
        texts_within(html, folder, 1000).0
    }

    /// PLAN-M3, 2.1: also through a `data:` sheet, as deep as it is.
    #[test]
    fn a_sheet_from_the_internet_reaches_nothing_here() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let place = format!("http://{}/x", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let _ = stream.read(&mut [0; 1000]);
                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\na{}");
            }
        });
        let css = format!("@import '{place}';@import \"data:text/css,@import%20%22data:text/css,@import%2520'{place}'%22;\";");
        // Itself and the two of `data:`, and what is there for one that is from here. The page is a local one.
        for (private, count) in [(false, 3), (true, 5), (false, 3)] {
            let mut page = loader(Path::new("/"));
            let mut sheets = Sheets { media: &Media::default(), loader: Some(&mut page), left: 1000, open: Vec::new(), done: Vec::new(), fonts: Vec::new() };
            sheets.add(css.clone(), None, Rights { files: false, private });
            assert_eq!(sheets.done.len(), count);
        }
    }

    /// The red, green and blue of the corner of the page.
    fn corner(html: &str, folder: &Path) -> [u8; 3] {
        let mut fonts = load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, ..FontPaths::default() }).unwrap();
        let [r, g, b, _] = render(html, None, 10.0, Some(&mut loader(folder)), &mut fonts).pixel(0, 0).unwrap();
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

    /// PLAN-M3, 8.6: a byte of windows-1252 can be three of UTF-8.
    #[test]
    fn the_text_of_a_sheet_has_a_limit_too() {
        let folder = folder("decoded");
        std::fs::write(folder.join("l.css"), [&b"@charset \"latin1\";a{}/*"[..], &[0x80; 30], b"*/"].concat()).unwrap();
        let html = "<link rel=stylesheet href=l.css>";
        // 55 bytes in the file, and 115 of text.
        assert_eq!(texts_within(html, &folder, 115), (vec!["a{}".to_string()], 0));
        assert_eq!(texts_within(html, &folder, 114), (vec![], 59));
        std::fs::remove_dir_all(folder).unwrap();
    }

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
            "rel=stylesheet href='sub\\s.css'", "rel=stylesheet href=q%3F.css", "rel=stylesheet href=file:r.css",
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
            "rel=stylesheet href=//localhost/r.css", "rel=stylesheet href=sub%2Fs.css",
            "rel=stylesheet href=http://127.1/r.css", "rel=stylesheet href=https://h/r.css",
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
    fn without_a_loader_no_sheet_is_read() {
        let folder = folder("no-loader");
        let absolute = format!("<link rel=stylesheet href='{}/r.css'>", folder.display());
        assert_eq!(texts(&absolute, Path::new("/elsewhere")), [RED]);
        assert!(author_sheets(&starfish_html::parse(&absolute), &Media::default(), None).0.is_empty());
        let html = "<style>@import 'data:text/css,a{}';</style>";
        assert_eq!(author_sheets(&starfish_html::parse(html), &Media::default(), None).0.len(), 1);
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
        assert_eq!(texts_within(&all, &folder, 13), (vec!["a{}".into(), "b{}".into(), "c{}".into()], 0));
        // The second does not fit, which takes nothing from the third.
        assert_eq!(texts_within(&all, &folder, 9), (vec!["a{}".into(), "c{}".into()], 1));
        assert_eq!(texts_within(&all, &folder, 2), (vec![], 2));
        // `<style>` counts, but it is always there. One that is not for this medium does not count.
        let html = format!("<style media=print>i{{}}      </style><style>i{{}}   </style>{all}<style>j{{}}     </style>");
        assert_eq!(texts_within(&html, &folder, 9), (vec!["i{}".into(), "c{}".into(), "j{}".into()], 0));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_rules_of_all_sheets_have_a_limit() {
        let folder = folder("parts");
        let half = MAX_PAGE_PARTS / 2;
        std::fs::write(folder.join("half.css"), "a{}".repeat(half)).unwrap();
        std::fs::write(folder.join("main.css"), format!("@import 'half.css';{}", "a{}".repeat(half - 2))).unwrap();
        let count = |html: &str| {
            let (sheets, _) = author_sheets(&starfish_html::parse(html), &Media::default(), Some(&mut loader(&folder)));
            sheets.iter().map(|sheet| sheet.rules.len()).collect::<Vec<usize>>()
        };
        let link = "<link rel=stylesheet href=main.css>";
        assert_eq!(count(&format!("{link}<style>i{{}}j{{}}</style>")), [half, half - 2, 2]);
        assert_eq!(count(&format!("{link}<style>i{{}}</style><style>i{{}}j{{}}</style><style>j{{}}</style>")), [half, half - 2, 1, 1, 0]);
        // Then no more files are read.
        assert_eq!(count(&format!("<style>i{{}}</style>{link}{link}")), [1, half, half - 2, 1]);
        assert_eq!(count(&format!("<style>{}</style>{link}", "i{}".repeat(2 * half))), [2 * half]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_page_has_the_limit() {
        let folder = folder("page-limit");
        for (more, count) in [(0, 1), (1, 0)] {
            let file = std::fs::File::create(folder.join("large.css")).unwrap();
            file.set_len(MAX_PAGE_SHEETS + more).unwrap();
            let doc = starfish_html::parse("<link rel=stylesheet href=large.css>");
            assert_eq!(author_sheets(&doc, &Media::default(), Some(&mut loader(&folder))).0.len(), count);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Writes the files, and gives the sheets of a page that links to `first`.
    fn linked(folder: &Path, first: &str, files: &[(&str, &str)]) -> Vec<String> {
        for &(name, text) in files {
            std::fs::write(folder.join(name), text).unwrap();
        }
        texts(&format!("<link rel=stylesheet href='{first}'>"), folder)
    }

    // From starfish-rs crates/paint/src/lib.rs @ 8866dd1, where the test gives the addresses itself.
    #[test]
    fn imports_cascade_before_their_sheet() {
        let folder = folder("imports");
        let files = [
            ("sub/a.css", "a{color:red}"), ("sub/b.css", "b{color:red}"),
            ("sub/main.css", "@import 'a.css';@import 'missing.css';@import 'b.css';p{color:red}"),
        ];
        assert_eq!(linked(&folder, "sub/main.css", &files), ["a{color:red}", "b{color:red}", "p{color:red}"]);
        // Not from there: those of a `<style>` start from the folder of the page, and come after the sheets before it.
        let html = "<style>i{}</style><style>@import 'sub/main.css';j{}</style>";
        assert_eq!(texts(html, &folder), ["i{}", "a{color:red}", "b{color:red}", "p{color:red}", "j{}"]);
        assert_eq!(corner("<style>@import 'r.css';</style>", &folder), [255, 0, 0]);
        assert_eq!(corner("<style>@import 'r.css';body{background:#0000ff}</style>", &folder), [0, 0, 255]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Each as Chrome does it.
    #[test]
    fn imports_start_from_the_folder_of_their_sheet() {
        let folder = folder("import-folder");
        let files = [
            ("x.css", "a{}"), ("sub/x.css", "b{}"), ("sub/here.css", "@import 'x.css';"), ("sub/up.css", "@import '../x.css';"),
            ("sub/up here.css", "@import '../sub/here.css?v=1#x';"), ("root.css", "@import 'sub/up.css' (width:800px);"),
        ];
        assert_eq!(linked(&folder, "sub/here.css?/x/", &files), ["b{}", ""]);
        assert_eq!(linked(&folder, "sub/up.css", &[]), ["a{}", ""]);
        assert_eq!(linked(&folder, "sub/up here.css", &[]), ["b{}", "", ""]);
        assert_eq!(linked(&folder, "root.css", &[]), ["a{}", "", ""]);
        // It is the folder in the address, not that of the file which a link is for.
        std::os::unix::fs::symlink("sub/here.css", folder.join("link.css")).unwrap();
        assert_eq!(linked(&folder, "link.css", &[]), ["a{}", ""]);
        // The name tells the type, and other hosts and schemes are not read.
        let files = [("x.txt", "a{}"), ("types.css", "@import 'x.txt';@import 'x.txt?.css';@import 'x.c%73s';@import '//h/x.css';@import '';p{}")];
        assert_eq!(linked(&folder, "types.css", &files), ["p{}"]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Each as Chrome does it.
    #[test]
    fn a_sheet_does_not_import_what_imports_it() {
        let folder = folder("cycles");
        let files = [
            ("self.css", "@import './sub/../self.css';p{}"), ("a.css", "@import 'b.css';a{}"), ("b.css", "@import 'a.css';b{}"),
            ("twice.css", "@import 'x.css';@import 'y.css';@import 'x.css';"), ("x.css", "x{}"), ("y.css", "y{}"),
        ];
        assert_eq!(linked(&folder, "self.css", &files), ["p{}"]);
        assert_eq!(linked(&folder, "a.css", &[]), ["b{}", "a{}"]);
        assert_eq!(texts("<style>@import 'a.css';</style><link rel=stylesheet href=b.css>", &folder), ["b{}", "a{}", "", "a{}", "b{}"]);
        assert_eq!(linked(&folder, "twice.css", &[]), ["x{}", "y{}", "x{}", ""]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_cycle_ends_however_its_paths_are_written() {
        let folder = folder("spelling");
        let count = |address: &str, link: &str| {
            std::fs::write(folder.join("x.css"), format!("@import '{address}';p{{}}")).unwrap();
            let sheets = texts(&format!("<link rel=stylesheet href='{link}'>"), &folder);
            assert!(sheets.iter().all(|s| s == "p{}"), "{sheets:?}");
            sheets.len()
        };
        for address in ["./x.css", "sub/../x.css", "sub/..//./../x.css", "sub/./../x.css", ".\\\\x.css", "file:x.css", "x.css?1#x"] {
            assert_eq!(count(address, "x.css"), 1, "{address}");
        }
        // It was one when paths were compared. As in Chrome, these are other addresses of the same file.
        assert_eq!(count("%78.css", "x.css"), 2);
        // Each has one more `/` than the last.
        assert_eq!(count(".//x.css", "x.css"), 1 + MAX_IMPORT_DEPTH);
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Each as in Chrome.
    #[test]
    fn sheets_from_data_and_file_urls() {
        let folder = folder("urls");
        let at = folder.display();
        for (address, expected) in [
            ("data:text/css,a{}", vec!["a{}"]),
            ("DATA: Text/CSS ;charset=utf-8;base64,YXt9", vec!["a{}"]),
            ("data:text/css,a{b:%23c}#d{}", vec!["a{b:#c}"]),
            ("data:text/plain,a{}", vec![]),
            ("data:,a{}", vec![]),
            ("data:text/css+x,a{}", vec![]),
            ("data:text/css", vec![]),
            ("data:text/css;base64,YXt9=", vec![]),
            (&format!("file://{at}/r.css"), vec![RED]),
            (&format!("file://localhost{at}/r.css"), vec![RED]),
            (&format!("file://host{at}/r.css"), vec![]),
            // Nothing but a whole address can be loaded from one of them.
            ("data:text/css,@import 'r.css';a{}", vec!["a{}"]),
            (&format!("data:text/css,@import '{at}/r.css';a{{}}"), vec!["a{}"]),
            ("data:text/css,@import '%23x';a{}", vec!["a{}"]),
            (&format!("data:text/css,@import 'file://{at}/r.css';a{{}}"), vec![RED, "a{}"]),
            ("data:text/css,@import 'data:text/css,b%257B%257D';a{}", vec!["b{}", "a{}"]),
        ] {
            assert_eq!(texts(&format!("<link rel=stylesheet href=\"{address}\">"), &folder), expected, "{address}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn sheets_are_read_by_their_encoding() {
        let folder = folder("encodings");
        for (name, bytes) in [
            ("mark.css", "\u{FEFF}a{b:\u{E9}}".as_bytes()), ("named.css", b"@charset \"latin1\";a{b:\xE9}"),
            ("16.css", b"\xFE\xFF\0a\0{\0b\0:\0\xE9\0}"), ("import.css", b"@charset \"latin1\";@import 'mark.css';a{c:\xE9}"),
            ("none.css", b"a{b:\xE9}"),
        ] {
            std::fs::write(folder.join(name), bytes).unwrap();
        }
        for (address, expected) in [
            ("mark.css", vec!["a{b:\u{E9}}"]),
            ("named.css", vec!["a{b:\u{E9}}"]),
            ("16.css", vec!["a{b:\u{E9}}"]),
            ("import.css", vec!["a{b:\u{E9}}", "a{c:\u{E9}}"]),
            ("none.css", vec!["a{b:\u{FFFD}}"]),
            ("data:text/css,a{b:%E9}", vec!["a{b:\u{FFFD}}"]),
            ("data:text/css;charset=latin1,a{b:%E9}", vec!["a{b:\u{E9}}"]),
        ] {
            assert_eq!(texts(&format!("<link rel=stylesheet href='{address}'>"), &folder), expected, "{address}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn imports_have_the_limits_of_the_page() {
        let folder = folder("import-limits");
        for i in 0..40 {
            std::fs::write(folder.join(format!("d{i}.css")), format!("@import 'd{}.css';a{{}}", i + 1)).unwrap();
        }
        // The first and 32 below it.
        assert_eq!(linked(&folder, "d0.css", &[]).len(), 1 + MAX_IMPORT_DEPTH);
        let files = [("big.css", "a{}    "), ("small.css", "b{}"), ("main.css", "@import 'big.css';@import 'small.css';@import 'small.css';")];
        assert_eq!(linked(&folder, "main.css", &files).len(), 4);
        let main = files[2].1.len() as u64;
        let within = |left: u64| texts_within("<link rel=stylesheet href=main.css><link rel=stylesheet href=small.css>", &folder, left);
        // The one that does not fit takes nothing from the next.
        assert_eq!(within(main + 6), (vec!["b{}".into(), "b{}".into(), "".into()], 0));
        assert_eq!(within(main - 1), (vec!["b{}".into()], main - 4));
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
        assert_eq!(texts_within(&html, &folder, 1000), (vec![RED.to_string()], 1000 - RED.len() as u64));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
