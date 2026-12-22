// Ported from starfish-rs crates/layout/src/flex.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The content of a flex container (CSS Flexbox 1 §9).

use crate::Cx;
use crate::absolute::{move_relative, set_static_position};
use crate::block::{Content, Given, Pass, layout_block};
use crate::boxtree::{BoxId, BoxTree, Level};
use crate::float::FloatContext;
use crate::measure::TextMeasurer;
use crate::sizes::Limits;

/// Lay out the content of the flex container `id`, whose content x, y and width are set. `limits`
/// is its content height: a `size` within its limits if it is known, else `None` with a minimum and
/// a maximum. Its children are `Level::Block` (the items) or `Positioned`. Only `Place` places the
/// items, with `layout_block`, and leaves the static positions and `Memo::static_align`.
// shortcut: the items are a column of full width; the package FLEX sizes and aligns them.
pub(crate) fn layout_flex<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    limits: Limits,
    pass: Pass,
    cx: &Cx<M>,
) -> Content {
    let mut cb = tree.get(id).dimensions;
    let given = Given {
        pass: pass.inside(),
        cb_height: limits.size,
        ..Given::default()
    };
    let mut first = None;
    cb.content.height = 0.0;
    for i in 0..tree.get(id).children.len() {
        let child = tree.get(id).children[i];
        let y = cb.content.height;
        if tree.get(child).level == Level::Positioned {
            if pass == Pass::Place {
                set_static_position(tree, child, cb.content.x, cb.content.y + y);
            }
            continue;
        }
        // An item has a formatting context of its own, so no margins and floats of the others.
        let laid = layout_block(tree, child, cb, given, &mut FloatContext::default(), cx);
        let d = tree.get(child).dimensions;
        first = first.or(laid.first.map(|f| y + d.margin.top + f));
        cb.content.height += d.margin_box().height;
        if pass == Pass::Place {
            move_relative(tree, child, cb.content.width, limits.size, cx.styled);
        }
    }
    let height = limits.size.unwrap_or(limits.clamp(cb.content.height));
    Content {
        height,
        first,
        last: first,
    }
}
