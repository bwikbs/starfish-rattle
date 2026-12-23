// Ported from starfish-rs crates/paint/src/lib.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! The pipeline: HTML → DOM → styles → boxes → display list → pixels → PNG.

mod dump;
mod images;

use std::path::Path;

use starfish_css::{Stylesheet, parse_stylesheet};
use starfish_dom::{Document, NodeKind};
use starfish_font::FaceError;
use starfish_layout::{BoxTree, Viewport, layout};
use starfish_paint::{FontMeasurer, paint};
use starfish_style::{StyledTree, style_tree};

pub use dump::{DumpStage, dump};
pub use images::{MAX_IMAGE_FILE, MAX_IMAGE_PIXELS, MAX_PAGE_FILES, MAX_PAGE_PIXELS, load_images};
pub use starfish_font::FontDb;
pub use starfish_raster::Pixmap;

/// Upper bound on each side of the image, since the page decides its height.
/// 20,000² pixels take 1.6 GB, and 7.8 GB while they become a PNG. Without that memory the process aborts.
pub const MAX_DIMENSION: u32 = 20_000;

#[derive(Debug, Clone, Copy, Default)]
pub struct FontPaths<'a> {
    pub regular: &'a str,
    pub bold: Option<&'a str>,
    pub mono: Option<&'a str>,
    /// Not used without `mono`.
    pub mono_bold: Option<&'a str>,
    /// Not used yet: for characters that the others lack.
    pub fallback: Option<&'a str>,
}

/// Reads the font files. The regular face does for each other file that is not given or cannot be read.
/// The error is a message for people.
pub fn load_fonts(paths: &FontPaths) -> Result<FontDb, String> {
    let FontPaths { regular, bold, mono, mono_bold, .. } = *paths;
    let read = |path: Option<&str>| path.and_then(|path| std::fs::read(path).ok());
    let unusable = |first: &str, second: Option<&str>, e: FaceError| {
        let second = second.map_or(String::new(), |path| format!(" or {path}"));
        format!("unusable font {first}{second}: {e:?}")
    };
    let data = std::fs::read(regular).map_err(|e| format!("reading font {regular}: {e}"))?;
    let bold_data = read(bold);
    let named = bold.filter(|_| bold_data.is_some());
    let fonts = FontDb::from_bytes(data, bold_data).map_err(|e| unusable(regular, named, e))?;
    let (Some(mono), Some(data)) = (mono, read(mono)) else { return Ok(fonts) };
    let bold_data = read(mono_bold);
    let named = mono_bold.filter(|_| bold_data.is_some());
    fonts.with_mono(data, bold_data).map_err(|e| unusable(mono, named, e))
}

/// The text of each `<style>` element, in document order. Each is a sheet of its own, so that an unclosed
/// comment or block ends with its element.
pub fn extract_css(doc: &Document) -> Vec<String> {
    let mut sheets = Vec::new();
    let mut stack = vec![doc.root()];
    while let Some(id) = stack.pop() {
        let children = doc.children(id);
        if doc.tag_name(id) == Some("style") {
            let mut css = String::new();
            for &c in &children {
                if let NodeKind::Text(t) = doc.kind(c) {
                    css.push_str(t);
                }
            }
            sheets.push(css);
        }
        // What is in a template is no part of the page.
        if doc.tag_name(id) != Some("template") {
            stack.extend(children.into_iter().rev());
        }
    }
    sheets
}

/// Renders a page. `css` is one more author sheet, after those of the document. Infallible.
/// `base` is the folder that the paths of images start from. Without it no image is read.
/// The image is as wide as the viewport and as high as the page, each from 1 to `MAX_DIMENSION`.
pub fn render(html: &str, css: Option<&str>, viewport_width: f32, base: Option<&Path>, fonts: &FontDb) -> Pixmap {
    let (doc, styled) = style_page(html, css);
    let images = load_images(&doc, base);
    let tree = layout(&doc, &styled, Viewport::from_width(viewport_width), &images.sizes(), &FontMeasurer(fonts));
    let (width, height) = image_size(viewport_width, &tree);
    paint(&tree, &doc, &styled, fonts, &images, width, height)
}

/// The bytes of a PNG file.
pub fn encode_png(pixmap: &Pixmap) -> Vec<u8> {
    starfish_png::encode_rgba8(pixmap.width(), pixmap.height(), &pixmap.to_straight_rgba())
        .expect("a pixmap is never empty and has 4 bytes for each pixel")
}

fn style_page(html: &str, css: Option<&str>) -> (Document, StyledTree) {
    let doc = starfish_html::parse(html);
    let mut sheets: Vec<Stylesheet> = extract_css(&doc).iter().map(|css: &String| parse_stylesheet(css)).collect();
    sheets.extend(css.map(parse_stylesheet));
    let styled = style_tree(&doc, &sheets);
    (doc, styled)
}

fn image_size(viewport_width: f32, tree: &BoxTree) -> (u32, u32) {
    (clamp_dimension(viewport_width), clamp_dimension(tree.page_height()))
}

fn clamp_dimension(px: f32) -> u32 {
    if !px.is_finite() {
        return 1;
    }
    (px.round() as u32).clamp(1, MAX_DIMENSION)
}

#[cfg(test)]
mod tests {
    use super::*;
    use starfish_font::DEFAULT_REGULAR_PATH;

    const DEMO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/examples/demo.html");
    const PAGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/page.html");
    const WHITE: Option<[u8; 4]> = Some([255; 4]);

    fn fonts() -> FontDb {
        load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, ..FontPaths::default() }).unwrap()
    }

    fn render_html(html: &str, width: f32) -> Pixmap {
        render(html, None, width, None, &fonts())
    }

    #[test]
    fn extract_css_collects_style_text() {
        let doc = starfish_html::parse(
            "<html><head><style>p{color:red}</style></head><body><div><style>a{}</style></div><style>b{}</style></body></html>",
        );
        assert_eq!(extract_css(&doc), ["p{color:red}", "a{}", "b{}"]);
        assert!(extract_css(&starfish_html::parse("<p>style</p>")).is_empty());
        let template = "<template><style>p{color:red}</style></template><style>a{}</style>";
        assert_eq!(extract_css(&starfish_html::parse(template)), ["a{}"]);
    }

    #[test]
    fn a_broken_style_element_spoils_no_other() {
        for broken in ["/*", "x", "b{", "b{c:url(", "@x", "b{c:'"] {
            let html = format!("<style>{broken}</style><style>body{{background:#ff0000}}</style>");
            assert_eq!(render_html(&html, 10.0).pixel(0, 0), Some([255, 0, 0, 255]), "{broken}");
        }
        // Formatting that goes on from a paragraph is no part of it either.
        let html = "<p><b></p><style>body{background:#ff0000}</style>";
        assert_eq!(render_html(html, 10.0).pixel(0, 0), Some([255, 0, 0, 255]));
        // The later one wins, and `<!-- -->` in one is no part of its text.
        let html = "<style>body{background:#0000ff}</style><style><!-- body{background:#ff0000} --></style>";
        assert_eq!(render_html(html, 10.0).pixel(0, 0), Some([255, 0, 0, 255]));
    }

    #[test]
    fn dimensions_match_viewport_and_height() {
        let pm = render_html("<body style='x'><div>hi</div></body>", 800.0);
        assert_eq!(pm.width(), 800);
        // A line of 19 px between the UA's body margins of 8 px.
        assert_eq!(pm.height(), 35);
    }

    #[test]
    fn empty_html_does_not_panic() {
        let pm = render_html("", 200.0);
        assert_eq!(pm.width(), 200);
        assert!(pm.height() >= 1);
    }

    #[test]
    fn odd_widths_give_an_image_within_bounds() {
        for (width, expected) in [
            (f32::INFINITY, 1),
            (f32::NEG_INFINITY, 1),
            (f32::NAN, 1),
            (0.0, 1),
            (-42.0, 1),
            (0.4, 1),
            (1e9, MAX_DIMENSION),
        ] {
            let pm = render_html("<html><body><p>hi</p></body></html>", width);
            assert_eq!(pm.width(), expected, "for {width}");
            assert!((1..=MAX_DIMENSION).contains(&pm.height()), "for {width}");
        }
    }

    #[test]
    fn a_tall_page_is_cut_at_the_maximum() {
        assert_eq!(render_html("<style>div{height:1e9px}</style><div></div>", 1.0).height(), MAX_DIMENSION);
    }

    #[test]
    fn the_extra_sheet_comes_after_the_document_s() {
        let html = "<style>body{background:#ff0000}</style>";
        let pm = render(html, Some("body{background:#0000ff}"), 10.0, None, &fonts());
        assert_eq!(pm.pixel(0, 0), Some([0, 0, 255, 255]));
        assert_eq!(render_html(html, 10.0).pixel(0, 0), Some([255, 0, 0, 255]));
    }

    #[test]
    fn golden_fixture_dimensions_and_pixels() {
        let pm = render_html(&std::fs::read_to_string(PAGE).unwrap(), 200.0);
        assert_eq!(pm.width(), 200);
        // The box has 60 px of content and 2 * 4 px of border. Then there is a line of text.
        assert!(pm.height() >= 68, "height={}", pm.height());
        assert_eq!(pm.pixel(50, 1), Some([0, 0, 255, 255]));
        assert_eq!(pm.pixel(50, 30), Some([255, 0, 0, 255]));
        assert_eq!(pm.pixel(180, 30), WHITE);
        let below = 68..pm.height().min(100);
        assert!(below.into_iter().any(|y| (0..160).any(|x| pm.pixel(x, y) != WHITE)), "no text below the box");
    }

    #[test]
    fn the_demo_is_800_by_240() {
        let pm = render_html(&std::fs::read_to_string(DEMO).unwrap(), 800.0);
        assert_eq!((pm.width(), pm.height()), (800, 240));
        // The background of the body reaches the corners.
        assert_eq!(pm.pixel(0, 0), Some([0xf0, 0xf4, 0xf8, 255]));
        assert_eq!(pm.pixel(799, 239), Some([0xf0, 0xf4, 0xf8, 255]));
    }

    #[test]
    fn a_pixmap_becomes_a_png() {
        let png = encode_png(&render_html("", 3.0));
        assert_eq!(png[..8], *b"\x89PNG\r\n\x1a\n");
        assert_eq!(png[16..20], [0, 0, 0, 3]);
    }

    #[test]
    fn unusable_fonts_are_errors() {
        let load = |regular, bold, mono, mono_bold| {
            load_fonts(&FontPaths { regular, bold, mono, mono_bold, fallback: None })
        };
        let missing = load("/nonexistent.ttf", None, None, None).err().unwrap();
        assert!(missing.starts_with("reading font /nonexistent.ttf: "), "{missing}");
        let not_a_font = load(DEMO, None, None, None).err().unwrap();
        assert!(not_a_font.starts_with(&format!("unusable font {DEMO}: ")), "{not_a_font}");
        let nowhere = Some("/nonexistent.ttf");
        assert!(load(DEFAULT_REGULAR_PATH, nowhere, nowhere, nowhere).is_ok());
        assert!(load(DEFAULT_REGULAR_PATH, None, Some(DEFAULT_REGULAR_PATH), nowhere).is_ok());
        let not_a_font = load(DEFAULT_REGULAR_PATH, nowhere, Some(DEMO), nowhere).err().unwrap();
        assert!(not_a_font.starts_with(&format!("unusable font {DEMO}: ")), "{not_a_font}");
    }
}
