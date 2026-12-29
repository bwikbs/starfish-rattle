// Ported from starfish-rs crates/layout/src/margins.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! Collapsing vertical margins (CSS 2.1 §8.3.1). A block's top edge can only be
//! placed knowing the margins inside it that meet it, so those are read from
//! the box tree before it is laid out ([`leading`]); what is left open below it
//! comes out of its layout.

use starfish_style::{Clear, Float};

use crate::Cx;
use crate::block::{Given, box_size, share_margins};
use crate::boxtree::{
    BoxId, BoxKind, BoxTree, Level, inline_edges, is_quirky_container, own_context, style_of,
};
use crate::dimensions::{Dimensions, Rect};
use crate::float::Adjoining;
use crate::measure::TextMeasurer;
use crate::text::makes_a_line;

/// Margins that meet: they count as the largest one plus the most negative.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Strut {
    positive: f32,
    negative: f32,
    /// The largest one of `ComputedStyle::quirky_margins`, `DROPPED` at the edge of an
    /// `is_quirky_container`.
    // Not with a flag, as many of these are on the stack where boxes nest.
    quirky: f32,
}

const DROPPED: f32 = -1.0;

impl Strut {
    pub(crate) fn of(margin: f32, is_quirky: bool) -> Strut {
        let [positive, quirky] = match is_quirky {
            true => [0.0, margin],
            false => [margin, 0.0],
        };
        Strut {
            positive: positive.max(0.0),
            negative: margin.min(0.0),
            quirky: quirky.max(0.0),
        }
    }

    /// Have quirky margins in it, and those that join it, not count.
    pub(crate) fn drop_quirky(&mut self) {
        self.quirky = DROPPED;
    }

    pub(crate) fn join(self, o: Strut) -> Strut {
        Strut {
            positive: self.positive.max(o.positive),
            negative: self.negative.min(o.negative),
            quirky: match self.quirky == DROPPED || o.quirky == DROPPED {
                true => DROPPED,
                false => self.quirky.max(o.quirky),
            },
        }
    }

    pub(crate) fn sum(self) -> f32 {
        self.positive.max(self.quirky) + self.negative
    }
}

/// The margins that meet at the top edge of a block.
pub(crate) struct Leading {
    /// The block's own top margin and `clear`.
    pub(crate) margin_top: f32,
    pub(crate) clear: Clear,
    pub(crate) top: Strut,
    /// For an empty block its bottom margin too, else `top`.
    pub(crate) all: Strut,
    /// Nothing separates the block's top and bottom margins.
    pub(crate) through: bool,
    /// The floats up to here that go along with the top edge.
    floated: Adjoining,
}

/// The margins of the block `id` and what is in it that meet at its top edge, in the containing
/// block `cb`, of which its place across the page and its width count. `cleared` says whether a box
/// with this `clear` would go below a float outside of `id` if its top border edge were below these
/// margins of `id`. `floated`: the floats above `id` that these margins move.
pub(crate) fn leading<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    cb: Rect,
    given: Given,
    cx: &Cx<M>,
    floated: Adjoining,
    cleared: &impl Fn(Clear, Strut) -> bool,
) -> Leading {
    leading_at(
        tree,
        id,
        (cb, given),
        cx,
        cleared,
        (Strut::default(), floated),
        0,
    )
}

/// `leading` of a box `depth` boxes in, where the margins `above` meet its own.
// shortcut: margins collapse through at most 64 boxes, which bounds both the
// stack and the work per box; walk them in a loop if a page needs more.
fn leading_at<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    cb: (Rect, Given),
    cx: &Cx<M>,
    cleared: &impl Fn(Clear, Strut) -> bool,
    (above, floated): (Strut, Adjoining),
    depth: u32,
) -> Leading {
    let size = box_size(tree, id, cb.0.width, cb.1, cx);
    let mut d = size.d;
    let mut top = Strut::of(d.margin.top, size.quirky_margins[0]);
    if is_quirky_container(tree, id, cx.doc) {
        top.drop_quirky();
    }
    let mut lead = Leading {
        margin_top: d.margin.top,
        clear: size.clear,
        top,
        all: top,
        through: false,
        floated,
    };
    // `!= 0.0`, as in `layout_blocks`: style lets negative edges in.
    if depth >= 64
        || own_context(tree, id, cx.styled)
        || d.border.top != 0.0
        || d.padding.top != 0.0
    {
        return lead;
    }
    if !size.fills {
        share_margins(&mut d, size.auto_margins, cb.0.width, cb.1.shift);
    }
    d.content.x = cb.0.x + d.margin.left + d.border.left + d.padding.left;
    let inside = Given::in_block(tree, id, size.height_inside, cx.styled);
    let inner = (d.content, inside);
    let (left, right) = (d.content.x, d.content.x + d.content.width);
    let hangs_marker = tree.memo[id.index()].hangs_marker;
    for i in usize::from(hangs_marker)..tree.get(id).children.len() {
        let c = tree.get(id).children[i];
        match tree.get(c).level {
            Level::Inline if takes_a_line(tree, c, inner.0.width, cx) => return lead,
            Level::Inline | Level::Positioned => continue,
            Level::Float => {
                let (float, d) = least_size(tree, c, inner, cx);
                let width = d.margin_box().width;
                lead.floated
                    .add_beside(float != Float::Right, left, right, width);
                continue;
            }
            Level::Block => {}
        }
        let above = above.join(lead.top);
        let inside = leading_at(
            tree,
            c,
            inner,
            cx,
            cleared,
            (above, lead.floated),
            depth + 1,
        );
        // Clearance parts the margins (CSS 2.1 §8.3.1).
        if lead.floated.named(inside.clear) || cleared(inside.clear, above.join(inside.top)) {
            return lead;
        }
        // A box that does not fit beside a float goes below it, which parts them, too (as in
        // Chrome).
        // shortcut: only widths that do not depend on content count, and not the heights of the
        // floats.
        if own_context(tree, c, cx.styled) {
            let d = least_size(tree, c, inner, cx).1;
            let (margins, width) = ([d.margin.left, d.margin.right], d.border_box().width);
            if width > 0.0 && !lead.floated.has_room(left, right, margins, width) {
                return lead;
            }
        }
        lead.top = lead.top.join(inside.all);
        lead.all = lead.top;
        lead.floated = inside.floated;
        if !inside.through {
            return lead;
        }
    }
    let height = size.heights.clamp(d.content.height);
    if height == 0.0 && d.border.bottom == 0.0 && d.padding.bottom == 0.0 && !hangs_marker {
        // As in Chrome, the bottom margin of an empty box is quirky if the top one is.
        let bottom = Strut::of(d.margin.bottom, size.quirky_margins != [false; 2]);
        lead.all = lead.top.join(bottom);
        lead.through = true;
    }
    lead
}

/// The `float` of a box, and its size, with the least width that its content can give it.
// Apart from `leading_at`, which nests.
fn least_size<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    cb: (Rect, Given),
    cx: &Cx<M>,
) -> (Float, Dimensions) {
    let size = box_size(tree, id, cb.0.width, cb.1, cx);
    let mut d = size.d;
    d.content.width = size.least_width();
    (size.float, d)
}

/// Whether the inline-level box `id` makes a line box: `inline::layout_inline`
/// finds a word, an atomic box, a marker or a `<br>` in it, or an inline box that takes room (as in
/// Chrome). `width` is that of the containing block.
fn takes_a_line<M: TextMeasurer>(tree: &BoxTree, id: BoxId, width: f32, cx: &Cx<M>) -> bool {
    let b = tree.get(id);
    match b.kind {
        BoxKind::TextRun => {
            let text = b.text.as_deref().unwrap_or_default();
            makes_a_line(text, style_of(cx.styled, b.style).white_space)
        }
        BoxKind::InlineBox => {
            let mut children = b.children.iter();
            cx.doc.tag_name(b.style.node()) == Some("br")
                || inline_edges(cx.styled, b, width) != [0.0; 2]
                || children
                    .any(|c| tree.get(*c).is_inline_level() && takes_a_line(tree, *c, width, cx))
        }
        BoxKind::InlineBlock | BoxKind::Image | BoxKind::Marker => true,
        _ => false,
    }
}
