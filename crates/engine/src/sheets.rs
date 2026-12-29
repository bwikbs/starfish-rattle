// Ported from starfish-rs crates/paint/src/lib.rs @ a905b2d (MIT, Copyright (c) 2026 bwikbs).
//! The style sheets of a page: `<style>`, and the files that `<link>` and `@import` name. What cannot be read is left out,
//! without a message.

use std::path::{Path, PathBuf};

use starfish_css::{Media, Stylesheet, media_matches, parse_stylesheet_for};
use starfish_dom::{Document, NodeId, NodeKind};

use crate::files::{read, resolve, url_path};

/// The limit of the text of all sheets of a page, in bytes. That of `<style>` counts, but is never left out.
pub const MAX_PAGE_SHEETS: u64 = 8 * 1024 * 1024;

/// How many `@import`s deep a file can be.
const MAX_IMPORT_DEPTH: usize = 32;

/// The sheets whose `media` is true of `media`, in document order, each after those that it imports. Each `<style>` is
/// one of its own, so that an unclosed comment or block ends with its element. `base` is the folder that the paths of
/// sheets start from. Without it no file is read.
pub(crate) fn author_sheets(doc: &Document, media: &Media, base: Option<&Path>) -> Vec<Stylesheet> {
    let mut sheets = Sheets { media, left: MAX_PAGE_SHEETS, open: Vec::new(), done: Vec::new() };
    sheets.add_all(doc, base);
    sheets.done
}

struct Sheets<'a> {
    media: &'a Media,
    /// How many bytes the page may still have. A file that is larger is as a missing one, and takes nothing.
    left: u64,
    /// The file that is being added, after those that import it.
    open: Vec<PathBuf>,
    done: Vec<Stylesheet>,
}

impl Sheets<'_> {
    fn add_all(&mut self, doc: &Document, base: Option<&Path>) {
        // Each with whether it is an element of SVG, where a `<link>` is none of HTML.
        let mut stack = vec![(doc.root(), false)];
        while let Some((id, in_svg)) = stack.pop() {
            let children = doc.children(id);
            let tag = doc.tag_name(id);
            if tag == Some("style") && media_matches(doc.get_attribute(id, "media").unwrap_or(""), self.media) {
                let mut css = String::new();
                for &c in &children {
                    if let NodeKind::Text(t) = doc.kind(c) {
                        css.push_str(t);
                    }
                }
                self.left = self.left.saturating_sub(css.len() as u64);
                self.add(css, base);
            }
            if tag == Some("link") && !in_svg && names_sheet(doc, id, self.media)
                && let (Some(href), Some(base)) = (doc.get_attribute(id, "href"), base)
            {
                self.add_file(href, base);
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
    }

    /// `folder` is where the paths in `css` start from.
    fn add(&mut self, css: String, folder: Option<&Path>) {
        let sheet = parse_stylesheet_for(&css, self.media);
        // It is not needed while the others are read.
        drop(css);
        if let Some(folder) = folder {
            for address in &sheet.imports {
                self.add_file(address, folder);
            }
        }
        self.done.push(sheet);
    }

    /// The file that `address` names in a page or a sheet of the folder `base`. One that imports itself is not read again.
    // shortcut: all files are read as UTF-8, and a byte order mark is a part of the text; upgrade when other encodings are read.
    fn add_file(&mut self, address: &str, base: &Path) {
        // The name as it is written, with its escapes, tells the type of a file.
        if self.open.len() > MAX_IMPORT_DEPTH || !url_path(address).to_ascii_lowercase().ends_with(".css") {
            return;
        }
        let Some(path) = resolve(address, base) else { return };
        // Not `contains`, which compares name by name: in deep folders that took minutes for a sheet of addresses.
        if self.open.iter().any(|open| open.as_os_str() == path.as_os_str()) {
            return;
        }
        let Some(data) = read(&path, self.left, &mut self.left) else { return };
        let css = String::from_utf8_lossy(&data).into_owned();
        drop(data);
        let folder = path.parent().map(Path::to_path_buf);
        self.open.push(path);
        self.add(css, folder.as_deref());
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
    use crate::{FontPaths, load_fonts, render};
    use starfish_css::SelectorPart;
    use starfish_font::DEFAULT_REGULAR_PATH;

    /// A folder of its own for the test `name`, with `r.css`, which makes the page red.
    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("starfish-sheets-{}-{name}", std::process::id()));
        std::fs::create_dir_all(folder.join("sub")).unwrap();
        std::fs::write(folder.join("r.css"), RED).unwrap();
        folder
    }

    const RED: &str = "body{background:#ff0000}";
    const BLUE: &str = "<style>body{background:#0000ff}</style>";

    /// The sheets of `html`, and what is left of `left`. The rules are written without spaces, and only with the tag.
    fn texts_within(html: &str, base: Option<&Path>, left: u64) -> (Vec<String>, u64) {
        let doc = starfish_html::parse(html);
        let mut sheets = Sheets { media: &Media::default(), left, open: Vec::new(), done: Vec::new() };
        sheets.add_all(&doc, base);
        assert!(sheets.open.is_empty());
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
        (sheets.done.iter().map(text).collect(), sheets.left)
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
            "rel=stylesheet href=//localhost/r.css", "rel=stylesheet href=sub%2Fs.css",
            // Chrome reads this one, but no address with a scheme is read here yet.
            "rel=stylesheet href=file:r.css",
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
        assert_eq!(texts_within(&all, Some(&folder), 13), (vec!["a{}".into(), "b{}".into(), "c{}".into()], 0));
        // The second does not fit, which takes nothing from the third.
        assert_eq!(texts_within(&all, Some(&folder), 9), (vec!["a{}".into(), "c{}".into()], 1));
        assert_eq!(texts_within(&all, Some(&folder), 2), (vec![], 2));
        // `<style>` counts, but it is always there. One that is not for this medium does not count.
        let html = format!("<style media=print>i{{}}      </style><style>i{{}}   </style>{all}<style>j{{}}     </style>");
        assert_eq!(texts_within(&html, Some(&folder), 9), (vec!["i{}".into(), "c{}".into(), "j{}".into()], 0));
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
        assert_eq!(texts_within(html, None, 1000).0, ["i{}", "j{}"]);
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
        for address in ["./x.css", ".//x.css", "sub/../x.css", "sub/..//./x.css", "sub/./../x.css", "%78.css", ".\\\\x.css"] {
            std::fs::write(folder.join("x.css"), format!("@import '{address}';p{{}}")).unwrap();
            for link in ["x.css", ".//x.css"] {
                assert_eq!(texts(&format!("<link rel=stylesheet href='{link}'>"), &folder), ["p{}"], "{address} {link}");
            }
            // The folder of the page is as the command line has it. A path from it can have a second spelling, but no third.
            for end in ["/", "//", "/.", "/./", "/sub/.."] {
                let base = PathBuf::from(format!("{}{end}", folder.display()));
                let sheets = texts("<link rel=stylesheet href=x.css>", &base);
                assert!(matches!(sheets.len(), 1 | 2) && sheets.iter().all(|s| s == "p{}"), "{address} {end} {sheets:?}");
            }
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
        let within = |left: u64| texts_within("<link rel=stylesheet href=main.css><link rel=stylesheet href=small.css>", Some(&folder), left);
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
        assert_eq!(texts_within(&html, Some(&folder), 1000), (vec![RED.to_string()], 1000 - RED.len() as u64));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
