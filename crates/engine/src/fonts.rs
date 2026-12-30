//! The files of the `@font-face`s of a page. Only those are read that its text needs. One that cannot be used is left out,
//! without a message, and the next one in its `src` or the next font of the text takes its place.

use starfish_dom::Document;
use starfish_font::{FontDb, PageFace};
use starfish_layout::for_texts;
use starfish_paint::font_of;
use starfish_style::StyledTree;
use starfish_ttf::Face;

use crate::loader::{Kind, Loader};
use crate::sheets::PageFont;

/// The limit of what all fonts of a page unpack to, in bytes.
const MAX_PAGE_UNPACKED: usize = 32 * 1024 * 1024;
/// The limit of the points of all glyphs of these fonts. Of the fonts that are installed here the largest has 3.2 million.
const MAX_PAGE_POINTS: usize = 1 << 23;

/// What is left of the limits.
struct Left {
    unpacked: usize,
    points: usize,
}

/// Takes the faces of the last page out of `fonts`, and puts those in that this one needs.
pub(crate) fn load_page_fonts(
    doc: &Document,
    styled: &StyledTree,
    faces: Vec<PageFont>,
    loader: Option<&mut Loader>,
    fonts: &mut FontDb,
) {
    fonts.set_page_faces(faces.iter().map(|f| f.rule.clone()).collect());
    let Some(loader) = loader.filter(|_| !faces.is_empty()) else { return };
    let mut left = Left { unpacked: MAX_PAGE_UNPACKED, points: MAX_PAGE_POINTS };
    // Each file is read once, so there are not more turns than files and characters together.
    for_texts(doc, styled, |style, text| {
        fonts.know_families(&style.font_family, style.font_weight.0, style.italic);
        let font = font_of(style, fonts);
        let seen = |c: char| match c {
            _ if c.is_ascii_whitespace() => ' ',
            '\u{ad}' => '\u{2010}',
            _ => c,
        };
        for c in std::iter::once(None).chain(text.chars().map(|c| Some(seen(c)))) {
            while let Some(i) = fonts.wanted(c, &font) {
                fonts.put_page_face(i, read(&faces[i], loader, &mut left).unwrap_or(PageFace::Failed));
            }
        }
    });
    fonts.end_page_text();
}

/// The first file of the `src` that is a sound font.
fn read(font: &PageFont, loader: &mut Loader, left: &mut Left) -> Option<PageFace> {
    font.sources.iter().find_map(|url| {
        let file = loader.get(url, Kind::Font, font.rights).ok()?;
        let face = Face::parse(starfish_woff::to_sfnt(file.bytes, &mut left.unpacked)?).ok()?;
        // What is kept of an empty glyph is as much as of a point.
        left.points = left.points.checked_sub(face.number_of_glyphs().into())?;
        let boxes = face.check(&mut left.points)?;
        Some(PageFace::Ready(face, boxes))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loader::{MAX_PAGE_FONTS, MAX_PAGE_REQUESTS};
    use crate::{DumpStage, FontPaths, dump, load_fonts};
    use starfish_font::DEFAULT_REGULAR_PATH;
    use starfish_url::Url;

    const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/m5/fonts/");

    fn loader() -> Loader {
        Loader::new(Url::from_path(std::path::Path::new(FONTS)).unwrap())
    }

    /// The font of the first text that is drawn, and how many files were asked for.
    fn drawn(css: &str, html: &str, mut loader: Loader) -> (String, u32) {
        let mut fonts = load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, ..FontPaths::default() }).unwrap();
        let before = loader.requests;
        let boxes = dump(DumpStage::Layout, html, Some(css), 800.0, Some(&mut loader), &mut fonts);
        assert!(boxes.starts_with("B 0 "));
        let list = dump(DumpStage::Display, &format!("<style>{css}</style>{html}"), None, 800.0, Some(&mut loader), &mut fonts);
        let first = list.lines().find(|l| l.starts_with(['T', 'U'])).unwrap_or("").split(' ').next().unwrap_or("").to_string();
        (first, before - loader.requests)
    }

    /// How many files a page asks for.
    fn asked(css: &str, html: &str) -> u32 {
        drawn(css, html, loader()).1
    }

    /// Those that Chrome has as `loaded` then.
    #[test]
    fn what_needs_a_font() {
        let css = "@font-face{font-family:F;src:url(400.ttf)}@font-face{font-family:G;src:url(300.ttf)}div,li{font-family:F}b{font-family:G}";
        for (html, count) in [
            ("", 0), ("x", 0), ("<div></div>", 0), ("<div>x</div>", 1), ("<div><br></div>", 1),
            ("<div><b>x</b></div>", 2), ("<div><p style='font-family:serif'>x</p></div>", 0), ("<div style='display:none'>x</div>", 0),
            ("<li></li>", 1), ("<div>x</div><div>x</div>", 1), ("<div><i style='display:inline-block'></i></div>", 1),
        ] {
            assert_eq!(asked(css, html), count, "{html}");
        }
        let css = "@font-face{font-family:F;src:url(400.ttf);unicode-range:U+2010}div{font-family:F}";
        assert_eq!(["x", "x&shy;x", "\u{2010}"].map(|text| asked(css, &format!("<div>{text}</div>"))), [0, 1, 1]);
        let css = "@font-face{font-family:F;src:url(400.ttf);unicode-range:U+58}div{font-family:F;text-transform:uppercase}";
        assert_eq!(asked(css, "<div>x</div>"), 1);
    }

    /// The first font of the text has no space, and that of the second is for nothing else.
    #[test]
    fn a_tab_is_as_wide_as_spaces() {
        let css = "@font-face{font-family:F;src:url(a.ttf)}@font-face{font-family:G;src:url(300.ttf);unicode-range:U+20}b{font-family:F,G;white-space:pre}";
        assert_eq!(["a", "a a", "a\ta"].map(|text| asked(css, &format!("<b>{text}</b>"))), [1, 2, 2]);
    }

    /// `many.ttf` has a ligature for `xx` that is slow to find.
    #[test]
    fn a_long_text_has_fewer_steps() {
        let widths = [50_000, 50_001].map(|words| {
            let mut fonts = load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, ..FontPaths::default() }).unwrap();
            let html = format!("<style>@font-face{{font-family:F;src:url(many.ttf)}}p{{font-family:F}}</style><p>{}", "xx ".repeat(words));
            dump(DumpStage::Layout, &html, None, 800.0, Some(&mut loader()), &mut fonts);
            let families = fonts.families(&["F".to_string()], 400, false);
            fonts.advance_width("xx", &starfish_font::FontSpec { families, weight: 400, italic: false, size: 10.0, letter_spacing: 0.0 }).round()
        });
        assert_eq!(widths, [5.0, 10.0]);
    }

    #[test]
    fn a_page_without_a_loader_has_none() {
        let mut fonts = load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, ..FontPaths::default() }).unwrap();
        let html = "<style>@font-face{font-family:F;src:url(data:,)}*{font-family:F}</style>x";
        assert!(dump(DumpStage::Display, html, None, 800.0, None, &mut fonts).contains("U+0/ 0 0 00000000 "));
    }

    #[test]
    fn the_dump_names_the_faces() {
        let rule = "@font-face{font-family:F;src:url(400.ttf)}@font-face{font-family:G;src:url(300.ttf)}";
        let first = |list: &str| drawn(&format!("{rule}*{{font-family:{list}}}"), "x", loader()).0;
        assert_eq!(["G,F", "F,serif,G", "monospace,F", "serif"].map(first), ["U+1,0/", "U+0/1", "U+/0", "T"]);
    }

    /// The fonts of a page, each as large as `left` says, and how many of them can be read then.
    fn count(rules: usize, mut loader: Loader, left: Left) -> (usize, Loader, Left) {
        let mut left = left;
        let url = Url::parse("400.woff", Some(loader.page())).unwrap();
        let rule = starfish_css::parse_stylesheet("@font-face{font-family:F;src:url(400.woff)}").font_faces.remove(0);
        let font = PageFont { rule, sources: vec![url], rights: loader.rights };
        let found = (0..rules).filter(|_| read(&font, &mut loader, &mut left).is_some()).count();
        (found, loader, left)
    }

    #[test]
    fn all_fonts_of_a_page_have_limits() {
        // 852 bytes, which are 4472, with 96 glyphs, of 6 segments but for the space.
        let all = || Left { unpacked: MAX_PAGE_UNPACKED, points: MAX_PAGE_POINTS };
        let (found, loader_after, left) = count(3, loader(), all());
        assert_eq!((found, MAX_PAGE_FONTS - loader_after.fonts), (3, 3 * 852));
        let points = 96 + 95 * 6;
        assert_eq!(MAX_PAGE_POINTS - left.points, 3 * points);
        assert_eq!(MAX_PAGE_UNPACKED - left.unpacked, 3 * 4472);
        for (less, want) in [(0, 2), (1, 1)] {
            let mut first = loader();
            first.fonts = 2 * 852 - less;
            assert_eq!(count(3, first, all()).0, want);
            assert_eq!(count(3, loader(), Left { unpacked: 2 * 4472 - less as usize, ..all() }).0, want);
            assert_eq!(count(3, loader(), Left { points: 2 * points - less as usize, ..all() }).0, want);
        }
        assert_eq!(count(1, loader(), all()).1.requests, MAX_PAGE_REQUESTS - 1);
    }

    /// Each word asks for the families of its list, and to look for these takes long.
    #[test]
    fn families_of_a_text_are_known() {
        let mut fonts = load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, ..FontPaths::default() }).unwrap();
        let html = "<style>@font-face{font-family:F;src:url(400.ttf)}*{font-family:F,G}</style><p>x <b><i>x";
        dump(DumpStage::Layout, html, None, 800.0, Some(&mut loader()), &mut fonts);
        let list = ["F", "G"].map(str::to_string);
        assert_eq!([(400, false), (700, true), (400, true)].map(|(w, i)| fonts.knows_families(&list, w, i)), [true, true, false]);
    }

    /// Each of 50 rules has 8 files that are missing. The text has all their characters again and again.
    #[test]
    fn faces_that_all_fail_end() {
        let src = (0..8).map(|i| format!("url(no{i})")).collect::<Vec<_>>().join(",");
        let rule = |i: u32| format!("@font-face{{font-family:F;src:{src};unicode-range:U+{:X}}}", 0x4e00 + i);
        let css = (0..50).map(rule).collect::<String>() + "p{font-family:F}";
        let text: String = (0..50).filter_map(|i| char::from_u32(0x4e00 + i)).collect();
        let start = std::time::Instant::now();
        assert_eq!(asked(&css, &format!("<p>{text}").repeat(20)), 50 * 8);
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
    }
}
