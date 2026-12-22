// Ported from starfish-rs crates/layout/src/margins.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! Collapsing vertical margins (CSS 2.1 §8.3.1). A block's top edge can only be
//! placed knowing the margins inside it that meet it, so those are read from
//! the box tree before it is laid out ([`leading`]); what is left open below it
//! comes out of its layout.

use starfish_style::{Length, StyledTree};

use crate::boxtree::{BoxId, BoxKind, BoxTree, Level, own_context, style_of};
use crate::sizes::{resolve, resolve_or_zero};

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
    /// The block's own top margin.
    pub(crate) margin_top: f32,
    pub(crate) top: Strut,
    /// For an empty block its bottom margin too, else `top`.
    pub(crate) all: Strut,
    /// Nothing separates the block's top and bottom margins.
    pub(crate) through: bool,
}

/// The margins of the block `id` and what is in it that meet at its top edge,
/// in a containing block `cbw` wide.
pub(crate) fn leading(tree: &BoxTree, id: BoxId, cbw: f32, styled: &StyledTree) -> Leading {
    leading_at(tree, id, cbw, styled, 0)
}

/// `leading` of a box `depth` boxes in.
// shortcut: margins collapse through at most 64 boxes, which bounds both the
// stack and the work per box; walk them in a loop if a page needs more.
fn leading_at(tree: &BoxTree, id: BoxId, cbw: f32, styled: &StyledTree, depth: u32) -> Leading {
    let b = tree.get(id);
    let s = style_of(styled, b.style);
    let pad = |l: Length| resolve_or_zero(l, cbw);
    let margin_top = pad(s.margin_top);
    let mut top = Strut::of(margin_top);
    let stop = |top: Strut| Leading {
        margin_top,
        top,
        all: top,
        through: false,
    };
    // `!= 0.0`, as in `layout_blocks`: style lets negative edges in.
    if depth >= 64
        || own_context(tree, id, styled)
        || s.border_top_width != 0.0
        || pad(s.padding_top) != 0.0
    {
        return stop(top);
    }
    let inner = resolve(s.width, cbw).unwrap_or_else(|| {
        let edges =
            s.border_left_width + s.border_right_width + pad(s.padding_left) + pad(s.padding_right);
        cbw - edges - pad(s.margin_left) - pad(s.margin_right)
    });
    for c in &b.children {
        match tree.get(*c).level {
            Level::Inline if takes_a_line(tree, *c) => return stop(top),
            Level::Inline | Level::Float | Level::Positioned => continue,
            Level::Block => {}
        }
        let inside = leading_at(tree, *c, inner, styled, depth + 1);
        top = top.join(inside.all);
        if !inside.through {
            return stop(top);
        }
    }
    // shortcut: a percentage height is `auto` here, and `min-height` 0; the package FLOAT reads them.
    let no_height = !matches!(s.height, Length::Px(v) if v != 0.0);
    if !no_height || s.border_bottom_width != 0.0 || pad(s.padding_bottom) != 0.0 {
        return stop(top);
    }
    Leading {
        margin_top,
        top,
        all: top.join(Strut::of(pad(s.margin_bottom))),
        through: true,
    }
}

/// Whether the inline-level box `id` makes a line box: `inline::layout_inline`
/// finds a word, an atomic box or a marker in it.
fn takes_a_line(tree: &BoxTree, id: BoxId) -> bool {
    let b = tree.get(id);
    match b.kind {
        BoxKind::TextRun => b
            .text
            .as_deref()
            .is_some_and(|t: &str| !t.trim_matches(' ').is_empty()),
        BoxKind::InlineBox => {
            let mut children = b.children.iter();
            children.any(|c| tree.get(*c).is_inline_level() && takes_a_line(tree, *c))
        }
        BoxKind::InlineBlock | BoxKind::Image | BoxKind::Marker => true,
        _ => false,
    }
}
