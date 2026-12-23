// Ported from starfish-rs crates/layout/src/block.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The lengths of a style in px: edges, and the size and limits of each axis.

use starfish_style::{BoxSizing, ComputedStyle, Length};

use crate::dimensions::{Dimensions, EdgeSizes};

/// Resolve a `Length` against `basis`. `Auto` → `None`.
pub(crate) fn resolve(len: Length, basis: f32) -> Option<f32> {
    match len {
        Length::Px(v) => Some(v),
        Length::Percent(p) => Some(p / 100.0 * basis),
        Length::Calc { percent, px } => Some(basis * percent / 100.0 + px),
        Length::Auto => None,
    }
}

/// Resolve a `Length` used as a definite value (`Auto` → 0).
pub(crate) fn resolve_or_zero(len: Length, basis: f32) -> f32 {
    resolve(len, basis).unwrap_or(0.0)
}

/// Resolve a `Length` against a size that may not be known: a percentage of it is then `None`.
pub(crate) fn resolve_if_known(len: Length, basis: Option<f32>) -> Option<f32> {
    match (len, basis) {
        (len, None) if len.has_percent() => None,
        (len, basis) => resolve(len, basis.unwrap_or(0.0)),
    }
}

/// The gap between flex items. Without a `basis` a percentage of it is 0.
pub(crate) fn gap(len: Length, basis: Option<f32>) -> f32 {
    resolve_or_zero(len, basis.unwrap_or(0.0)).max(0.0)
}

/// The padding, border and margin of a box in a containing block `cb_width` wide (which vertical
/// percentages are of, too). `auto` margins are 0, and so is `content`.
pub(crate) fn edges(style: &ComputedStyle, cb_width: f32) -> Dimensions {
    let of = |l: Length| resolve_or_zero(l, cb_width);
    // A sum can be negative where neither of the two is allowed to.
    let padding = |l: Length| of(l).max(0.0);
    Dimensions {
        padding: EdgeSizes {
            top: padding(style.padding_top),
            right: padding(style.padding_right),
            bottom: padding(style.padding_bottom),
            left: padding(style.padding_left),
        },
        border: EdgeSizes {
            top: style.border_top_width,
            right: style.border_right_width,
            bottom: style.border_bottom_width,
            left: style.border_left_width,
        },
        margin: EdgeSizes {
            top: of(style.margin_top),
            right: of(style.margin_right),
            bottom: of(style.margin_bottom),
            left: of(style.margin_left),
        },
        ..Dimensions::default()
    }
}

/// The size of one axis and its limits, in px of the content box. Only here `box-sizing` counts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Limits {
    pub size: Option<f32>,
    pub min: f32,
    pub max: f32,
}

impl Limits {
    /// Cut to `max`, then raise to `min`, which wins.
    pub(crate) fn clamp(self, v: f32) -> f32 {
        v.min(self.max).max(self.min)
    }

    /// The size within its limits.
    pub(crate) fn known(self) -> Option<f32> {
        self.size.map(|v| self.clamp(v))
    }

    /// A size without limits.
    pub(crate) fn fixed(size: Option<f32>) -> Limits {
        Limits {
            size,
            min: 0.0,
            max: f32::INFINITY,
        }
    }
}

/// `pb` is the padding + border of the axis. Without a `basis` a size with a percentage is `None`, such a
/// maximum is infinite, and in a minimum the percentage is 0.
pub(crate) fn width_limits(style: &ComputedStyle, basis: Option<f32>, pb: f32) -> Limits {
    limits(
        style,
        [style.width, style.min_width, style.max_width],
        basis,
        pb,
    )
}

pub(crate) fn height_limits(style: &ComputedStyle, basis: Option<f32>, pb: f32) -> Limits {
    limits(
        style,
        [style.height, style.min_height, style.max_height],
        basis,
        pb,
    )
}

fn limits(style: &ComputedStyle, lengths: [Length; 3], basis: Option<f32>, pb: f32) -> Limits {
    let outside = match style.box_sizing {
        BoxSizing::ContentBox => 0.0,
        BoxSizing::BorderBox => pb,
    };
    let [size, min, max] =
        lengths.map(|l| resolve_if_known(l, basis).map(|v| (v - outside).max(0.0)));
    Limits {
        size,
        min: min.unwrap_or_else(|| (resolve_or_zero(lengths[1], 0.0) - outside).max(0.0)),
        max: max.unwrap_or(f32::INFINITY),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_of_the_content_box() {
        use BoxSizing::{BorderBox, ContentBox};
        use Length::{Auto, Calc, Percent, Px};
        let inf = f32::INFINITY;
        // `size`, `min` and `max` of a box with 30 px of padding and border in one 200 px long.
        for (sizing, lengths, known, unknown) in [
            (
                ContentBox,
                [Auto, Auto, Auto],
                (None, 0.0, inf),
                (None, 0.0, inf),
            ),
            (
                BorderBox,
                [Auto, Auto, Auto],
                (None, 0.0, inf),
                (None, 0.0, inf),
            ),
            (
                ContentBox,
                [Px(50.0), Px(10.0), Px(90.0)],
                (Some(50.0), 10.0, 90.0),
                (Some(50.0), 10.0, 90.0),
            ),
            (
                BorderBox,
                [Px(50.0), Px(10.0), Px(90.0)],
                (Some(20.0), 0.0, 60.0),
                (Some(20.0), 0.0, 60.0),
            ),
            (
                ContentBox,
                [Percent(50.0), Percent(10.0), Percent(75.0)],
                (Some(100.0), 20.0, 150.0),
                (None, 0.0, inf),
            ),
            (
                BorderBox,
                [Percent(50.0), Percent(10.0), Percent(75.0)],
                (Some(70.0), 0.0, 120.0),
                (None, 0.0, inf),
            ),
            (
                ContentBox,
                [(50.0, 5.0), (10.0, -30.0), (75.0, -10.0)].map(|(percent, px)| Calc { percent, px }),
                (Some(105.0), 0.0, 140.0),
                (None, 0.0, inf),
            ),
            (
                ContentBox,
                [Auto, Calc { percent: 10.0, px: 50.0 }, Auto],
                (None, 70.0, inf),
                (None, 50.0, inf),
            ),
            (
                BorderBox,
                [Auto, Calc { percent: 10.0, px: 50.0 }, Auto],
                (None, 40.0, inf),
                (None, 20.0, inf),
            ),
            (
                BorderBox,
                [Percent(50.0), Px(40.0), Auto],
                (Some(70.0), 10.0, inf),
                (None, 10.0, inf),
            ),
        ] {
            let mut style = ComputedStyle::initial();
            style.box_sizing = sizing;
            [style.width, style.min_width, style.max_width] = lengths;
            [style.height, style.min_height, style.max_height] = lengths;
            for (basis, (size, min, max)) in [(Some(200.0), known), (None, unknown)] {
                let want = Limits { size, min, max };
                assert_eq!(
                    width_limits(&style, basis, 30.0),
                    want,
                    "{sizing:?} {lengths:?}"
                );
                assert_eq!(
                    height_limits(&style, basis, 30.0),
                    want,
                    "{sizing:?} {lengths:?}"
                );
            }
        }
    }

    #[test]
    fn gaps() {
        let calc = |px: f32| Length::Calc { percent: 10.0, px };
        for (len, known, unknown) in [
            (calc(5.0), 25.0, 5.0),
            (calc(-50.0), 0.0, 0.0),
            (Length::Percent(10.0), 20.0, 0.0),
            (Length::Px(3.0), 3.0, 3.0),
        ] {
            assert_eq!((gap(len, Some(200.0)), gap(len, None)), (known, unknown), "{len:?}");
        }
    }

    #[test]
    fn each_axis_reads_its_own_properties() {
        let mut style = ComputedStyle::initial();
        [style.width, style.min_width, style.max_width] = [1.0, 2.0, 3.0].map(Length::Px);
        [style.height, style.min_height, style.max_height] = [4.0, 5.0, 6.0].map(Length::Px);
        let of = |size: f32, min: f32, max: f32| Limits {
            size: Some(size),
            min,
            max,
        };
        assert_eq!(width_limits(&style, None, 0.0), of(1.0, 2.0, 3.0));
        assert_eq!(height_limits(&style, None, 0.0), of(4.0, 5.0, 6.0));
    }

    #[test]
    fn the_minimum_wins() {
        let l = Limits {
            size: None,
            min: 50.0,
            max: 20.0,
        };
        assert_eq!([0.0, 30.0, 90.0].map(|v| l.clamp(v)), [50.0; 3]);
        let l = Limits {
            size: None,
            min: 20.0,
            max: 50.0,
        };
        assert_eq!([0.0, 30.0, 90.0].map(|v| l.clamp(v)), [20.0, 30.0, 50.0]);
        assert_eq!(Limits::fixed(None).clamp(1e30), 1e30);
    }

    #[test]
    fn edges_are_of_the_width() {
        let mut style = ComputedStyle::initial();
        style.margin_top = Length::Percent(10.0);
        style.margin_left = Length::Auto;
        style.padding_bottom = Length::Percent(5.0);
        style.border_right_width = 3.0;
        style.margin_bottom = Length::Calc { percent: 10.0, px: -50.0 };
        style.padding_top = Length::Calc { percent: 10.0, px: -50.0 };
        style.padding_left = Length::Calc { percent: 10.0, px: 1.0 };
        let d = edges(&style, 200.0);
        assert_eq!((d.margin.top, d.margin.left), (20.0, 0.0));
        assert_eq!((d.padding.bottom, d.border.right), (10.0, 3.0));
        assert_eq!((d.margin.bottom, d.padding.top, d.padding.left), (-30.0, 0.0, 21.0));
        assert_eq!(d.content, crate::Rect::default());
    }
}
