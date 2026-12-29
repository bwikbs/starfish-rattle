// Ported from starfish-rs crates/layout/src/inline.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The size of an image, an `<svg>`, and of the room for embedded content.

use starfish_dom::{Document, NodeId, NodeKind};
use starfish_style::{ComputedStyle, Length, Overflow, integer, svg_length};

use crate::boxtree::{BoxId, BoxKind, BoxTree};
use crate::measure::TextMeasurer;
use crate::sizes::{Limits, cut, edges, height_limits, width_limits};
use crate::{Cx, root_element};

/// Whether the element shows something else than boxes of its children. An `<object>` does if it has no
/// fallback content: nothing is loaded, so else that shows.
// shortcut: Chrome gives no room to one without fallback whose `type` is that of a page or an image
// and that does not load; do so when pages need it.
pub(crate) fn is_replaced(doc: &Document, id: NodeId) -> bool {
    match doc.tag_name(id) {
        Some("img" | "iframe" | "video" | "canvas" | "embed" | "audio" | "svg") => true,
        Some("object") => {
            let mut child = doc.first_child(id);
            while let Some(c) = child {
                let is_fallback = match doc.kind(c) {
                    NodeKind::Text(t) => !t.chars().all(|c| c.is_ascii_whitespace()),
                    _ => doc.tag_name(c) != Some("param"),
                };
                if is_fallback {
                    return false;
                }
                child = doc.next_sibling(c);
            }
            true
        }
        _ => false,
    }
}

/// Whether `overflow` cuts the replaced box `id`, which then has no automatic minimum as a flex item. That
/// of what holds a page of its own is for this page (as in Chrome).
pub(crate) fn cuts_picture(
    tree: &BoxTree,
    id: BoxId,
    style: &ComputedStyle,
    doc: &Document,
) -> bool {
    let b = tree.get(id);
    let holds_page = || {
        matches!(
            doc.tag_name(b.style.node()),
            Some("iframe" | "embed" | "object")
        )
    };
    b.kind == BoxKind::Image && style.overflow != Overflow::Visible && !holds_page()
}

/// What an element that `is_replaced` has without its style.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Natural {
    pub size: (f32, f32),
    /// A width and a height, both more than 0, that the ratio of the two is of.
    pub ratio: Option<(f32, f32)>,
    /// There is a ratio and no size: it is as wide as there is room, which `filled` tells.
    pub fills: bool,
}

impl Natural {
    /// The ratio is that of the size.
    pub(crate) fn of(size: (f32, f32)) -> Natural {
        let ratio = Some(size).filter(|(w, h)| *w > 0.0 && *h > 0.0);
        Natural {
            size,
            ratio,
            fills: false,
        }
    }

    /// If it `fills`, with this room for its content.
    pub(crate) fn filled(mut self, room: f32) -> Natural {
        if self.fills {
            self.size.0 = room;
        }
        self
    }

    /// If it `fills`, the limits of its content width. Its height and the limits of that count, too, by the
    /// ratio. With a size of its own both limits are that.
    pub(crate) fn fill_limits(
        self,
        style: &ComputedStyle,
        cb_width: f32,
        cb_height: Option<f32>,
    ) -> Option<Limits> {
        let width = |room| replaced_size(style, self.filled(room), Some(cb_width), cb_height).0;
        self.fills.then(|| Limits {
            size: None,
            min: width(0.0),
            max: width(f32::INFINITY),
        })
    }
}

/// The numbers of a `viewBox`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// A valid `viewBox`. One of its sides can be 0: then nothing is drawn, and there is no ratio.
pub fn view_box(value: &str) -> Option<ViewBox> {
    let is_space = |c: char| c.is_ascii_whitespace();
    let mut rest = value.trim_matches(is_space);
    let mut numbers = [0.0f32; 4];
    for (i, number) in numbers.iter_mut().enumerate() {
        if i > 0 {
            rest = rest.trim_start_matches(is_space);
            rest = rest.strip_prefix(',').unwrap_or(rest);
            rest = rest.trim_start_matches(is_space);
        }
        let (first, after) = rest.split_at(number_len(rest));
        *number = first.parse().ok().filter(|n: &f32| n.is_finite())?;
        rest = after;
    }
    let [x, y, width, height] = numbers;
    (rest.is_empty() && width >= 0.0 && height >= 0.0).then_some(ViewBox {
        x,
        y,
        width,
        height,
    })
}

/// How many bytes of a number `s` starts with. Unlike in CSS and in `f32::from_str`, no point ends it (SVG 1.1 §4.2).
fn number_len(s: &str) -> usize {
    let b = s.as_bytes();
    let sign = |i: usize| i + usize::from(matches!(b.get(i), Some(b'+' | b'-')));
    let digits = |i: usize| i + b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    let mut len = digits(sign(0));
    if b.get(len) == Some(&b'.') && digits(len + 1) > len + 1 {
        len = digits(len + 1);
    }
    if matches!(b.get(len), Some(b'e' | b'E')) {
        // Without digits it is no number, as it should be.
        len = digits(sign(len + 1));
    }
    len
}

/// A ratio that a page gives. As in Chrome, there is none of two very small numbers, or one that is 0 as an `f32`.
fn ratio_of(width: f32, height: f32) -> Option<(f32, f32)> {
    let (least, larger) = (width.min(height), width.max(height));
    if larger < 1e-6 || least / larger < f32::MIN_POSITIVE {
        return None;
    }
    if least >= 1e-9 && larger <= 1e9 {
        return Some((width, height));
    }
    // Else a length times one of them can be infinite.
    Some(((width / larger).max(1e-9), (height / larger).max(1e-9)))
}

/// A broken image has nothing, and the style gives an `<audio>` all it has.
pub(crate) fn natural<M: TextMeasurer>(node: NodeId, cx: &Cx<M>) -> Natural {
    let number = |name: &str| {
        let value = cx.doc.get_attribute(node, name)?;
        i32::try_from(integer(value)?).ok().map(|n| n as f32)
    };
    let default = (300.0, 150.0);
    match cx.doc.tag_name(node) {
        Some("canvas") => Natural::of((
            number("width").unwrap_or(default.0),
            number("height").unwrap_or(default.1),
        )),
        // shortcut: with both attributes and `auto` for both sizes Chrome has it as wide as its
        // container; do so when pages need it.
        Some("video") => {
            let px = |name: &str| {
                let percent = cx.doc.get_attribute(node, name)?.contains('%');
                number(name).filter(|_| !percent)
            };
            let ratio = Natural::of(px("width").zip(px("height")).unwrap_or_default()).ratio;
            Natural {
                ratio,
                ..Natural::of(default)
            }
        }
        Some("iframe" | "embed" | "object") => Natural {
            ratio: None,
            ..Natural::of(default)
        },
        Some("svg") => {
            let font_size = |n: NodeId| cx.styled.get(n).map_or(0.0, |s| s.font_size);
            let rem = root_element(cx.doc).map_or(0.0, font_size);
            let viewport = (cx.viewport.width, cx.viewport.height);
            let px = |name: &str| {
                let value = cx.doc.get_attribute(node, name)?;
                svg_length(value, font_size(node), rem, viewport)
            };
            let (width, height) = (px("width"), px("height"));
            let view_box = || view_box(cx.doc.get_attribute(node, "viewbox")?);
            let ratio = width
                .zip(height)
                .and_then(|(w, h)| ratio_of(w, h))
                .or_else(|| view_box().and_then(|v| ratio_of(v.width, v.height)));
            let (w, h) = match (width, height, ratio) {
                (None, Some(h), Some((w, of))) => (other_side(h, of, w), h),
                _ => (width.unwrap_or(default.0), height.unwrap_or(default.1)),
            };
            Natural {
                size: (cut(w), cut(h)),
                ratio,
                fills: width.or(height).is_none() && ratio.is_some(),
            }
        }
        _ => Natural::of(cx.images.get(node).unwrap_or_default()),
    }
}

/// Has `min-height` and `max-height` not count if they are percentages.
pub(crate) fn drop_percent_limits(style: &mut ComputedStyle) {
    for limit in [&mut style.min_height, &mut style.max_height] {
        if limit.has_percent() {
            *limit = Length::Auto;
        }
    }
}

/// The other side of an image one side of which is `v` long, and `from` by nature.
pub(crate) fn other_side(v: f32, from: f32, to: f32) -> f32 {
    cut(v * to / from)
}

/// The content size of a box that `is_replaced` (CSS 2.1 §10.3.2, §10.4, §10.6.2). Limits keep the
/// ratio, if it has one. Without a `cb_width` its content width is being measured.
pub(crate) fn replaced_size(
    style: &ComputedStyle,
    natural: Natural,
    cb_width: Option<f32>,
    cb_height: Option<f32>,
) -> (f32, f32) {
    let d = edges(style, cb_width.unwrap_or(0.0));
    let pb_h = d.padding.left + d.padding.right + d.border.left + d.border.right;
    let pb_v = d.padding.top + d.padding.bottom + d.border.top + d.border.bottom;
    let widths = width_limits(style, cb_width, pb_h);
    let heights = height_limits(style, cb_height, pb_v);
    let (natural_w, natural_h) = natural.size;
    let has_ratio = natural.ratio.is_some();
    let (ratio_w, ratio_h) = natural.ratio.unwrap_or((1.0, 1.0));
    // The other side for this height, and for this width.
    let across = |h: f32| other_side(h, ratio_h, ratio_w);
    let down = |w: f32| other_side(w, ratio_w, ratio_h);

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
    use starfish_style::BoxSizing;

    const AUTO: Length = Length::Auto;
    const PICTURE: Natural = Natural {
        size: (40.0, 20.0),
        ratio: Some((40.0, 20.0)),
        fills: false,
    };

    fn px(v: f32) -> Length {
        Length::Px(v)
    }

    fn pc(v: f32) -> Length {
        Length::Percent(v)
    }

    /// The size of a 40 x 20 image with `[size, min, max]` of each axis, in 200 x 100.
    fn sized(w: [Length; 3], h: [Length; 3], cb_height: Option<f32>) -> (f32, f32) {
        replaced_size(&style(w, h), PICTURE, Some(200.0), cb_height)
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
    fn a_view_box_is_four_numbers() {
        // What Chrome takes is what gives a ratio there, but for the sides that are 0.
        for (value, want) in [
            ("1 2 3 4", [1.0, 2.0, 3.0, 4.0]),
            (" 1,2 , 3\n4\t", [1.0, 2.0, 3.0, 4.0]),
            ("0-5 40 20", [0.0, -5.0, 40.0, 20.0]),
            ("-1.5.5 +40 .4e2", [-1.5, 0.5, 40.0, 40.0]),
            ("0 0 1E+2 2e-1", [0.0, 0.0, 100.0, 0.2]),
            ("0 0 0 9", [0.0, 0.0, 0.0, 9.0]),
        ] {
            let [x, y, width, height] = want;
            let want = ViewBox {
                x,
                y,
                width,
                height,
            };
            assert_eq!(view_box(value), Some(want), "{value}");
        }
        for value in [
            "",
            " ",
            "none",
            "0 0 40",
            "0 0 40 20 5",
            "0 0 40 20,",
            ",0 0 40 20",
            "0,,0 40 20",
            "0 0 40 20px",
            "0 0 40 20;",
            "0 0 40. 20",
            "0 0 40e 20",
            "0 0 40e+ 20",
            "0 0 -1 10",
            "0 0 1 -1",
            "0 0 1e40 1",
            "1e40 0 1 1",
            "0 0 inf 1",
            "0 0 nan 1",
            "0 0 0x9 1",
            "0 0 + 1",
            "0 0 4\u{e9} 1",
            "0 0 40\u{a0}20",
        ] {
            assert_eq!(view_box(value), None, "{value}");
        }
    }

    #[test]
    fn a_ratio_stays_finite() {
        for (w, h, want) in [
            (40.0, 20.0, Some((40.0, 20.0))),
            (4e37, 2e37, Some((1.0, 0.5))),
            (1e-30, 1e30, None),
            (1e-7, 3e38, None),
            (1.0, 1e30, Some((1e-9, 1.0))),
            (f32::MAX, f32::MAX, Some((1.0, 1.0))),
            (2e-7, 4e-7, None),
            (0.0, 0.0, None),
            (0.0, 9.0, None),
        ] {
            assert_eq!(ratio_of(w, h), want, "{w} {h}");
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
        let size = |s: &ComputedStyle| replaced_size(s, Natural::default(), Some(200.0), None);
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
        assert_eq!(replaced_size(&s, PICTURE, None, None), (40.0, 20.0));
        s = style([px(80.0), AUTO, AUTO], a);
        s.box_sizing = BoxSizing::BorderBox;
        (s.padding_left, s.padding_top) = (px(10.0), px(3.0));
        s.border_right_width = 10.0;
        // The ratio is that of the content.
        assert_eq!(replaced_size(&s, PICTURE, Some(200.0), None), (60.0, 30.0));
    }
}
