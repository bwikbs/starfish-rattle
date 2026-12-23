// Ported from starfish-rs crates/layout/src/block.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The lengths of a style in px: edges, and the size and limits of each axis.

use starfish_style::{BoxSizing, ComputedStyle, Length};

use crate::dimensions::{Dimensions, EdgeSizes};

/// From here on an `f32` has nothing below 1/64 px, and 64 times it can be too large for one.
const LARGE: f32 = 131_072.0;

/// `v` in whole 1/64 px, which is how Chrome has all lengths: toward 0. It does so with the lengths
/// of a style, with parts and halves of a length, and with the other side of an image.
pub(crate) fn cut(v: f32) -> f32 {
    if v.abs() < LARGE {
        (v * 64.0).trunc() / 64.0
    } else {
        v
    }
}

/// As `cut`, but up, as Chrome has the widths of texts.
pub(crate) fn cut_up(v: f32) -> f32 {
    if v.abs() < LARGE {
        (v * 64.0).ceil() / 64.0
    } else {
        v
    }
}

/// As `cut`, but to the nearest, and a half up: places that are found by adding up parts.
pub(crate) fn nearest(v: f32) -> f32 {
    if v.abs() < LARGE {
        (v * 64.0 + 0.5).floor() / 64.0
    } else {
        v
    }
}

/// Resolve a `Length` against `basis`. `Auto` → `None`.
pub(crate) fn resolve(len: Length, basis: f32) -> Option<f32> {
    match len {
        Length::Px(v) => Some(cut(v)),
        // In this order: 29 % of 100 px are 29 px.
        Length::Percent(p) => Some(cut(basis * p / 100.0)),
        // The sum is cut, and not its parts.
        Length::Calc { percent, px } => Some(cut(basis * percent / 100.0 + px)),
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

    /// In 1/64 px, as measured in Chrome.
    #[test]
    fn lengths_are_cut_to_64ths() {
        use Length::{Percent, Px};
        let calc = |percent: f32, px: f32| Length::Calc { percent, px };
        for (length, basis, want) in [
            (Px(10.009), 0.0, 640.0),
            (Px(5.99), 0.0, 383.0),
            (Px(-7.03), 0.0, -449.0),
            (Px(0.01), 0.0, 0.0),
            (Percent(33.333), 400.0, 8533.0),
            (Percent(-3.333), 400.0, -853.0),
            // Not a bit less, as with `p / 100.0` first.
            (Percent(13.0), 225.0, 29.25 * 64.0),
            (Percent(42.0), 75.0, 31.5 * 64.0),
            (Percent(29.0), 100.0, 29.0 * 64.0),
            // 2133.33 and 321.92 in 1/64 px, whose sum is cut once; with nothing to be a part of, too.
            (calc(33.3333, 5.03), 100.0, 2455.0),
            (calc(33.3333, 5.03), 0.0, 321.0),
            (calc(33.3333, -33.35), 100.0, -1.0),
        ] {
            assert_eq!(resolve(length, basis), Some(want / 64.0), "{length:?}");
        }
        assert_eq!(gap(calc(33.3333, 5.03), Some(100.0)), 2455.0 / 64.0);
        assert_eq!(gap(calc(33.3333, 5.03), None), 321.0 / 64.0);
    }

    #[test]
    fn long_lengths_stay() {
        for v in [
            131_072.02,
            262_143.98,
            262_144.03,
            1e9,
            1e38,
            f32::MAX,
            f32::INFINITY,
        ] {
            for v in [v, -v] {
                assert_eq!([cut(v), cut_up(v), nearest(v)], [v; 3]);
            }
        }
        assert!(cut(f32::NAN).is_nan());
        let some = [1.01, -1.01, 1.0, 0.0078125, -0.0078125].map(|v: f32| v);
        assert_eq!(some.map(cut), [1.0, -1.0, 1.0, 0.0, 0.0]);
        assert_eq!(some.map(cut_up), [1.015625, -1.0, 1.0, 0.015625, 0.0]);
        assert_eq!(some.map(nearest), [1.015625, -1.015625, 1.0, 0.015625, 0.0]);
    }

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
                [(50.0, 5.0), (10.0, -30.0), (75.0, -10.0)]
                    .map(|(percent, px)| Calc { percent, px }),
                (Some(105.0), 0.0, 140.0),
                (None, 0.0, inf),
            ),
            (
                ContentBox,
                [
                    Auto,
                    Calc {
                        percent: 10.0,
                        px: 50.0,
                    },
                    Auto,
                ],
                (None, 70.0, inf),
                (None, 50.0, inf),
            ),
            (
                BorderBox,
                [
                    Auto,
                    Calc {
                        percent: 10.0,
                        px: 50.0,
                    },
                    Auto,
                ],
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
            assert_eq!(
                (gap(len, Some(200.0)), gap(len, None)),
                (known, unknown),
                "{len:?}"
            );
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
        style.margin_bottom = Length::Calc {
            percent: 10.0,
            px: -50.0,
        };
        style.padding_top = Length::Calc {
            percent: 10.0,
            px: -50.0,
        };
        style.padding_left = Length::Calc {
            percent: 10.0,
            px: 1.0,
        };
        let d = edges(&style, 200.0);
        assert_eq!((d.margin.top, d.margin.left), (20.0, 0.0));
        assert_eq!((d.padding.bottom, d.border.right), (10.0, 3.0));
        assert_eq!(
            (d.margin.bottom, d.padding.top, d.padding.left),
            (-30.0, 0.0, 21.0)
        );
        assert_eq!(d.content, crate::Rect::default());
    }
}
