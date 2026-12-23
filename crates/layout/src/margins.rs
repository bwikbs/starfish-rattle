// Ported from starfish-rs crates/layout/src/margins.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! Collapsing vertical margins (CSS 2.1 §8.3.1). A block's top edge can only be
//! placed knowing the margins inside it that meet it, so those are read from
//! the box tree before it is laid out ([`leading`]); what is left open below it
//! comes out of its layout.

use starfish_style::{Clear, Float};

use crate::Cx;
use crate::block::{Given, box_size};
use crate::boxtree::{BoxId, BoxKind, BoxTree, Level, own_context};
use crate::dimensions::Dimensions;
use crate::float::{Adjoining, FITS};
use crate::measure::TextMeasurer;

/// Margins that meet: they count as the largest one plus the most negative.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Strut {
    positive: f32,
    negative: f32,
}

impl Strut {
    pub(crate) fn of(margin: f32) -> Strut {
        Strut {
            positive: margin.max(0.0),
            negative: margin.min(0.0),
        }
    }

    pub(crate) fn join(self, o: Strut) -> Strut {
        Strut {
            positive: self.positive.max(o.positive),
            negative: self.negative.min(o.negative),
        }
    }

    pub(crate) fn sum(self) -> f32 {
        self.positive + self.negative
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

/// The margins of the block `id` and what is in it that meet at its top edge, in a containing block
/// of the given size. `cleared` says whether a box with this `clear` would go below a float outside
/// of `id` if its top border edge were below these margins of `id`. `floated`: the floats above `id`
/// that these margins move.
pub(crate) fn leading<M: TextMeasurer>(
    tree: &BoxTree,
    id: BoxId,
    cb_width: f32,
    cb_height: Option<f32>,
    cx: &Cx<M>,
    floated: Adjoining,
    cleared: &impl Fn(Clear, Strut) -> bool,
) -> Leading {
    leading_at(
        tree,
        id,
        (cb_width, cb_height),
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
    tree: &BoxTree,
    id: BoxId,
    cb: (f32, Option<f32>),
    cx: &Cx<M>,
    cleared: &impl Fn(Clear, Strut) -> bool,
    (above, floated): (Strut, Adjoining),
    depth: u32,
) -> Leading {
    let given = Given {
        cb_height: cb.1,
        ..Given::default()
    };
    let size = box_size(tree, id, cb.0, given, cx);
    let d = size.d;
    let top = Strut::of(d.margin.top);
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
    let inner = (d.content.width, size.heights.size);
    if inner.0 < cb.0 {
        // They may not be beside what is in here.
        lead.floated.width = 0.0;
    }
    for c in &tree.get(id).children {
        match tree.get(*c).level {
            Level::Inline if takes_a_line(tree, *c, cx) => return lead,
            Level::Inline | Level::Positioned => continue,
            Level::Float => {
                let (float, d) = least_size(tree, *c, inner, cx);
                lead.floated
                    .add(float != Float::Right, d.margin_box().width);
                continue;
            }
            Level::Block => {}
        }
        let above = above.join(lead.top);
        let inside = leading_at(
            tree,
            *c,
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
        // A box that does not fit beside a float goes below it, which parts them, too (as in Chrome).
        // shortcut: only one float, and only widths that do not depend on content count.
        if lead.floated.width > 0.0 && own_context(tree, *c, cx.styled) {
            let width = least_size(tree, *c, inner, cx).1.border_box().width;
            if width > 0.0 && width + lead.floated.width > inner.0 + FITS {
                return lead;
            }
        }
        lead.top = lead.top.join(inside.all);
        lead.all = lead.top;
        let width = lead.floated.width.max(inside.floated.width);
        lead.floated = inside.floated;
        lead.floated.width = width;
        if !inside.through {
            return lead;
        }
    }
    let height = size.heights.clamp(d.content.height);
    if height == 0.0 && d.border.bottom == 0.0 && d.padding.bottom == 0.0 {
        lead.all = lead.top.join(Strut::of(d.margin.bottom));
        lead.through = true;
    }
    lead
}

/// The `float` of a box, and its size, with the least width that its content can give it.
// Apart from `leading_at`, which nests.
fn least_size<M: TextMeasurer>(
    tree: &BoxTree,
    id: BoxId,
    cb: (f32, Option<f32>),
    cx: &Cx<M>,
) -> (Float, Dimensions) {
    let given = Given {
        cb_height: cb.1,
        ..Given::default()
    };
    let size = box_size(tree, id, cb.0, given, cx);
    let mut d = size.d;
    d.content.width = size.least_width();
    (size.float, d)
}

/// Whether the inline-level box `id` makes a line box: `inline::layout_inline`
/// finds a word, an atomic box, a marker or a `<br>` in it.
fn takes_a_line<M: TextMeasurer>(tree: &BoxTree, id: BoxId, cx: &Cx<M>) -> bool {
    let b = tree.get(id);
    match b.kind {
        BoxKind::TextRun => b
            .text
            .as_deref()
            .is_some_and(|t: &str| !t.trim_matches(' ').is_empty()),
        BoxKind::InlineBox => {
            let mut children = b.children.iter();
            cx.doc.tag_name(b.style.node()) == Some("br")
                || children.any(|c| tree.get(*c).is_inline_level() && takes_a_line(tree, *c, cx))
        }
        BoxKind::InlineBlock | BoxKind::Image | BoxKind::Marker => true,
        _ => false,
    }
}
