// Ported from starfish-rs crates/layout/src/block.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Block layout: width, position, children, height. Margin collapsing is that of
//! starfish-rs 8866dd1 without floats and clearance.

use starfish_style::{ComputedStyle, Length, StyledTree};

use crate::boxtree::{BoxId, BoxTree, style_of};
use crate::dimensions::Dimensions;
use crate::inline::layout_inline;
use crate::margins::{Strut, leading};
use crate::measure::TextMeasurer;

/// Resolve a `Length` against the containing-block width. `Auto` → `None`.
pub(crate) fn resolve(len: Length, cb_width: f32) -> Option<f32> {
    match len {
        Length::Px(v) => Some(v),
        Length::Percent(p) => Some(p / 100.0 * cb_width),
        Length::Auto => None,
    }
}

/// Resolve a `Length` used as a definite value (`Auto` → 0).
pub(crate) fn resolve_or_zero(len: Length, cb_width: f32) -> f32 {
    resolve(len, cb_width).unwrap_or(0.0)
}

/// Lay out a block-level box (`BlockContainer` / `AnonymousBlock`) within its
/// containing block's content geometry. `meet`: all margins that meet at the
/// top edge, or `None` if the box's margins do not collapse with those of its
/// children (the root). Returns the margins that meet at the bottom edge.
/// Recursion depth is that of the box tree.
pub(crate) fn layout_block<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    containing: Dimensions,
    meet: Option<Strut>,
    styled: &StyledTree,
    m: &M,
) -> Strut {
    let style = style_of(styled, tree.get(id).style);
    let d = &mut tree.get_mut(id).dimensions;
    calculate_block_width(d, &style, containing);
    calculate_block_position(d, &style, containing);
    let bottom = layout_block_children(tree, id, &style, meet, styled, m);
    // A percent height against an indefinite CB is `auto`: `content.height`
    // already holds the height of the children.
    if let Length::Px(v) = style.height {
        tree.get_mut(id).dimensions.content.height = v;
    }
    bottom
}

/// Width resolution (content-box, no box-sizing).
fn calculate_block_width(d: &mut Dimensions, style: &ComputedStyle, containing: Dimensions) {
    let cb = containing.content.width;

    let margin_l = resolve(style.margin_left, cb);
    let margin_r = resolve(style.margin_right, cb);
    let border_l = style.border_left_width;
    let border_r = style.border_right_width;
    let padding_l = resolve_or_zero(style.padding_left, cb);
    let padding_r = resolve_or_zero(style.padding_right, cb);
    let width = resolve(style.width, cb);

    // Sum of all non-auto parts (auto width/margins count as 0).
    let total = margin_l.unwrap_or(0.0)
        + border_l
        + padding_l
        + width.unwrap_or(0.0)
        + padding_r
        + border_r
        + margin_r.unwrap_or(0.0);
    let underflow = cb - total;

    let (used_width, used_ml, used_mr) = match width {
        // Auto width fills available space; auto margins → 0.
        None => (
            underflow.max(0.0),
            margin_l.unwrap_or(0.0),
            margin_r.unwrap_or(0.0),
        ),
        // Too wide: auto margins → 0, the right margin takes the overflow.
        Some(w) if total > cb => (
            w,
            margin_l.unwrap_or(0.0),
            margin_r.unwrap_or(0.0) + underflow,
        ),
        Some(w) => match (margin_l, margin_r) {
            // both auto → center
            (None, None) => (w, underflow / 2.0, underflow / 2.0),
            // left auto → absorbs underflow
            (None, Some(mr)) => (w, underflow, mr),
            // right auto → absorbs underflow
            (Some(ml), None) => (w, ml, underflow),
            // none auto → push right margin by underflow (left-aligned)
            (Some(ml), Some(mr)) => (w, ml, mr + underflow),
        },
    };

    d.content.width = used_width;
    d.margin.left = used_ml;
    d.margin.right = used_mr;
    d.border.left = border_l;
    d.border.right = border_r;
    d.padding.left = padding_l;
    d.padding.right = padding_r;
}

/// Position. `containing.content.height` is the running y-cursor.
fn calculate_block_position(d: &mut Dimensions, style: &ComputedStyle, containing: Dimensions) {
    let cb = containing.content.width;

    d.margin.top = resolve_or_zero(style.margin_top, cb);
    d.margin.bottom = resolve_or_zero(style.margin_bottom, cb);
    d.padding.top = resolve_or_zero(style.padding_top, cb);
    d.padding.bottom = resolve_or_zero(style.padding_bottom, cb);
    d.border.top = style.border_top_width;
    d.border.bottom = style.border_bottom_width;

    d.content.x = containing.content.x + d.margin.left + d.border.left + d.padding.left;
    d.content.y = containing.content.y
        + containing.content.height
        + d.margin.top
        + d.border.top
        + d.padding.top;
}

/// Lay out the children and leave their height in `content.height`. Returns the
/// margins that meet at the bottom edge.
fn layout_block_children<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    style: &ComputedStyle,
    meet: Option<Strut>,
    styled: &StyledTree,
    m: &M,
) -> Strut {
    let d = tree.get(id).dimensions;
    let own_bottom = Strut::of(d.margin.bottom);
    let children = tree.get(id).children.clone();

    // `build_children` never mixes the two kinds.
    if children
        .first()
        .is_some_and(|c| tree.get(*c).is_inline_level())
    {
        let h = layout_inline(tree, id, styled, m);
        tree.get_mut(id).dimensions.content.height = h;
        return own_bottom;
    }

    // `y` is where the last border edge is, `pending` the margins since then.
    // Those at the top edge are above it already: it was placed below them.
    let open_top = d.border.top == 0.0 && d.padding.top == 0.0;
    let mut pending = meet.filter(|_| open_top).unwrap_or_default();
    let mut y = -pending.sum();
    let mut empty = true;
    for child in children {
        let lead = leading(tree, child, d.content.width, styled);
        // The top border edge, below the margins that meet there.
        let above = pending.join(lead.top);
        let at = y + above.sum();
        let own = style_of(styled, tree.get(child).style);
        let mut cb = d;
        cb.content.height = at - resolve_or_zero(own.margin_top, d.content.width);
        let below = layout_block(tree, child, cb, Some(above), styled, m);
        let height = tree.get(child).dimensions.border_box().height;
        if lead.through && height == 0.0 {
            pending = pending.join(lead.all);
        } else {
            y = at + height;
            pending = below;
            empty = false;
        }
    }

    // The margins still open at the bottom edge leave the box when nothing
    // parts them from its own.
    let open_bottom = meet.is_some()
        && d.border.bottom == 0.0
        && d.padding.bottom == 0.0
        && !matches!(style.height, Length::Px(_));
    let (height, bottom) = if !open_bottom {
        (y + pending.sum(), own_bottom)
    } else if empty {
        // `y` still holds the top margins: starfish-rs gives an empty block with
        // a negative one a height here, against CSS 2.1 §10.6.3.
        (0.0, pending.join(own_bottom))
    } else {
        (y, pending.join(own_bottom))
    };
    tree.get_mut(id).dimensions.content.height = height.max(0.0);
    bottom
}
