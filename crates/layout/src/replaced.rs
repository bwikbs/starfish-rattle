// Ported from starfish-rs crates/layout/src/inline.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The size of an image.

use starfish_style::ComputedStyle;

use crate::sizes::{cut, edges, height_limits, width_limits};

/// The other side of an image one side of which is `v` long, and `from` by nature.
pub(crate) fn other_side(v: f32, from: f32, to: f32) -> f32 {
    cut(v * to / from)
}

/// The content size of an `<img>` (CSS 2.1 §10.3.2, §10.4, §10.6.2). Limits keep the ratio, if it
/// has one. A broken image has no `natural` size: no ratio, 0 × 0. Without a `cb_width` its
/// content width is being measured.
pub(crate) fn replaced_size(
    style: &ComputedStyle,
    natural: Option<(f32, f32)>,
    cb_width: Option<f32>,
    cb_height: Option<f32>,
) -> (f32, f32) {
    let d = edges(style, cb_width.unwrap_or(0.0));
    let pb_h = d.padding.left + d.padding.right + d.border.left + d.border.right;
    let pb_v = d.padding.top + d.padding.bottom + d.border.top + d.border.bottom;
    let widths = width_limits(style, cb_width, pb_h);
    let heights = height_limits(style, cb_height, pb_v);
    let (natural_w, natural_h) = natural.unwrap_or((0.0, 0.0));
    let has_ratio = natural_w > 0.0 && natural_h > 0.0;
    // The other side for this height, and for this width.
    let across = |h: f32| other_side(h, natural_h, natural_w);
    let down = |w: f32| other_side(w, natural_w, natural_h);

    let width = widths.size.map(|w| widths.clamp(w));
    let height = heights.size.map(|h| heights.clamp(h));
    match (width, height, has_ratio) {
        (Some(w), Some(h), _) => (w, h),
        (Some(w), None, true) => (w, heights.clamp(down(w))),
        (None, Some(h), true) => (widths.clamp(across(h)), h),
        (None, None, true) => {
            // Both limits at the ratio, as far as they allow.
            let most = natural_w.min(widths.max).min(across(heights.max));
            let w = most.max(widths.min).max(across(heights.min));
            (widths.clamp(w), heights.clamp(down(w)))
        }
        (_, _, false) => (
            width.unwrap_or(widths.clamp(natural_w)),
            height.unwrap_or(heights.clamp(natural_h)),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use starfish_style::{BoxSizing, Length};

    const AUTO: Length = Length::Auto;

    fn px(v: f32) -> Length {
        Length::Px(v)
    }

    fn pc(v: f32) -> Length {
        Length::Percent(v)
    }

    /// The size of a 40 x 20 image with `[size, min, max]` of each axis, in 200 x 100.
    fn sized(w: [Length; 3], h: [Length; 3], cb_height: Option<f32>) -> (f32, f32) {
        replaced_size(&style(w, h), Some((40.0, 20.0)), Some(200.0), cb_height)
    }

    fn style(w: [Length; 3], h: [Length; 3]) -> ComputedStyle {
        let mut s = ComputedStyle::initial();
        [s.width, s.min_width, s.max_width] = w;
        [s.height, s.min_height, s.max_height] = h;
        s
    }

    #[test]
    fn the_other_side_is_cut() {
        // In 1/64 px, as measured in Chrome.
        for (side, from, to, want) in [
            (6074.0, 42.0, 19.0, 2747.0),
            (4280.0, 56.0, 32.0, 2445.0),
            (1920.0, 3.0, 7.0, 4480.0),
        ] {
            assert_eq!(other_side(side / 64.0, from, to), want / 64.0);
        }
    }

    #[test]
    fn a_side_that_is_not_given_keeps_the_ratio() {
        let a = [AUTO; 3];
        for (w, h, want) in [
            (a, a, (40.0, 20.0)),
            ([px(80.0), AUTO, AUTO], a, (80.0, 40.0)),
            (a, [px(10.0), AUTO, AUTO], (20.0, 10.0)),
            ([px(7.0), AUTO, AUTO], [px(9.0), AUTO, AUTO], (7.0, 9.0)),
            ([pc(50.0), AUTO, AUTO], a, (100.0, 50.0)),
            (a, [pc(50.0), AUTO, AUTO], (100.0, 50.0)),
            // The limits count before the ratio, and those of the other side after it.
            ([px(80.0), AUTO, px(60.0)], a, (60.0, 30.0)),
            ([px(80.0), AUTO, AUTO], [AUTO, AUTO, px(10.0)], (80.0, 10.0)),
            ([AUTO, px(70.0), AUTO], [px(10.0), AUTO, AUTO], (70.0, 10.0)),
        ] {
            assert_eq!(sized(w, h, Some(100.0)), want, "{w:?} {h:?}");
        }
        // A percentage of a height that is not known is `auto`.
        assert_eq!(sized(a, [pc(50.0), pc(90.0), pc(1.0)], None), (40.0, 20.0));
    }

    /// The table of CSS 2.1 §10.4.
    #[test]
    fn limits_of_both_sides() {
        for (min_w, max_w, min_h, max_h, want) in [
            (0.0, 20.0, 0.0, 99.0, (20.0, 10.0)),
            (60.0, 99.0, 0.0, 99.0, (60.0, 30.0)),
            (0.0, 99.0, 0.0, 5.0, (10.0, 5.0)),
            (0.0, 99.0, 30.0, 99.0, (60.0, 30.0)),
            (0.0, 20.0, 0.0, 15.0, (20.0, 10.0)),
            (0.0, 30.0, 0.0, 5.0, (10.0, 5.0)),
            (60.0, 99.0, 40.0, 99.0, (80.0, 40.0)),
            (90.0, 99.0, 25.0, 99.0, (90.0, 45.0)),
            (60.0, 99.0, 0.0, 5.0, (60.0, 5.0)),
            (0.0, 20.0, 30.0, 99.0, (20.0, 30.0)),
        ] {
            let got = sized(
                [AUTO, px(min_w), px(max_w)],
                [AUTO, px(min_h), px(max_h)],
                None,
            );
            assert_eq!(got, want, "{min_w} {max_w} {min_h} {max_h}");
        }
    }

    #[test]
    fn a_broken_image_has_no_ratio() {
        let a = [AUTO; 3];
        let size = |s: &ComputedStyle| replaced_size(s, None, Some(200.0), None);
        assert_eq!(size(&style(a, a)), (0.0, 0.0));
        assert_eq!(size(&style([px(30.0), AUTO, AUTO], a)), (30.0, 0.0));
        assert_eq!(size(&style(a, [px(30.0), AUTO, AUTO])), (0.0, 30.0));
        assert_eq!(size(&style([AUTO, px(5.0), AUTO], a)), (5.0, 0.0));
    }

    #[test]
    fn box_sizing_and_measuring() {
        let a = [AUTO; 3];
        let mut s = style([pc(50.0), AUTO, pc(10.0)], a);
        // While the content is measured there is no width to take a part of.
        assert_eq!(
            replaced_size(&s, Some((40.0, 20.0)), None, None),
            (40.0, 20.0)
        );
        s = style([px(80.0), AUTO, AUTO], a);
        s.box_sizing = BoxSizing::BorderBox;
        (s.padding_left, s.padding_top) = (px(10.0), px(3.0));
        s.border_right_width = 10.0;
        // The ratio is that of the content.
        assert_eq!(
            replaced_size(&s, Some((40.0, 20.0)), Some(200.0), None),
            (60.0, 30.0)
        );
    }
}
