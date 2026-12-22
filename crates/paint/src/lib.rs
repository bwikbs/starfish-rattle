// Ported from starfish-rs crates/paint/src/lib.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Paints a laid-out page: box tree → display list → pixels.

mod display;
mod raster;

use starfish_dom::Document;
use starfish_layout::{BoxTree, FontQuery, LineMetrics, TextMeasurer};
use starfish_style::StyledTree;

pub use display::{PaintCmd, build_display_list};
pub use raster::rasterize;
pub use starfish_font::{FontDb, GlyphBitmap};
pub use starfish_raster::Pixmap;

/// Lets layout measure with a `FontDb`, so that a measured width is what the painter's pen walks.
pub struct FontMeasurer<'a>(pub &'a FontDb);

impl TextMeasurer for FontMeasurer<'_> {
    fn measure(&self, text: &str, font: &FontQuery) -> f32 {
        self.0.advance_width(text, font.weight.0, font.size)
    }

    fn line_metrics(&self, font: &FontQuery) -> LineMetrics {
        let m = self.0.line_metrics(font.weight.0, font.size);
        LineMetrics { ascent: m.ascent, descent: m.descent, line_gap: m.line_gap }
    }
}

/// `build_display_list`, then `rasterize`.
pub fn paint(tree: &BoxTree, doc: &Document, styled: &StyledTree, fonts: &FontDb, width: u32, height: u32) -> Pixmap {
    let cmds = build_display_list(tree, doc, styled, fonts, (width as f32, height as f32));
    rasterize(&cmds, width, height, fonts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use starfish_layout::{ImageSizes, Viewport, layout};

    /// The regular face only, as every PC with the default font has it.
    pub(crate) fn fonts() -> FontDb {
        let regular = std::fs::read(starfish_font::DEFAULT_REGULAR_PATH).unwrap();
        FontDb::from_bytes(regular, None).unwrap()
    }

    pub(crate) fn page(html: &str, css: &str, width: f32, fonts: &FontDb) -> (Document, StyledTree, BoxTree) {
        let doc = starfish_html::parse(html);
        let styled = starfish_style::style_tree(&doc, &[starfish_css::parse_stylesheet(css)]);
        let tree = layout(&doc, &styled, Viewport::from_width(width), &ImageSizes::new(), &FontMeasurer(fonts));
        (doc, styled, tree)
    }

    fn painted(html: &str, css: &str) -> Pixmap {
        let fonts = fonts();
        let (doc, styled, tree) = page(html, css, 200.0, &fonts);
        paint(&tree, &doc, &styled, &fonts, 200, 60)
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
        let q = FontQuery { family: &family, weight: starfish_style::FontWeight(400), size: 16.0 };
        let mut pen = 0.0;
        for g in fonts.shape("AVfi", 400, 16.0) {
            pen += g.x_advance;
        }
        assert_eq!(FontMeasurer(&fonts).measure("AVfi", &q), pen);
        assert_eq!(FontMeasurer(&fonts).line_metrics(&q), LineMetrics { ascent: 15.0, descent: 4.0, line_gap: 0.0 });
    }
}
