// Ported from starfish-rs crates/paint/src/lib.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Paints a laid-out page: box tree → display list → pixels.

mod clip;
mod decoration;
mod display;
mod effects;
mod images;
mod order;
mod raster;
mod stroke;
mod svg;
mod svg_path;

use starfish_dom::Document;
use starfish_layout::{BoxTree, FontQuery, LineMetrics, TextMeasurer};
use starfish_font::FontSpec;
use starfish_style::{ComputedStyle, StyledTree};

pub use display::{Corners, PaintCmd, build_display_list};
pub use images::{ImageId, ImageStore};
pub use raster::rasterize;
pub use starfish_font::{FontDb, GlyphBitmap};
pub use starfish_raster::Pixmap;

/// Lets layout measure with a `FontDb`, so that a measured width is what the painter's pen walks, but for
/// what Chrome cuts off the size.
pub struct FontMeasurer<'a>(pub &'a FontDb);

impl TextMeasurer for FontMeasurer<'_> {
    fn measure(&self, text: &str, font: &FontQuery) -> f32 {
        self.0.advance_width(text, &measured(font, self.0))
    }

    fn line_metrics(&self, font: &FontQuery) -> LineMetrics {
        let font = spec(font, self.0);
        let m = self.0.line_metrics(&font);
        LineMetrics { ascent: m.ascent, descent: m.descent, line_gap: m.line_gap, x_height: self.0.x_height(&font) }
    }

    /// Its `x_height` is 0, as only that of the element's own font counts.
    fn fallback_metrics(&self, text: &str, font: &FontQuery) -> Option<LineMetrics> {
        let m = self.0.fallback_metrics(text, &spec(font, self.0))?;
        Some(LineMetrics { ascent: m.ascent, descent: m.descent, line_gap: m.line_gap, x_height: 0.0 })
    }

    /// Of a syllable made of jamo, too, all is at its first char.
    fn char_widths(&self, text: &str, font: &FontQuery) -> Vec<f32> {
        let mut glyphs = self.0.shape(text, &measured(font, self.0)).into_iter().peekable();
        let mut widths = Vec::with_capacity(text.len());
        for (at, c) in text.char_indices() {
            let mut width = 0.0;
            while let Some(g) = glyphs.next_if(|g| g.cluster < at + c.len_utf8()) {
                width += g.x_advance;
            }
            widths.push(width);
        }
        widths
    }
}

/// The font at the size that Chrome takes widths at: in whole 1/64 px. A heading of 18.72 px is 1/4 px
/// narrower by that in 150 px, which can save a line.
fn measured(font: &FontQuery, fonts: &FontDb) -> FontSpec {
    let whole = font.size < 10_000.0;
    let size = if whole { (font.size * 64.0).trunc() / 64.0 } else { font.size };
    FontSpec { size, ..spec(font, fonts) }
}

fn spec(font: &FontQuery, fonts: &FontDb) -> FontSpec {
    FontSpec {
        families: fonts.families(font.family, font.weight.0, font.italic),
        weight: font.weight.0,
        italic: font.italic,
        size: font.size,
        letter_spacing: font.letter_spacing,
    }
}

/// The font that the text of `style` is drawn in. Its size is not cut.
pub fn font_of(style: &ComputedStyle, fonts: &FontDb) -> FontSpec {
    FontSpec { size: style.font_size, ..spec(&FontQuery::of(style), fonts) }
}

/// `build_display_list`, then `rasterize`.
pub fn paint(
    tree: &BoxTree,
    doc: &Document,
    styled: &StyledTree,
    fonts: &FontDb,
    images: &ImageStore,
    width: u32,
    height: u32,
) -> Pixmap {
    let cmds = build_display_list(tree, doc, styled, fonts, images, (width as f32, height as f32));
    rasterize(&cmds, width, height, fonts, images)
}

#[cfg(test)]
mod tests {
    use super::*;
    use starfish_font::Families;
    use starfish_layout::{ImageSizes, Viewport, layout};

    /// The regular face only, as every PC with the default font has it.
    pub(crate) fn fonts() -> FontDb {
        let regular = std::fs::read(starfish_font::DEFAULT_REGULAR_PATH).unwrap();
        FontDb::from_bytes(regular, None).unwrap()
    }

    /// The upright regular face.
    pub(crate) fn plain(size: f32) -> FontSpec {
        FontSpec { families: Families::SANS, weight: 400, italic: false, size, letter_spacing: 0.0 }
    }

    pub(crate) fn page(html: &str, css: &str, width: f32, fonts: &FontDb) -> (Document, StyledTree, BoxTree) {
        let doc = starfish_html::parse(&format!("<!DOCTYPE html>{html}"));
        let styled = starfish_style::style_tree(&doc, &[starfish_css::parse_stylesheet(css)]);
        let tree = layout(&doc, &styled, Viewport::from_width(width), &ImageSizes::new(), &FontMeasurer(fonts));
        (doc, styled, tree)
    }

    fn painted(html: &str, css: &str) -> Pixmap {
        let fonts = fonts();
        let (doc, styled, tree) = page(html, css, 200.0, &fonts);
        paint(&tree, &doc, &styled, &fonts, &ImageStore::new(), 200, 60)
    }

    #[test]
    fn solid_block_pixel_is_background_color() {
        let pm = painted("<div></div>", "body{margin:0} div{width:100px;height:50px;background:#ff0000}");
        assert_eq!((pm.width(), pm.height()), (200, 60));
        assert_eq!(pm.pixel(10, 10), Some([255, 0, 0, 255]));
        assert_eq!(pm.pixel(150, 10), Some([255, 255, 255, 255]));
    }

    #[test]
    fn border_pixel_is_border_color() {
        let pm = painted("<div></div>", "body{margin:0} div{width:100px;height:50px;border:5px solid #0000ff}");
        assert_eq!(pm.pixel(50, 2), Some([0, 0, 255, 255]));
        assert_eq!(pm.pixel(50, 25), Some([255, 255, 255, 255]));
    }

    #[test]
    fn text_region_has_non_white_pixels() {
        let pm = painted("<p>Hello</p>", "body{margin:0} p{margin:0;color:#000000;font-size:20px}");
        let inked = |x: u32, y: u32| pm.pixel(x, y) != Some([255, 255, 255, 255]);
        assert!((0..30).any(|y| (0..120).any(|x| inked(x, y))));
        assert!(!inked(150, 55));
    }

    #[test]
    fn measured_width_is_where_the_pen_ends() {
        let fonts = fonts();
        let family = Vec::new();
        let weight = starfish_style::FontWeight(400);
        let q = FontQuery { family: &family, weight, italic: false, size: 16.0, letter_spacing: 0.0 };
        let mut pen = 0.0;
        for g in fonts.shape("AVfi", &plain(16.0)) {
            pen += g.x_advance;
        }
        assert_eq!(FontMeasurer(&fonts).measure("AVfi", &q), pen);
        let want = LineMetrics { ascent: 15.0, descent: 4.0, line_gap: 0.0, x_height: 8.75 };
        assert_eq!(FontMeasurer(&fonts).line_metrics(&q), want);
    }

    /// Together they are as wide as the text, and what is drawn as one is all at its first char.
    #[test]
    fn each_char_has_its_width() {
        let fonts = fonts();
        let weight = starfish_style::FontWeight(400);
        let of = |text: &str, size: f32, letter_spacing: f32| {
            let q = FontQuery { family: &[], weight, italic: false, size, letter_spacing };
            let widths = FontMeasurer(&fonts).char_widths(text, &q);
            assert_eq!(widths.len(), text.chars().count(), "{text}");
            let sum = widths.iter().fold(0.0, |sum, w| sum + w);
            assert!((sum - FontMeasurer(&fonts).measure(text, &q)).abs() < 0.001, "{text}");
            widths
        };
        // The kerning is at the first of the two.
        let (pair, alone) = (of("AV", 16.0, 0.0), of("A", 16.0, 0.0));
        assert!(pair[0] < alone[0] - 0.5);
        assert_eq!(pair[1], of("V", 16.0, 0.0)[0]);
        // A ligature and a mark.
        let office = of("office", 16.0, 0.0);
        assert!(office[1] > 10.0 && office[2..4] == [0.0, 0.0]);
        assert_eq!(of("e\u{301}a", 16.0, 0.0)[1], 0.0);
        // At the size that is cut, as `measure` has it.
        assert!(of("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", 18.72, 3.0)[0] > 14.0);
        assert!(of("", 16.0, 0.0).is_empty());
    }

    /// As measured in Chrome, in 1/64 px, rounded up.
    #[test]
    fn widths_in_all_kinds_of_fonts() {
        let read = |path: &str| std::fs::read(path).unwrap();
        let bold = read(starfish_font::DEFAULT_BOLD_PATH);
        let mono_bold = read(starfish_font::DEFAULT_MONO_BOLD_PATH);
        let fonts = FontDb::from_bytes(read(starfish_font::DEFAULT_REGULAR_PATH), Some(bold)).unwrap();
        let fonts = fonts.with_mono(read(starfish_font::DEFAULT_MONO_PATH), Some(mono_bold)).unwrap();
        for (css, text, want) in [
            ("letter-spacing:3px", "office", 3977.0),
            ("letter-spacing:-1px", "office", 2441.0),
            ("letter-spacing:.33px", "office", 2952.0),
            ("letter-spacing:.05em", "aaaaaaaaaa", 6787.0),
            ("letter-spacing:-.3px", "aaaaaaaaaa", 6084.0),
            ("letter-spacing:3px", "a\u{ad}b", 1662.0),
            ("letter-spacing:1px;font-family:monospace;font-size:16px", "ffi", 2042.0),
            ("font-style:italic", "jumps", 3115.0),
            ("font-style:oblique;font-weight:700", "jumps", 3490.0),
            ("font-family:monospace;font-size:18.72px", "jumps", 3604.0),
            ("font:italic bold 13.33px monospace", "jumps", 2568.0),
        ] {
            let (_, styled, tree) = page(&format!("<p>{text}"), &format!("p{{{css}}}"), 800.0, &fonts);
            let run = tree.preorder().into_iter().map(|id| tree.get(id)).find(|b| b.text.is_some()).unwrap();
            let style = styled.get(run.style.node()).unwrap();
            let width = FontMeasurer(&fonts).measure(text, &FontQuery::of(style));
            assert_eq!((width * 64.0).ceil(), want, "{css}: {text}");
            // The pen goes as far, but for the size that is cut.
            assert!((fonts.advance_width(text, &font_of(style, &fonts)) - width).abs() < 0.06, "{css}: {text}");
        }
    }

    #[test]
    fn the_metrics_of_the_fallback_are_those_of_its_face() {
        let read = |path: &str| std::fs::read(path).unwrap();
        let mono = FontDb::from_bytes(read(starfish_font::DEFAULT_MONO_PATH), None).unwrap();
        let fonts = mono.with_fallback(read(starfish_font::DEFAULT_REGULAR_PATH)).unwrap();
        let weight = starfish_style::FontWeight(400);
        let q = FontQuery { family: &[], weight, italic: false, size: 16.0, letter_spacing: 0.0 };
        let metrics = ["a", "a\u{5d0}"].map(|text| FontMeasurer(&fonts).fallback_metrics(text, &q));
        let want = LineMetrics { ascent: 15.0, descent: 4.0, line_gap: 0.0, x_height: 0.0 };
        assert_eq!(metrics, [None, Some(want)]);
    }

    #[test]
    fn widths_are_at_a_size_in_64ths() {
        let fonts = fonts();
        let family = Vec::new();
        let weight = starfish_style::FontWeight(400);
        let measure = |size: f32| {
            let q = FontQuery { family: &family, weight, italic: false, size, letter_spacing: 0.0 };
            FontMeasurer(&fonts).measure("mm", &q)
        };
        for (size, in_64ths) in [(13.3, 851.0), (19.2, 1228.0), (18.73, 1198.0), (18.7, 1196.0)] {
            assert_eq!(measure(size), fonts.advance_width("mm", &plain(in_64ths / 64.0)), "{size}");
        }
        assert_eq!(measure(12_345.677), fonts.advance_width("mm", &plain(12_345.677)));
    }

    // From starfish-rs crates/paint/src/lib.rs @ 1a56606.

    fn near(pm: &Pixmap, x: u32, y: u32, gray: u8) {
        let [r, g, b, a] = pm.pixel(x, y).unwrap();
        assert!([r, g, b].iter().all(|c| c.abs_diff(gray) <= 1) && a == 255, "{:?}, not {gray}", [r, g, b, a]);
    }

    #[test]
    fn opacity_half_black_over_white_is_grey() {
        let pm = painted("<div></div>", "body{margin:0} div{width:50px;height:50px;background:#000000;opacity:0.5}");
        near(&pm, 10, 10, 128);
    }

    #[test]
    fn nested_opacity_multiplies() {
        let css = "body{margin:0} div{opacity:0.5;width:50px;height:50px} #i{background:#000000}";
        near(&painted("<div id='o'><div id='i'></div></div>", css), 10, 10, 191);
    }

    #[test]
    fn solid_block_no_regression_after_migration() {
        let pm = painted("<div></div>", "body{margin:0} div{width:100px;height:50px;background:#ff0000}");
        assert_eq!(pm.pixel(10, 10), Some([255, 0, 0, 255]));
        assert_eq!(pm.pixel(150, 10), Some([255, 255, 255, 255]));
    }

    fn rgb(pm: &Pixmap, x: u32, y: u32) -> [u8; 3] {
        let [r, g, b, _] = pm.pixel(x, y).unwrap();
        [r, g, b]
    }

    /// One `<div>` on a page of 200 x 200.
    fn div(css: &str) -> Pixmap {
        let fonts = fonts();
        let (doc, styled, tree) = page("<div></div>", &format!("body{{margin:0}} div{{{css}}}"), 200.0, &fonts);
        paint(&tree, &doc, &styled, &fonts, &ImageStore::new(), 200, 200)
    }

    #[test]
    fn gradient_to_bottom_varies_top_to_bottom() {
        let pm = div("width:100px;height:100px;background:linear-gradient(to bottom, #ff0000, #0000ff)");
        let ([rt, _, bt], [rb, _, bb]) = (rgb(&pm, 50, 2), rgb(&pm, 50, 97));
        assert!(rt > bt && bb > rb && rb < rt && bt < bb);
    }

    #[test]
    fn gradient_to_right_varies_left_to_right() {
        let pm = div("width:100px;height:100px;background:linear-gradient(to right, #ff0000, #0000ff)");
        let ([rl, _, bl], [rr, _, br]) = (rgb(&pm, 2, 50), rgb(&pm, 97, 50));
        assert!(rl > bl && br > rr);
    }

    #[test]
    fn rounded_corner_is_background_through() {
        let pm = div("width:100px;height:100px;background:#ff0000;border-radius:30px");
        assert_eq!([(1, 1), (50, 50), (50, 1)].map(|(x, y)| rgb(&pm, x, y)), [[255; 3], [255, 0, 0], [255, 0, 0]]);
    }

    #[test]
    fn box_shadow_paints_dark_pixels_at_offset() {
        let pm = div("width:50px;height:50px;background:#ffffff;box-shadow:10px 10px 0 0 #000000");
        assert_eq!([(58, 58), (25, 25), (110, 110)].map(|(x, y)| rgb(&pm, x, y)), [[0; 3], [255; 3], [255; 3]]);
    }

    #[test]
    fn box_shadow_blur_is_a_gradient() {
        let pm = div("width:50px;height:50px;background:#ffffff;box-shadow:0px 0px 8px 0 #000000");
        assert!((50..70).any(|x| (21..235).contains(&rgb(&pm, x, 25)[0])));
    }

    #[test]
    fn rounded_border_no_bg_interior_is_canvas() {
        let pm = div("width:100px;height:100px;border:10px solid #ff0000;border-radius:20px");
        assert_eq!([(50, 50), (50, 5)].map(|(x, y)| rgb(&pm, x, y)), [[255; 3], [255, 0, 0]]);
    }

    #[test]
    fn rounded_border_opaque_bg_interior_is_bg() {
        let pm = div("width:100px;height:100px;background:#00ff00;border:10px solid #0000ff;border-radius:20px");
        assert_eq!([(50, 50), (50, 5)].map(|(x, y)| rgb(&pm, x, y)), [[0, 255, 0], [0, 0, 255]]);
    }

    #[test]
    fn thick_border_on_small_box_no_panic() {
        let pm = div("width:50px;height:50px;border:40px solid #ff0000;border-radius:20px");
        assert_eq!(rgb(&pm, 65, 10), [255, 0, 0]);
    }

    #[test]
    fn huge_box_shadow_blur_does_not_panic() {
        let start = std::time::Instant::now();
        let pm = div("width:50px;height:50px;background:#ffffff;box-shadow:0 0 99999999px #000000");
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
        assert_eq!((pm.width(), pm.height()), (200, 200));
    }

    // Of its commit 9ca8365.

    #[test]
    fn transform_translate_moves_pixels() {
        let pm = div("width:40px;height:40px;background:#ff0000;transform:translate(50px,30px)");
        assert_eq!([(5, 5), (70, 50)].map(|(x, y)| rgb(&pm, x, y)), [[255; 3], [255, 0, 0]]);
    }

    #[test]
    fn transform_does_not_affect_layout() {
        let css = "body{margin:0} #a{width:100px;height:40px;transform:translate(80px,0)} #b{width:100px;height:20px;background:#00ff00}";
        assert_eq!(rgb(&painted("<div id=a></div><div id=b></div>", css), 10, 50), [0, 255, 0]);
    }

    #[test]
    fn no_transform_render_byte_identical() {
        let css = "width:60px;height:40px;background:#0000ff";
        assert_eq!(div(css).data(), div(&format!("{css};transform:none")).data());
    }

    // Not from there.

    #[test]
    fn nothing_shows_outside_a_round_border() {
        // The upper right radius that is left inside the border is longer than that side.
        let css = "width:67px;height:26px;border:solid #0000ff;border-width:0 5px 35px 35px;border-radius:0 55px 0 0";
        for background in ["#00ff00", "linear-gradient(#00ff00,#00ff00)"] {
            let pm = div(&format!("{css};background:{background}"));
            let seen = [(78, 0), (95, 15), (50, 5), (98, 27)].map(|(x, y)| rgb(&pm, x, y));
            assert_eq!(seen, [[255; 3], [255; 3], [0, 255, 0], [0, 0, 255]], "{background}");
        }
    }

    #[test]
    fn what_overlaps_in_a_layer_does_not_show_through() {
        let css = "body{margin:0} div{opacity:.5} p{margin:0;width:20px;height:20px;background:#000000} #b{margin-top:-10px}";
        let pm = painted("<div><p></p><p id=b></p></div>", css);
        near(&pm, 5, 5, 128);
        near(&pm, 5, 15, 128);
        near(&pm, 5, 25, 128);
    }

    #[test]
    fn a_box_in_translucent_inline_elements_is_translucent() {
        let css = "body{margin:0} b{opacity:.5} i{display:inline-block;width:20px;height:15px;background:#000000}";
        near(&painted("<b><i></i></b>", css), 5, 5, 128);
        near(&painted("<b><b><i></i></b></b>", css), 5, 5, 191);
    }

    #[test]
    fn opacity_nests_as_deep_as_a_document() {
        let html = format!("{}<p></p>", "<div>".repeat(500));
        let css = "body{margin:0} div{opacity:.9999} p{margin:0;width:50px;height:50px;background:#000000}";
        let pm = painted(&html, css);
        // 0.9999 to the 500th is 0.95. Each layer rounds.
        assert!(pm.pixel(10, 10).unwrap()[0] < 60, "{:?}", pm.pixel(10, 10));
        assert_eq!(pm.pixel(60, 10), Some([255; 4]));
    }
}
