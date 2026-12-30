// Ported from starfish-rs crates/layout/src/block.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! Block layout: width, position, children, height.

use starfish_dom::Document;
use starfish_style::{BoxSizing, Clear, ComputedStyle, Control, Float, Length, StyledTree, TextAlign};

use crate::Cx;
use crate::absolute::move_relative;
use crate::boxtree::{
    BoxId, BoxKind, BoxTree, Level, TablePart, clips, control_of, fills_height, holds_items,
    is_flex, is_grid, is_quirky_container, own_context, style_of, translate,
};
use crate::dimensions::{Dimensions, EdgeSizes};
use crate::flex::layout_flex;
use crate::float::{Adjoining, FITS, FloatContext, place_out_of_flow};
use crate::grid::layout_grid;
use crate::inline::{layout_inline, marker_extent};
use crate::intrinsic::content_widths;
use crate::margins::{Strut, leading};
use crate::measure::TextMeasurer;
use crate::replaced::{drop_percent_limits, natural, replaced_size};
use crate::sizes::{Limits, cut, edges, height_limits, width_limits};
use crate::table::layout_table;

/// The two modes of layout. **Each box is placed exactly once**, by the `Place` of its parent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Pass {
    #[default]
    Place,
    /// Only sizes and baselines. Makes no box, changes no `children`, and flex containers and grids do
    /// not place their items. It writes `dimensions`, but only their sizes mean something, and only
    /// until the next `Measure` or `Place` writes them anew.
    Measure,
    /// As `Measure`, but without the `height`, `min-height` and `max-height` of this box. Its
    /// children get `Measure`.
    MeasureContent,
}

impl Pass {
    /// The mode of the children.
    pub(crate) fn inside(self) -> Pass {
        match self {
            Pass::Place => Pass::Place,
            Pass::Measure | Pass::MeasureContent => Pass::Measure,
        }
    }
}

/// What the caller of `layout_block` knows. `Given::default()` places a box with a formatting
/// context of its own whose containing block has no known height.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Given {
    pub pass: Pass,
    /// The content width in place of `width` (shrink-to-fit, flex, grid), within its limits. Who gives it
    /// decides where the box is, so the horizontal margins are those specified, `auto` as 0.
    pub width: Option<f32>,
    /// The content height in place of `height`. Percentages inside see it as a known height.
    pub height: Option<f32>,
    /// The height of the containing block, which percentages are of. Unknown (`auto`) is `None`.
    pub cb_height: Option<f32>,
    /// The margins that meet at the top edge. `None` for a box with a formatting context of its
    /// own, which then has its own floats in place of `floats`.
    pub meet: Option<Strut>,
    /// What percentages of a height inside are of, the height of the content, where it is not that
    /// of the style. It does not give the box this height.
    pub basis: Option<f32>,
    /// How much of the width that a block leaves is on its left: 0, 0.5 or 1.
    pub shift: f32,
}

impl Given {
    /// For the blocks in the box `id`, whose content is `height` high as far as that is known.
    pub(crate) fn in_block(
        tree: &BoxTree,
        id: BoxId,
        height: Option<f32>,
        styled: &StyledTree,
    ) -> Given {
        let align = styled.get(tree.get(id).style.node()).map(|s| s.text_align);
        Given {
            cb_height: height,
            shift: match align {
                Some(TextAlign::CenterBlocks) => 0.5,
                Some(TextAlign::RightBlocks) => 1.0,
                _ => 0.0,
            },
            ..Given::default()
        }
    }
}

/// `height`, a `BoxSize::height_inside`, for the `top` and `bottom` of relative boxes in `id`: these do
/// not look further out.
// shortcut: those of a float do, if it is a child of a block; pass this on to `float` when a page has
// `top: 50%` on such a one.
pub(crate) fn offset_height<M: TextMeasurer>(
    tree: &BoxTree,
    id: BoxId,
    height: Option<f32>,
    cx: &Cx<M>,
) -> Option<f32> {
    let is_known = fills_height(tree, id, cx.doc) || !tree.memo[id.index()].passes_height;
    height.filter(|_| is_known)
}

/// What layout finds that is not in `dimensions`. Baselines are from the top of the border box.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Laid {
    /// The margins that meet at the bottom edge.
    pub below: Strut,
    pub first: Option<f32>,
    pub last: Option<f32>,
}

/// The content of a run of lines, a flex container or a grid. Baselines are from the top of the content
/// box.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Content {
    pub height: f32,
    pub first: Option<f32>,
    pub last: Option<f32>,
}

/// Lay out one box (`Image` too): its width and limits, horizontal `auto` margins, height and
/// limits. Its margin box goes to the left edge of the content area of `containing`, and
/// `containing.content.height` below the top of it: for a block that is where the last one ended.
/// `position: relative` is left to the caller (`move_relative`).
/// Recursion depth is that of the box tree.
pub(crate) fn layout_block<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    containing: Dimensions,
    given: Given,
    floats: &mut FloatContext,
    cx: &Cx<M>,
) -> Laid {
    #[cfg(test)]
    tree.memo[id.index()].count(given.pass);
    let (limits, cb_height, mut below) = size_box(tree, id, containing, given, cx);
    let (kind, part, d) = (
        tree.get(id).kind,
        tree.get(id).part,
        tree.get(id).dimensions,
    );
    let mut own_floats = FloatContext::default();
    let floats = if given.meet.is_some() {
        floats
    } else {
        &mut own_floats
    };
    let pass = given.pass.inside();

    let mut content = if kind == BoxKind::Image {
        Content::default()
    } else if part == Some(TablePart::Table) {
        layout_table(tree, id, (limits, given.height.is_some()), pass, cx)
    } else if is_flex(tree, id, cx.styled) {
        layout_flex(tree, id, limits, pass, cx)
    } else if is_grid(tree, id, cx.styled) {
        layout_grid(tree, id, limits, pass, cx)
    } else if has_lines(tree, id) {
        layout_inline(tree, id, cb_height, pass, floats, cx)
    } else {
        let (content, open) = layout_blocks(tree, id, given.meet, cb_height, pass, floats, cx);
        // The margins still open at the bottom edge leave the box when nothing parts them from its
        // own.
        if limits.size.is_none() && limits.clamp(content.height) == content.height {
            below = open.map_or(below, |open| open.join(below));
        }
        content
    };
    if given.meet.is_none() {
        // As high as its own floats reach (CSS 2.1 §10.6.7).
        let bottom = floats.clearance(Clear::Both, d.content.y);
        content.height = content.height.max(bottom - d.content.y);
    }
    let height = match part {
        // It has heeded them.
        Some(TablePart::Table) => content.height,
        _ => limits.size.unwrap_or(limits.clamp(content.height)),
    };
    tree.get_mut(id).dimensions.content.height = height;
    fill_height(tree, id, &given, &limits, &below, cx.doc);
    hang_marker(tree, id, pass, cx);
    center_control(tree, id, pass, &mut content, cx);
    let top = d.border.top + d.padding.top;
    let from_border = |b: Option<f32>| b.map(|b| top + b);
    Laid {
        below,
        first: from_border(content.first),
        last: from_border(content.last),
    }
}

/// Not part of `layout_block`, whose stack frame counts once for each level of nesting.
#[inline(never)]
fn has_lines(tree: &BoxTree, id: BoxId) -> bool {
    let children = &tree.get(id).children;
    children.iter().any(|c| tree.get(*c).is_inline_level())
}

/// If the box `fills_height`, make it as high as what is around it, less the margins that meet at its top
/// and `below` it.
#[inline(never)]
fn fill_height(
    tree: &mut BoxTree,
    id: BoxId,
    given: &Given,
    limits: &Limits,
    below: &Strut,
    doc: &Document,
) {
    if limits.size.is_some() || !fills_height(tree, id, doc) {
        return;
    }
    let d = &mut tree.get_mut(id).dimensions;
    let pb_v = d.border_box().height - d.content.height;
    let above = given.meet.map_or(d.margin.top, Strut::sum);
    if let Some(around) = given.cb_height {
        let height = limits.clamp(around - above - below.sum() - pb_v);
        d.content.height = d.content.height.max(height);
    }
}

/// Put the marker of a list item without a line at its top edge. The item gets room for it,
/// whatever its `height`, but not if all blocks in it are in inline boxes (as in Chrome).
// shortcut: in Chrome such a block, if it has a height, is moved down to the baseline of the
// marker; do so when pages need it.
#[inline(never)]
fn hang_marker<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, pass: Pass, cx: &Cx<M>) {
    if !tree.memo[id.index()].hangs_marker {
        return;
    }
    let (marker, li) = (tree.get(id).children[0], tree.get(id).style.node());
    let mut cb = tree.get(id).dimensions;
    let border = cb.border_box();
    let edges = border.height - cb.content.height;
    (cb.content.y, cb.content.height) = (border.y, 0.0);
    let given = Given {
        pass,
        ..Given::default()
    };
    layout_block(tree, marker, cb, given, &mut FloatContext::default(), cx);
    let room = tree.get(marker).dimensions.content.height - edges;
    let is_own = |c: &BoxId| {
        let b = tree.get(*c);
        b.level == Level::Block && cx.doc.parent(b.style.node()) == Some(li)
    };
    if tree.get(id).children[1..].iter().any(is_own) {
        let height = &mut tree.get_mut(id).dimensions.content.height;
        *height = height.max(room);
    }
}

/// Move the content of a button or a field to the middle of its height. Not part of `layout_block`,
/// whose stack frame counts once for each level of nesting.
#[inline(never)]
fn center_control<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    pass: Pass,
    content: &mut Content,
    cx: &Cx<M>,
) {
    let control = control_of(tree, id, cx.styled);
    if !matches!(control, Control::Button | Control::Field) || holds_items(tree, id, cx.styled) {
        return;
    }
    let d = tree.get(id).dimensions;
    let height = d.content.height;
    let mut down = cut((height - content.height) / 2.0);
    if control == Control::Button {
        down = down.max(0.0);
    }
    if pass == Pass::Place && down != 0.0 {
        align_content(tree, id, down);
    }
    // Without a line, the last baseline is the bottom of the content or of the border.
    let bottom = match control {
        Control::Field => height + d.padding.bottom + d.border.bottom,
        _ => height,
    };
    content.first = content.first.map(|b| b + down);
    content.last = Some(content.last.map_or(bottom, |b| b + down));
}

/// Set the `dimensions` of a box, except a height that its content decides, which is 0 so far.
/// Returns the limits of that height; a `size` is final. Also `BoxSize::height_inside`, and its bottom
/// margin.
fn size_box<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    containing: Dimensions,
    given: Given,
    cx: &Cx<M>,
) -> (Limits, Option<f32>, Strut) {
    let cb = containing.content;
    let size = box_size(tree, id, cb.width, given, cx);
    let mut d = size.d;
    if !size.fills && given.width.is_none() {
        share_margins(&mut d, size.auto_margins, cb.width, given.shift);
    }
    d.content.x = cb.x + d.margin.left + d.border.left + d.padding.left;
    d.content.y = cb.y + cb.height + d.margin.top + d.border.top + d.padding.top;
    tree.get_mut(id).dimensions = d;
    let below = Strut::of(d.margin.bottom, size.quirky_margins[1]);
    (size.heights, size.height_inside, below)
}

/// What the style of a box says about its size and its place among floats.
pub(crate) struct BoxSize {
    /// The edges, with `auto` margins as 0, and the size of the content. A height that the content
    /// decides is 0.
    pub d: Dimensions,
    /// The limits of the height; a `size` is final.
    pub heights: Limits,
    /// What percentages of a height in it are of.
    pub height_inside: Option<f32>,
    /// The limits of the width; a `size` is the specified one, within them.
    pub widths: Limits,
    /// The width is what the containing block leaves.
    pub fills: bool,
    /// Whether the left and the right margin are `auto`.
    pub auto_margins: [bool; 2],
    pub float: Float,
    pub clear: Clear,
    /// That of the style.
    pub quirky_margins: [bool; 2],
}

impl BoxSize {
    /// The content width, as far as the content does not decide it.
    pub(crate) fn least_width(&self) -> f32 {
        self.widths.size.unwrap_or(self.widths.min)
    }
}

/// The size of the box `id`, except what its content decides. A table is no narrower than its
/// columns, and with `width: auto` no wider than they like. So is a form control with `width: auto`,
/// but for its `max-width`, and a <fieldset> is no narrower than its content.
pub(crate) fn box_size<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    cb_width: f32,
    given: Given,
    cx: &Cx<M>,
) -> BoxSize {
    let mut size = style_size(tree, id, cb_width, given, cx);
    let is_table = tree.get(id).part == Some(TablePart::Table);
    let is_auto = size.widths.size.is_none() && given.width.is_none();
    // Whether it takes the width of its content, or at least the least one of that.
    let (fits, holds) = match control_of(tree, id, cx.styled) {
        Control::None => (is_table, is_table),
        Control::Fieldset => (false, has_auto_min(tree, id, cx.styled)),
        _ => (is_auto, false),
    };
    if fits || holds {
        let content = content_widths(tree, id, None, cx);
        let widths = &mut size.widths;
        let least = if holds {
            content.min
        } else {
            content.min.min(widths.max)
        };
        widths.min = widths.min.max(least);
        if fits {
            widths.max = widths.max.min(content.max);
        }
        widths.size = widths.size.map(|w| w.max(widths.min));
        let given = given.width.map(|w| w.max(least));
        let fill = (cb_width - outer_width(&size.d) + size.d.content.width).max(0.0);
        size.d.content.width = given.or(widths.size).unwrap_or(widths.clamp(fill));
        size.fills &= !fits && size.d.content.width == fill;
    }
    size
}

fn has_auto_min(tree: &BoxTree, id: BoxId, styled: &StyledTree) -> bool {
    let style = styled.get(tree.get(id).style.node());
    style.is_some_and(|s| s.min_width == Length::Auto)
}

// Apart from what nests: a style takes a lot of stack.
fn style_size<M: TextMeasurer>(
    tree: &BoxTree,
    id: BoxId,
    cb_width: f32,
    given: Given,
    cx: &Cx<M>,
) -> BoxSize {
    let b = tree.get(id);
    let style = style_of(cx.styled, b.style);
    let mut d = b.edges(&style, cb_width);
    let is_cell = b.part == Some(TablePart::Cell);
    if is_cell {
        d.margin = EdgeSizes::default();
    }
    let pb_h = d.padding.left + d.padding.right + d.border.left + d.border.right;
    let pb_v = d.padding.top + d.padding.bottom + d.border.top + d.border.bottom;

    let cb_height = tree.memo[id.index()].cell_height.or(given.cb_height);
    let mut widths = width_limits(&style, Some(cb_width), pb_h);
    let room = (cb_width - outer_width(&d)).max(0.0);
    let mut width = widths.size.map(|w| widths.clamp(w));
    let mut heights = match given.pass {
        Pass::MeasureContent => Limits::fixed(None),
        // Its row gives it a height.
        _ if is_cell => Limits::fixed(None),
        _ => height_limits(&style, cb_height, pb_v),
    };
    let mut height = given.height.or(heights.known());
    if b.kind == BoxKind::Image {
        let natural = natural(b.style.node(), cx);
        let mut style = image_style(&style, pb_h, given);
        if tree.memo[id.index()].passes_height {
            drop_percent_limits(&mut style);
        }
        let (w, h) = replaced_size(&style, natural.filled(room), Some(cb_width), cb_height);
        (width, height) = (Some(w), Some(given.height.unwrap_or(h)));
        if let Some(limits) = natural.fill_limits(&style, cb_width, cb_height) {
            (width, widths) = (None, limits);
        }
    }
    if height.is_some() {
        heights = Limits::fixed(height);
    }
    let mut inside = given.basis.or(heights.size);
    if b.kind == BoxKind::AnonymousBlock && b.part.is_none() {
        // It is not a containing block (CSS 2.1 §10.1).
        inside = given.cb_height;
    } else if inside.is_none() && fills_height(tree, id, cx.doc) {
        let fill = given
            .cb_height
            .map(|h| h - d.margin.top - d.margin.bottom - pb_v);
        inside = fill.map(|h| heights.clamp(h));
        // Not along the main axis, as in Chrome: there it is only as high as its content for its items.
        if is_grid(tree, id, cx.styled) || is_flex(tree, id, cx.styled) && style.flex_direction.is_row() {
            heights.min = inside.unwrap_or(heights.min);
        }
    } else if inside.is_none() && tree.memo[id.index()].passes_height {
        inside = given.cb_height;
    }

    d.content.width = given.width.or(width).unwrap_or(widths.clamp(room));
    d.content.height = heights.size.unwrap_or(0.0);
    BoxSize {
        d,
        heights,
        height_inside: inside,
        // At a limit, too, the width is as one specified (CSS 2.1 §10.4).
        fills: width.is_none() && d.content.width == room,
        widths: Limits {
            size: width,
            ..widths
        },
        auto_margins: [style.margin_left, style.margin_right].map(|l| l == Length::Auto),
        float: style.float,
        clear: style.clear,
        quirky_margins: style.quirky_margins,
    }
}

fn outer_width(d: &Dimensions) -> f32 {
    d.margin.left
        + d.border.left
        + d.padding.left
        + d.content.width
        + d.padding.right
        + d.border.right
        + d.margin.right
}

/// Give the horizontal margins of a block, whose width is known, what is left of the containing
/// block (CSS 2.1 §10.3.3). `shift` is that of `Given`.
pub(crate) fn share_margins(d: &mut Dimensions, auto: [bool; 2], cb_width: f32, shift: f32) {
    let total = outer_width(d);
    let left_over = cb_width - total;
    match auto {
        // Too wide: auto margins stay 0, and the right margin takes the overflow.
        _ if total > cb_width => d.margin.right += left_over,
        [true, true] => {
            d.margin.left = cut(left_over / 2.0);
            d.margin.right = left_over - d.margin.left;
        }
        [true, false] => d.margin.left = left_over,
        [false, true] => d.margin.right += left_over,
        [false, false] => {
            let left = cut(left_over * shift);
            d.margin.left += left;
            d.margin.right += left_over - left;
        }
    }
}

/// The style of an image for `replaced_size`: with a width that is given in place of its own, which
/// the height follows, and without a height while its content is measured.
fn image_style(style: &ComputedStyle, pb_h: f32, given: Given) -> ComputedStyle {
    let mut style = style.clone();
    if let Some(w) = given.width {
        let outside = if style.box_sizing == BoxSizing::BorderBox {
            pb_h
        } else {
            0.0
        };
        style.width = Length::Px(w + outside);
        (style.min_width, style.max_width) = (Length::Auto, Length::Auto);
    }
    if given.pass == Pass::MeasureContent {
        style.height = Length::Auto;
        (style.min_height, style.max_height) = (Length::Auto, Length::Auto);
    }
    style
}

/// Lay out children that are blocks, floats and positioned boxes. Returns the margins that are open
/// at the bottom edge, too, `None` if they stay inside.
fn layout_blocks<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    meet: Option<Strut>,
    cb_height: Option<f32>,
    pass: Pass,
    floats: &mut FloatContext,
    cx: &Cx<M>,
) -> (Content, Option<Strut>) {
    let mut d = tree.get(id).dimensions;
    d.content.height = 0.0;
    let given = Given {
        pass,
        ..Given::in_block(tree, id, cb_height, cx.styled)
    };
    let mut content = Content::default();

    // `y` is where the last border edge is, `pending` the margins since then.
    // Those at the top edge are above it already: it was placed below them.
    let open_top = d.border.top == 0.0 && d.padding.top == 0.0;
    let mut pending = meet.filter(|_| open_top).unwrap_or_default();
    let drops_quirky = is_quirky_container(tree, id, cx.doc);
    if drops_quirky {
        pending.drop_quirky();
    }
    let mut y = -pending.sum();
    let mut empty = true;
    // At the top edge, whose margins are still open.
    let mut at_top = open_top && meet.is_some();
    if at_top {
        floats.open_edge();
    } else {
        floats.settle();
    }
    // The last margins meet that of a box with clearance.
    let mut parted = false;
    for i in usize::from(tree.memo[id.index()].hangs_marker)..tree.get(id).children.len() {
        let child = tree.get(id).children[i];
        if matches!(tree.get(child).level, Level::Float | Level::Positioned) {
            place_out_of_flow(tree, child, d, y + pending.sum(), given, floats, cx);
            continue;
        }
        let below = |clear: Clear, at: f32| floats.clearance(clear, d.content.y + at) - d.content.y;
        let cleared = |clear: Clear, inside: Strut| {
            let at = y + pending.join(inside).sum();
            // More than rounding.
            below(clear, at) > at + FITS
        };
        let adjoining = floats.adjoining();
        let mut lead = leading(tree, child, d.content, given, cx, adjoining, &cleared);
        let alone = own_context(tree, child, cx.styled);
        // The top border edge, below the margins that meet there.
        let mut above = pending.join(lead.top);
        let mut at = y + above.sum();
        let with_edge = adjoining.named(lead.clear);
        if with_edge || cleared(lead.clear, lead.top) {
            // Clearance parts the margins (CSS 2.1 §9.5.2). The box is right below the floats, or
            // by its margin if that is lower. That margin would move floats at the top edge, too:
            // then it does not count (as in Chrome).
            let from = if with_edge { y + pending.sum() } else { at };
            at = below(lead.clear, from);
            // All that meets at its top edge does so there: nothing in it is cleared by its margin.
            let no = |_: Clear, _: Strut| false;
            lead = leading(tree, child, d.content, given, cx, Adjoining::default(), &no);
            above = lead.top;
            (y, pending) = (at - above.sum(), Strut::default());
            (at_top, parted) = (false, true);
            floats.settle();
        }
        let mut cb = d;
        let mut given = given;
        if alone {
            let here = y + pending.sum();
            // At the top edge its margin would take the floats down with it, so one that does not
            // fit beside them is right below them, without it (as Chrome does; `leading` leaves it
            // out of the margins of this box).
            if at_top && beside_floats(tree, child, d, here, given, floats, cx).0 > here {
                (at, y, pending) = (here, here, Strut::default());
            }
            let (top, place) = beside_floats(tree, child, d, at, given, floats, cx);
            at = top;
            if let Some((dx, width)) = place {
                cb.content.x += dx;
                given.width = Some(width);
            }
        } else {
            given.meet = Some(above);
        }
        cb.content.height = at - lead.margin_top;
        let laid = layout_block(tree, child, cb, given, floats, cx);
        let height = tree.get(child).dimensions.border_box().height;
        if tree.memo[child.index()].has_marker
            && let Some(first) = laid.first
        {
            // It makes room for a marker that is higher than its first line (as in Chrome).
            let lower = (marker_extent(tree, id, cx).0 - first).max(0.0);
            at += lower;
            translate(tree, child, 0.0, lower);
        }
        content.first = content.first.or(laid.first.map(|b| at + b));
        // Form controls but a <textarea> or a list keep theirs, as does the box of the text in a field.
        let keeps = tree.get(child).part.is_some()
            || holds_items(tree, child, cx.styled)
            || !matches!(
                control_of(tree, child, cx.styled),
                Control::None | Control::Area
            )
            || control_of(tree, id, cx.styled) == Control::Field;
        let last = if clips(tree, child, cx.styled) && !keeps {
            // As in Chrome: its bottom margin edge, whatever is in it. A table has none for this.
            Some(height + tree.get(child).dimensions.margin.bottom)
        } else {
            laid.last
        };
        content.last = last.map(|b| at + b).or(content.last);
        if lead.through && height == 0.0 {
            pending = pending.join(lead.all);
        } else {
            y = at + height;
            pending = laid.below;
            if alone && control_of(tree, child, cx.styled) == Control::Legend {
                // What is below it is in a box of its own.
                y += pending.sum();
                pending = Strut::default();
            }
            (at_top, empty, parted) = (false, false, false);
        }
        if !at_top {
            floats.settle();
        }
        if pass == Pass::Place {
            let height = offset_height(tree, id, cb_height, cx);
            move_relative(tree, child, d.content.width, height, cx.styled);
        }
    }

    // Margins that meet that of a box with clearance stay inside (CSS 2.1 §8.3.1).
    let open_bottom =
        meet.is_some() && d.border.bottom == 0.0 && d.padding.bottom == 0.0 && !parted;
    let height = if !open_bottom {
        if drops_quirky {
            pending.drop_quirky();
        }
        y + pending.sum()
    } else if empty {
        // `y` still holds the top margins: starfish-rs gives an empty block with
        // a negative one a height here, against CSS 2.1 §10.6.3.
        0.0
    } else {
        y
    };
    content.height = height.max(0.0);
    (content, Some(pending).filter(|_| open_bottom))
}

/// A box with a formatting context of its own stays clear of the floats around it (CSS 2.1 §9.5):
/// returns its top border edge, `at` or below the floats it does not fit beside, both from the top
/// of `cb`, the content box of its containing block. If floats are beside it there, also how far it
/// is from its left edge without them, and its content width.
// shortcut: a height that its content decides counts as its minimum, so it can run into a float
// further down; lay it out for each place when pages need it.
fn beside_floats<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    cb: Dimensions,
    at: f32,
    given: Given,
    floats: &FloatContext,
    cx: &Cx<M>,
) -> (f32, Option<(f32, f32)>) {
    // Down the page in its own coordinates: in others, rounding can lead back to the same float for
    // ever.
    let top = cb.content.y + at;
    if floats.next_bottom(top).is_none() {
        return (at, None);
    }
    let size = box_size(tree, id, cb.content.width, given, cx);
    let d = size.d;
    let pb = d.border_box().width - d.content.width;
    let pb_v = d.border_box().height - d.content.height;
    let height = d.border_box().height.max(size.heights.min + pb_v);
    let (left, right) = (cb.content.x, cb.content.x + cb.content.width);
    let mut y = top;
    loop {
        let at = if y == top { at } else { y - cb.content.y };
        let band = floats.band(y, height, left, right);
        if band == (left, right) {
            return (at, None);
        }
        let l = band.0.max(left + d.margin.left);
        let room = band.1.min(right - d.margin.right) - l;
        if room > 0.0 && size.least_width() + pb <= room + FITS {
            let width = size.widths.size.unwrap_or(size.widths.clamp(room - pb));
            let spare = (room - pb - width).max(0.0);
            let dx = match size.auto_margins {
                [true, true] => cut(spare / 2.0),
                [true, false] => spare,
                [false, false] => cut(spare * given.shift),
                [false, true] => 0.0,
            };
            return (at, Some((l + dx - left - d.margin.left, width)));
        }
        match floats.next_bottom(y) {
            Some(next) => y = next,
            None => return (at, None),
        }
    }
}

/// Lay out a box whose width follows its content (a float, inline-block or absolutely positioned
/// box). `width: auto` is `fit(available - its horizontal margins, borders and padding)`. The
/// horizontal margins are those specified (`auto` is 0), so its margin box is no wider than it.
/// The box has a formatting context of its own; where it goes is up to the caller (`translate`).
pub(crate) fn layout_fitted<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    containing: Dimensions,
    available: f32,
    given: Given,
    cx: &Cx<M>,
) -> Laid {
    let mut given = Given {
        meet: None,
        ..given
    };
    if given.width.is_none() {
        given.width = fitted_width(tree, id, containing.content.width, available, given, cx);
    }
    let laid = layout_block(
        tree,
        id,
        containing,
        given,
        &mut FloatContext::default(),
        cx,
    );
    fit_margins(tree, id, containing.content.width, cx);
    laid
}

/// Move the content of a box that is in its place down, but not the box.
pub(crate) fn align_content(tree: &mut BoxTree, id: BoxId, dy: f32) {
    for i in 0..tree.get(id).children.len() {
        let child = tree.get(id).children[i];
        translate(tree, child, 0.0, dy);
    }
}

/// Take back what `share_margins` gave the horizontal margins of `id`.
fn fit_margins<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, cb_width: f32, cx: &Cx<M>) {
    let margin = edges(&style_of(cx.styled, tree.get(id).style), cb_width).margin;
    let d = &mut tree.get_mut(id).dimensions;
    let dx = margin.left - d.margin.left;
    (d.margin.left, d.margin.right) = (margin.left, margin.right);
    translate(tree, id, dx, 0.0);
}

/// The content width of a box with `width: auto` whose width follows its content.
fn fitted_width<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    cb_width: f32,
    available: f32,
    given: Given,
    cx: &Cx<M>,
) -> Option<f32> {
    let b = tree.get(id);
    let style = style_of(cx.styled, b.style);
    if style.width != Length::Auto {
        return None;
    }
    let d = b.edges(&style, cb_width);
    if b.kind == BoxKind::Image {
        // Only one that fills it hangs on the room there is.
        let mut style = style;
        if tree.memo[id.index()].passes_height {
            drop_percent_limits(style.to_mut());
        }
        let cb_height = tree.memo[id.index()].cell_height.or(given.cb_height);
        let natural = natural(b.style.node(), cx);
        let limits = natural.fill_limits(&style, cb_width, cb_height)?;
        return Some(limits.clamp((available - outer_width(&d)).max(0.0)));
    }
    let pb = d.padding.left + d.padding.right + d.border.left + d.border.right;
    let limits = width_limits(&style, Some(cb_width), pb);
    let height = given.height.or_else(|| {
        let pb_v = d.padding.top + d.padding.bottom + d.border.top + d.border.bottom;
        let passes = |_: &f32| tree.memo[id.index()].passes_height;
        let own = height_limits(&style, given.cb_height, pb_v).known();
        own.or(given.cb_height.filter(passes))
    });
    Some(limits.clamp(content_widths(tree, id, height, cx).fit(available - outer_width(&d))))
}

/// The content height, and the first baseline from the top of the border box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Measured {
    pub height: f32,
    pub first: Option<f32>,
}

/// All that decides the result. `cb_width` and `cb_height` are the content size of the containing
/// block, the flex container, the area in a grid or the table: percentages of padding are of the width.
/// `MeasureContent` does not look at the height, so its `cb_height` is `None`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MeasureKey {
    pub pass: Pass,
    pub width: f32,
    pub cb_width: f32,
    pub cb_height: Option<f32>,
}

/// Lay out the box `id` at the content width `key.width` for its `Measured` alone, or take what
/// `Memo::measured` has for the same `key`. `key.pass` is `Measure` (with its own height and
/// limits) or `MeasureContent` (without). Only flex, grid and tables call it, before they place the box.
pub(crate) fn measure<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    key: MeasureKey,
    cx: &Cx<M>,
) -> Measured {
    if let Some((known, measured)) = tree.memo[id.index()].measured
        && known == key
    {
        return measured;
    }
    let mut cb = Dimensions::default();
    cb.content.width = key.cb_width;
    let given = Given {
        pass: key.pass,
        width: Some(key.width),
        cb_height: key.cb_height,
        ..Given::default()
    };
    let laid = layout_block(tree, id, cb, given, &mut FloatContext::default(), cx);
    let height = tree.get(id).dimensions.content.height;
    let measured = Measured {
        height,
        first: laid.first,
    };
    tree.memo[id.index()].measured = Some((key, measured));
    measured
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_is_sized_by_what_is_given() {
        let mut style = ComputedStyle::initial();
        [style.width, style.min_width, style.max_width] = [Length::Px(9.0); 3];
        [style.height, style.min_height, style.max_height] = [Length::Px(8.0); 3];
        let of = |style: &ComputedStyle, given: Given| {
            let s = image_style(style, 6.0, given);
            (
                [s.width, s.min_width, s.max_width],
                [s.height, s.min_height, s.max_height],
            )
        };
        let auto = [Length::Auto; 3];
        let (own_w, own_h) = ([Length::Px(9.0); 3], [Length::Px(8.0); 3]);
        assert_eq!(of(&style, Given::default()), (own_w, own_h));
        // Its content does not know its height.
        let content = Given {
            pass: Pass::MeasureContent,
            ..Given::default()
        };
        assert_eq!(of(&style, content), (own_w, auto));
        let measure = Given {
            pass: Pass::Measure,
            ..Given::default()
        };
        assert_eq!(of(&style, measure), (own_w, own_h));
        // A width that is given is that of the content.
        let wide = Given {
            width: Some(50.0),
            ..Given::default()
        };
        let width = |w: f32| [Length::Px(w), Length::Auto, Length::Auto];
        assert_eq!(of(&style, wide), (width(50.0), own_h));
        style.box_sizing = BoxSizing::BorderBox;
        assert_eq!(of(&style, wide), (width(56.0), own_h));
    }
}
