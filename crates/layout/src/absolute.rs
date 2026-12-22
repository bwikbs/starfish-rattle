// Ported from starfish-rs crates/layout/src/block.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! `position`: how far a relative box moves, and the boxes that are out of the flow.

use starfish_style::{ComputedStyle, Length, Position, StyledTree};

use crate::Cx;
use crate::block::{Given, layout_fitted};
use crate::boxtree::{BoxId, BoxTree, Level, style_of, translate};
use crate::dimensions::{Dimensions, Rect};
use crate::measure::TextMeasurer;
use crate::sizes::resolve_if_known;

/// Lay out the `Level::Positioned` boxes, in document order, once the flow is laid out. Until then
/// the `content` of such a box is `(static x, static y, 0, 0)`. One inside another is met here, too.
// shortcut: each stays at its static position, in a containing block as wide as the viewport; the
// package FIT finds the real one and reads the insets.
pub(crate) fn layout_absolutes<M: TextMeasurer>(tree: &mut BoxTree, cx: &Cx<M>) {
    let mut stack = vec![tree.root()];
    while let Some(id) = stack.pop() {
        if tree.get(id).level == Level::Positioned {
            let mut cb = Dimensions {
                content: tree.get(id).dimensions.content,
                ..Default::default()
            };
            cb.content.width = cx.viewport.width;
            let given = Given {
                cb_height: Some(cx.viewport.height),
                ..Given::default()
            };
            layout_fitted(tree, id, cb, cb.content.width, given, cx);
            let margin_box = tree.get(id).dimensions.margin_box();
            let [x, y] = tree.memo[id.index()].static_align;
            translate(tree, id, -margin_box.width * x, -margin_box.height * y);
        }
        stack.extend(tree.get(id).children.iter().rev().copied());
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
