// Ported from starfish-rs crates/layout/src/block.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! `position`: how far a relative box moves, and the boxes that are out of the flow.

use std::collections::BTreeMap;

use starfish_style::{ComputedStyle, Length, Position, StyledTree};

use crate::Cx;
use crate::block::{Given, layout_fitted};
use crate::boxtree::{BoxId, BoxKind, BoxTree, Level, style_of, transform_of, translate};
use crate::dimensions::{Dimensions, Rect};
use crate::measure::TextMeasurer;
use crate::sizes::{cut, height_limits, resolve, resolve_if_known, resolve_or_zero, width_limits};

/// Lay out the `Level::Positioned` boxes, in document order, once the flow is laid out. Until then
/// the `content` of such a box is `(static x, static y, 0, 0)`. One inside another is met here, too.
/// Then `move_transformed`, if there is a `transform`.
pub(crate) fn layout_absolutes<M: TextMeasurer>(tree: &mut BoxTree, cx: &Cx<M>) {
    let viewport = Rect {
        width: cx.viewport.width,
        height: cx.viewport.height,
        ..Rect::default()
    };
    let mut holders = BTreeMap::new();
    find_parts(tree, tree.root(), &mut holders);
    let mut any_transform = false;
    // Each with the padding boxes that an absolute and a fixed box in it go by: of the nearest box around
    // it that is positioned or transformed (CSS 2.1 §10.1), and of the nearest transformed one.
    let mut stack = vec![(tree.root(), viewport, viewport)];
    while let Some((id, around, fixed_around)) = stack.pop() {
        let b = tree.get(id);
        // The style of the other kinds is that of another box.
        let position = match b.kind {
            BoxKind::BlockContainer | BoxKind::InlineBlock | BoxKind::Image => {
                style_of(cx.styled, b.style).position
            }
            _ => Position::Static,
        };
        if b.level == Level::Positioned {
            let holder = tree.holder(b.style.node());
            let cb = match holder.and_then(|n| holders.get(&n.index())) {
                _ if position == Position::Fixed => fixed_around,
                Some(parts) => between(tree, *parts),
                None => around,
            };
            layout_absolute(tree, id, cb, cx);
            find_parts(tree, id, &mut holders);
        }
        let b = tree.get(id);
        let is_transformed = transform_of(b.kind, b.style, cx.styled).is_some();
        any_transform |= is_transformed;
        let own = b.dimensions.padding_box();
        let holds = is_transformed || position != Position::Static;
        let (around, fixed_around) = (if holds { own } else { around }, if is_transformed { own } else { fixed_around });
        stack.extend(b.children.iter().rev().map(|c| (*c, around, fixed_around)));
    }
    if any_transform {
        move_transformed(tree, cx);
    }
}

/// Move each box by its own `transform` and by those around it, when all are in their places. But not an
/// `<svg>` by its own: paint moves its picture, and only that.
fn move_transformed<M: TextMeasurer>(tree: &mut BoxTree, cx: &Cx<M>) {
    let mut stack = vec![(tree.root(), 0.0, 0.0)];
    while let Some((id, mut dx, mut dy)) = stack.pop() {
        let b = tree.get_mut(id);
        if let Some([x, y]) = transform_of(b.kind, b.style, cx.styled)
            && cx.doc.tag_name(b.style.node()) != Some("svg")
        {
            let size = b.dimensions.border_box();
            dx += resolve_or_zero(x, size.width);
            dy += resolve_or_zero(y, size.height);
        }
        b.dimensions.content.x += dx;
        b.dimensions.content.y += dy;
        stack.extend(b.children.iter().map(|c| (*c, dx, dy)));
    }
}

/// Add the first and the last box of each of the `BoxTree::holders` in `id`, by the index of its
/// element. Not those in `Positioned` boxes, which are not laid out yet.
fn find_parts(tree: &BoxTree, id: BoxId, out: &mut BTreeMap<usize, [BoxId; 2]>) {
    if tree.holders.is_empty() {
        return;
    }
    let mut stack = vec![id];
    while let Some(id) = stack.pop() {
        let b = tree.get(id);
        let node = b.style.node().index();
        if b.kind == BoxKind::InlineBox && tree.holders.contains(&node) {
            out.entry(node).or_insert([id; 2])[1] = id;
        }
        let laid = |c: &&BoxId| tree.get(**c).level != Level::Positioned;
        stack.extend(b.children.iter().rev().filter(laid));
    }
}

/// The containing block that an inline element gives: from the top left padding edge of its `first`
/// box to the bottom right one of its `last`. That can be further left, and then it has no width
/// (as in Chrome).
fn between(tree: &BoxTree, [first, last]: [BoxId; 2]) -> Rect {
    let [first, last] = [first, last].map(|id| tree.get(id).dimensions.padding_box());
    Rect {
        width: (last.x + last.width - first.x).max(0.0),
        height: (last.y + last.height - first.y).max(0.0),
        ..first
    }
}

/// Lay out the `Positioned` box `id` in the containing block `cb` (CSS 2.1 §10.3.7, §10.6.4).
fn layout_absolute<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, cb: Rect, cx: &Cx<M>) {
    let b = tree.get(id);
    let style = style_of(cx.styled, b.style);
    let at = b.dimensions.content;
    let [align_x, align_y] = tree.memo[id.index()].static_align;
    let is_auto = |l: Length| l == Length::Auto;
    let across = Axis {
        is_across: true,
        start: resolve(style.left, cb.width),
        end: resolve(style.right, cb.width),
        size: cb.width,
        at: at.x - cb.x,
        align: align_x,
        auto_margins: [style.margin_left, style.margin_right].map(is_auto),
    };
    let down = Axis {
        is_across: false,
        start: resolve(style.top, cb.height),
        end: resolve(style.bottom, cb.height),
        size: cb.height,
        at: at.y - cb.y,
        align: align_y,
        auto_margins: [style.margin_top, style.margin_bottom].map(is_auto),
    };

    // Between two insets, a size of `auto` is what they leave.
    let d = b.edges(&style, cb.width);
    let border = d.border_box();
    let outer = d.margin_box();
    let stretches =
        |axis: Axis, size: Length| b.kind != BoxKind::Image && is_auto(size) && axis.is_between();
    let given = Given {
        width: stretches(across, style.width).then(|| {
            let fill = (across.room() - outer.width).max(0.0);
            width_limits(&style, Some(cb.width), border.width).clamp(fill)
        }),
        height: stretches(down, style.height).then(|| {
            let fill = (down.room() - outer.height).max(0.0);
            height_limits(&style, Some(cb.height), border.height).clamp(fill)
        }),
        cb_height: Some(cb.height),
        ..Given::default()
    };
    let mut containing = Dimensions {
        content: cb,
        ..Dimensions::default()
    };
    containing.content.height = 0.0;
    layout_fitted(tree, id, containing, across.room(), given, cx);
    let outer = tree.get(id).dimensions.margin_box();
    let (x, y) = (across.place(outer.width), down.place(outer.height));
    translate(tree, id, cb.x + x - outer.x, cb.y + y - outer.y);
}

/// What decides where a `Positioned` box is along one axis of its containing block.
#[derive(Clone, Copy)]
struct Axis {
    is_across: bool,
    /// The insets, `None` for `auto`.
    start: Option<f32>,
    end: Option<f32>,
    /// Of the containing block.
    size: f32,
    /// The static position from its start, and which point of the box is there.
    at: f32,
    align: f32,
    auto_margins: [bool; 2],
}

impl Axis {
    fn is_between(self) -> bool {
        self.start.is_some() && self.end.is_some()
    }

    /// How large the margin box can be. Insets that leave less than nothing leave nothing.
    fn room(self) -> f32 {
        if self.start.is_none() && self.end.is_none() {
            // Up to the end that is nearer.
            let (before, after) = (self.at, self.size - self.at);
            let room = if self.align == 0.0 {
                after
            } else if self.align == 1.0 {
                before
            } else {
                before.min(after) * 2.0
            };
            return room.max(0.0);
        }
        (self.size - self.start.unwrap_or(0.0) - self.end.unwrap_or(0.0)).max(0.0)
    }

    /// Where a margin box that is `outer` large starts. Between two insets, `auto` margins share
    /// what it leaves.
    fn place(self, outer: f32) -> f32 {
        match (self.start, self.end) {
            (Some(start), Some(_)) => {
                let spare = self.room() - outer;
                start
                    + match self.auto_margins {
                        // Too wide, it starts at the left edge.
                        [true, true] if self.is_across => cut(spare.max(0.0) / 2.0),
                        [true, true] => cut(spare / 2.0),
                        [true, false] => spare,
                        _ => 0.0,
                    }
            }
            (Some(start), None) => start,
            (None, Some(end)) => self.size - end - outer,
            (None, None) => {
                // As in Chrome, what is left is cut toward zero, also if that is less than nothing.
                let room = self.room();
                cut(self.at - room * self.align + cut((room - outer) * self.align))
            }
        }
    }
}

/// Leave the `Positioned` box `id` at its static position `(x, y)`, for `layout_absolutes`.
pub(crate) fn set_static_position(tree: &mut BoxTree, id: BoxId, x: f32, y: f32) {
    let content = Rect {
        x,
        y,
        width: 0.0,
        height: 0.0,
    };
    tree.get_mut(id).dimensions = Dimensions {
        content,
        ..Dimensions::default()
    };
}

/// How far `position: relative` moves a box, and `(0, 0)` for any other. `left` wins over `right`,
/// and `top` over `bottom` (CSS 2.1 §9.4.3).
pub(crate) fn relative_offset(
    style: &ComputedStyle,
    cb_width: f32,
    cb_height: Option<f32>,
) -> (f32, f32) {
    if style.position != Position::Relative {
        return (0.0, 0.0);
    }
    let along = |start: Length, end: Length, basis: Option<f32>| {
        let end = || resolve_if_known(end, basis).map(|v| -v);
        resolve_if_known(start, basis).or_else(end).unwrap_or(0.0)
    };
    (
        along(style.left, style.right, Some(cb_width)),
        along(style.top, style.bottom, cb_height),
    )
}

/// Move the box `id` by its `relative_offset`. The last thing to do with a box that is in its place
/// (`Pass::Place` only): floats and the next box go by where it was.
pub(crate) fn move_relative(
    tree: &mut BoxTree,
    id: BoxId,
    cb_width: f32,
    cb_height: Option<f32>,
    styled: &StyledTree,
) {
    let (dx, dy) = relative_offset(&style_of(styled, tree.get(id).style), cb_width, cb_height);
    translate(tree, id, dx, dy);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boxtree::{BoxStyleRef, LayoutBox};

    #[test]
    fn room_and_place_along_an_axis() {
        let of = |start: Option<f32>, end: Option<f32>, at: f32, align: f32| Axis {
            is_across: true,
            start,
            end,
            size: 100.0,
            at,
            align,
            auto_margins: [false; 2],
        };
        // With the place of a box that is 20 px long.
        for (axis, room, place) in [
            (of(Some(10.0), Some(5.0), 30.0, 0.0), 85.0, 10.0),
            (of(Some(10.0), None, 30.0, 0.0), 90.0, 10.0),
            (of(None, Some(5.0), 30.0, 0.0), 95.0, 75.0),
            (of(Some(70.0), Some(50.0), 30.0, 0.0), 0.0, 70.0),
            // From the static position to the nearer end, on both sides of it for the middle of the
            // box (as Chrome has it for the children of flex containers).
            (of(None, None, 30.0, 0.0), 70.0, 30.0),
            (of(None, None, 30.0, 0.5), 60.0, 20.0),
            (of(None, None, 90.0, 0.5), 20.0, 80.0),
            (of(None, None, 30.0, 1.0), 30.0, 10.0),
            (of(None, None, 130.0, 0.0), 0.0, 130.0),
        ] {
            assert_eq!((axis.room(), axis.place(20.0)), (room, place));
        }
    }

    #[test]
    fn a_transform_in_each_of_many_nested_boxes() {
        let doc = starfish_html::parse("<b>x</b>");
        let css = starfish_css::parse_stylesheet("b{transform:translate(1px,-1px)}");
        let styled = starfish_style::style_tree(&doc, &[css]);
        let is_b = |n: &crate::NodeId| doc.tag_name(*n) == Some("b");
        let node = (0..doc.len()).map(crate::NodeId::from_index).find(is_b).unwrap();
        let new = || LayoutBox::new(BoxKind::BlockContainer, BoxStyleRef::Node(node));
        let mut tree = BoxTree::with_root(new());
        let mut last = tree.root();
        for _ in 1..100_000 {
            let id = tree.push(new());
            tree.get_mut(last).children.push(id);
            last = id;
        }
        let (viewport, images) = (crate::Viewport::from_width(9.0), crate::ImageSizes::new());
        let holders = Default::default();
        let m = &crate::DefaultMeasurer;
        let start = std::time::Instant::now();
        layout_absolutes(&mut tree, &Cx { doc: &doc, styled: &styled, images: &images, viewport, m, holders: &holders });
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
        let at = |id: BoxId| (tree.get(id).dimensions.content.x, tree.get(id).dimensions.content.y);
        assert_eq!((at(tree.root()), at(last)), ((1.0, -1.0), (100_000.0, -100_000.0)));
    }

    #[test]
    fn relative_offsets() {
        use Length::{Auto, Percent, Px};
        // `top right bottom left` in a containing block 200 px wide and 50 px high.
        for (inset, known, unknown) in [
            ([Auto; 4], (0.0, 0.0), (0.0, 0.0)),
            ([Px(1.0), Px(2.0), Px(3.0), Px(4.0)], (4.0, 1.0), (4.0, 1.0)),
            ([Auto, Px(2.0), Px(3.0), Auto], (-2.0, -3.0), (-2.0, -3.0)),
            (
                [Percent(10.0), Auto, Px(3.0), Percent(10.0)],
                (20.0, 5.0),
                (20.0, -3.0),
            ),
        ] {
            let mut style = ComputedStyle::initial();
            [style.top, style.right, style.bottom, style.left] = inset;
            assert_eq!(
                relative_offset(&style, 200.0, Some(50.0)),
                (0.0, 0.0),
                "static"
            );
            style.position = Position::Relative;
            assert_eq!(
                relative_offset(&style, 200.0, Some(50.0)),
                known,
                "{inset:?}"
            );
            assert_eq!(relative_offset(&style, 200.0, None), unknown, "{inset:?}");
        }
    }
}
