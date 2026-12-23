// Ported from starfish-rs crates/layout/src/measure.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Text measurement abstraction. The engine injects a font-backed
//! implementation.

use starfish_style::{ComputedStyle, FontWeight};

/// Whole-pixel metrics of one line. The `Normal` line height is
/// `ascent + descent + line_gap`. `x_height` is the height of an `x`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineMetrics {
    pub ascent: f32,
    pub descent: f32,
    pub line_gap: f32,
    pub x_height: f32,
}

impl LineMetrics {
    pub fn normal_line_height(&self) -> f32 {
        self.ascent + self.descent + self.line_gap
    }
}

/// What picks a face, its size and how it is written.
#[derive(Debug, Clone, Copy)]
pub struct FontQuery<'a> {
    pub family: &'a [String],
    pub weight: FontWeight,
    pub italic: bool,
    pub size: f32,
    pub letter_spacing: f32,
}

impl<'a> FontQuery<'a> {
    pub fn of(style: &'a ComputedStyle) -> FontQuery<'a> {
        FontQuery {
            family: &style.font_family,
            weight: style.font_weight,
            italic: style.italic,
            size: text_size(style.font_size),
            letter_spacing: style.letter_spacing,
        }
    }
}

/// The size Chrome takes line metrics at: cut to 1/100 px. For widths it cuts that to 1/64 px, which
/// is up to who measures.
fn text_size(size: f32) -> f32 {
    if size.abs() < 10_000.0 {
        (size * 100.0).trunc() / 100.0
    } else {
        size
    }
}

/// Where layout gets text widths and line metrics. Passed as a generic
/// argument, never as `dyn`.
pub trait TextMeasurer {
    /// Advance width in px of `text`: one word without spaces, or `" "`.
    fn measure(&self, text: &str, font: &FontQuery) -> f32;
    fn line_metrics(&self, font: &FontQuery) -> LineMetrics;

    /// The metrics of the face that draws what `font` has no glyphs for, if `text` needs it.
    fn fallback_metrics(&self, _text: &str, _font: &FontQuery) -> Option<LineMetrics> {
        None
    }

    /// The width of each char of `text`, with kerning, a ligature's at its first char.
    fn char_widths(&self, text: &str, font: &FontQuery) -> Vec<f32> {
        text.chars()
            .map(|c| self.measure(c.encode_utf8(&mut [0; 4]), font))
            .collect()
    }
}

/// For tests: every char (incl. space) advances `0.5 * size`, and the metrics
/// are 0.8 / 0.2 / 0.2 of `size`. The letter spacing is added to it. Makes word widths predictable.
pub struct DefaultMeasurer;

impl TextMeasurer for DefaultMeasurer {
    fn measure(&self, text: &str, font: &FontQuery) -> f32 {
        text.chars().count() as f32 * (0.5 * font.size + font.letter_spacing)
    }

    fn line_metrics(&self, font: &FontQuery) -> LineMetrics {
        LineMetrics {
            ascent: font.size * 0.8,
            descent: font.size * 0.2,
            line_gap: font.size * 0.2,
            x_height: font.size * 0.5,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font(size: f32, weight: u16) -> FontQuery<'static> {
        FontQuery {
            family: &[],
            weight: FontWeight(weight),
            italic: false,
            size,
            letter_spacing: 0.0,
        }
    }

    /// As measured in Chrome.
    #[test]
    fn text_sizes_are_cut() {
        for (size, want) in [
            (16.0, 16.0),
            (16.5, 16.5),
            (18.703125, 18.7),
            (17.129, 17.12),
        ] {
            assert_eq!(text_size(size), want, "{size}");
        }
        assert_eq!([0.0, 1e30].map(text_size), [0.0, 1e30]);
    }

    #[test]
    fn default_per_char_width() {
        let m = DefaultMeasurer;
        // 5 chars * 0.5 * 16 = 40.
        assert_eq!(m.measure("hello", &font(16.0, 400)), 40.0);
        // space counts as a char.
        assert_eq!(m.measure(" ", &font(20.0, 700)), 10.0);
        assert_eq!(m.measure("", &font(16.0, 400)), 0.0);
    }

    // From starfish-rs crates/layout/src/lib.rs @ 8866dd1.
    #[test]
    fn letter_spacing_widens_word_width() {
        let doc = starfish_html::parse("<html><body><p id='p'>abc</p></body></html>");
        let css = "body{margin:0} p{margin:0;font-size:10px;letter-spacing:5px}";
        let styled = starfish_style::style_tree(&doc, &[starfish_css::parse_stylesheet(css)]);
        let (viewport, images) = (crate::Viewport::from_width(800.0), crate::ImageSizes::new());
        let tree = crate::layout(&doc, &styled, viewport, &images, &DefaultMeasurer);
        let word = tree.preorder().into_iter().map(|id| tree.get(id)).find(|b| b.text.is_some()).unwrap();
        // 3 * 0.5 * 10, and 3 * 5.
        assert_eq!(word.dimensions.content.width, 30.0);
    }

    #[test]
    fn default_methods() {
        let font = font(16.0, 400);
        assert_eq!(DefaultMeasurer.char_widths("a\u{ac00} ", &font), [8.0; 3]);
        assert_eq!(DefaultMeasurer.fallback_metrics("\u{ac00}", &font), None);
    }

    #[test]
    fn a_query_is_of_the_style() {
        let mut style = ComputedStyle::initial();
        (style.italic, style.letter_spacing) = (true, 2.0);
        let q = FontQuery::of(&style);
        assert_eq!((q.italic, q.size, q.letter_spacing), (true, 16.0, 2.0));
    }

    #[test]
    fn default_line_metrics() {
        let lm = DefaultMeasurer.line_metrics(&font(10.0, 400));
        assert_eq!(lm.ascent, 8.0);
        assert_eq!(lm.descent, 2.0);
        assert_eq!(lm.normal_line_height(), 12.0);
    }
}
