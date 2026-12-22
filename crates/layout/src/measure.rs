// Ported from starfish-rs crates/layout/src/measure.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Text measurement abstraction. The engine injects a font-backed
//! implementation.

use starfish_style::{ComputedStyle, FontWeight};

/// Whole-pixel metrics of one line. The `Normal` line height is
/// `ascent + descent + line_gap`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineMetrics {
    pub ascent: f32,
    pub descent: f32,
    pub line_gap: f32,
}

impl LineMetrics {
    pub fn normal_line_height(&self) -> f32 {
        self.ascent + self.descent + self.line_gap
    }
}

/// What picks a face and its size. M1 does not look at `family`: `weight`
/// alone picks the face.
#[derive(Debug, Clone, Copy)]
pub struct FontQuery<'a> {
    pub family: &'a [String],
    pub weight: FontWeight,
    pub size: f32,
}

impl<'a> FontQuery<'a> {
    pub fn of(style: &'a ComputedStyle) -> FontQuery<'a> {
        FontQuery {
            family: &style.font_family,
            weight: style.font_weight,
            size: style.font_size,
        }
    }
}

/// Where layout gets text widths and line metrics. Passed as a generic
/// argument, never as `dyn`.
pub trait TextMeasurer {
    /// Advance width in px of `text`: one word without spaces, or `" "`.
    fn measure(&self, text: &str, font: &FontQuery) -> f32;
    fn line_metrics(&self, font: &FontQuery) -> LineMetrics;
}

/// For tests: every char (incl. space) advances `0.5 * size`, and the metrics
/// are 0.8 / 0.2 / 0.2 of `size`. Makes word widths predictable.
pub struct DefaultMeasurer;

impl TextMeasurer for DefaultMeasurer {
    fn measure(&self, text: &str, font: &FontQuery) -> f32 {
        text.chars().count() as f32 * 0.5 * font.size
    }

    fn line_metrics(&self, font: &FontQuery) -> LineMetrics {
        LineMetrics {
            ascent: font.size * 0.8,
            descent: font.size * 0.2,
            line_gap: font.size * 0.2,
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
            size,
        }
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

    #[test]
    fn default_line_metrics() {
        let lm = DefaultMeasurer.line_metrics(&font(10.0, 400));
        assert_eq!(lm.ascent, 8.0);
        assert_eq!(lm.descent, 2.0);
        assert_eq!(lm.normal_line_height(), 12.0);
    }
}
