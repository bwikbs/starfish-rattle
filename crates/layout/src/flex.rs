// Ported from starfish-rs crates/layout/src/flex.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The content of a flex container (CSS Flexbox 1 §9).
//!
//! What is per axis is in arrays: `X` across the page, `Y` down it. An item is measured at most once
//! and placed once (docs/PLAN-M2.md 3.4), so the steps that call `layout_block` are few and small,
//! and the others read styles: a style takes a lot of stack.

use std::ops::Range;

use starfish_style::{AlignItems, AlignSelf, BoxSizing, FlexWrap, JustifyContent, Length};

use crate::Cx;
use crate::absolute::{move_relative, set_static_position};
use crate::block::{Content, Given, MeasureKey, Pass, layout_block, measure};
use crate::boxtree::{BoxId, BoxKind, BoxTree, Level, TablePart, clips, holds_items, style_of};
use crate::float::FloatContext;
use crate::intrinsic::content_widths;
use crate::measure::TextMeasurer;
use crate::replaced::{Natural, cuts_picture, natural, other_side, replaced_size};
use crate::sizes::{
    Limits, cut, gap, height_limits, nearest, resolve_if_known, width_limits,
};
use crate::table::{captions_height, table_widths};

const X: usize = 0;
const Y: usize = 1;

/// Sizes closer than this are the same.
const EPSILON: f32 = 0.01;

/// Lay out the content of the flex container `id`, whose content x, y and width are set. `limits`
/// is its content height: a `size` within its limits if it is known, else `None` with a minimum and
/// a maximum. Its children are `Level::Block` (the items) or `Positioned`. Only `Place` places the
/// items, with `layout_block`, and leaves the static positions and `Memo::static_align`.
/// Recursion depth is that of the box tree.
pub(crate) fn layout_flex<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    limits: Limits,
    pass: Pass,
    cx: &Cx<M>,
) -> Content {
    let mut flex = Flex::new(tree, id, limits, pass, cx);
    for i in 0..flex.items.len() {
        flex.find_base(tree, i, cx);
    }
    flex.break_lines();
    for i in 0..flex.items.len() {
        flex.find_cross(tree, i, cx);
    }
    flex.align();
    if pass == Pass::Place {
        for i in 0..flex.items.len() {
            flex.place(tree, id, i, cx);
        }
        flex.leave_positioned(tree, id, cx);
    }
    flex.content()
}

struct Flex {
    pass: Pass,
    /// The main axis, `X` or `Y`, and the other one.
    main: usize,
    cross: usize,
    reverse: bool,
    /// `nowrap`.
    single: bool,
    justify: JustifyContent,
    align_items: AlignItems,
    /// Between two items, and between two lines.
    main_gap: f32,
    cross_gap: f32,
    /// Of the container: its content size as far as it is known before that of the items, the limits
    /// of its height, and what it is in the end.
    known: [Option<f32>; 2],
    heights: Limits,
    size: [f32; 2],
    items: Vec<Item>,
    lines: Vec<Line>,
}

/// Sizes are those of the content box.
struct Item {
    id: BoxId,
    grow: f32,
    shrink: f32,
    /// `flex-basis`, or the size of the main axis if that is `auto`. `None` is `content`.
    basis: Option<f32>,
    limits: [Limits; 2],
    /// Its minimum on the main axis is `auto`.
    auto_min: bool,
    image: Option<Image>,
    align: AlignItems,
    /// It is as large as its line.
    stretch: bool,
    margin: [[f32; 2]; 2],
    auto_margin: [[bool; 2]; 2],
    /// Padding, borders and margins.
    edges: [f32; 2],
    // What follows is found step by step.
    base: f32,
    /// The limits of the main size, the automatic minimum included.
    min: f32,
    max: f32,
    size: [f32; 2],
    /// The height that was measured (in a column): that of its content, within its own height and
    /// limits if nothing can grow or shrink.
    content_height: f32,
    /// The first baseline, from the top of the border box.
    first: Option<f32>,
    /// Where its margin box is in the container, inside `auto` margins.
    at: [f32; 2],
}

/// An item that is an image.
struct Image {
    natural: Natural,
    /// The main size its other one gives it, or its picture.
    main: f32,
}

struct Line {
    items: Range<usize>,
    /// The cross size, and where it starts.
    cross: f32,
    at: f32,
    /// The baseline of the items that are aligned with it, from the start of the line.
    ascent: Option<f32>,
}

impl Item {
    fn outer(&self, axis: usize) -> f32 {
        self.size[axis] + self.edges[axis]
    }

    /// The size on `axis` with which its margin box is `outer` long, within its limits.
    fn filling(&self, axis: usize, outer: f32) -> f32 {
        self.limits[axis].clamp((outer - self.edges[axis]).max(0.0))
    }

    /// The height an item of a column has outside of it.
    fn alone(&self) -> f32 {
        let limits = self.limits[Y];
        limits.clamp(limits.size.unwrap_or(self.content_height))
    }

    /// The flex base size within the limits.
    fn hypothetical(&self) -> f32 {
        self.base.min(self.max).max(self.min)
    }

    /// The baseline along the main axis, from the start of the margin box. In a row that is the
    /// first one, or else the bottom edge of the border box, and in a column the left edge of that
    /// (as in Chrome: lines across the page have no baseline down it; starfish-rs has `flex-start`).
    fn ascent(&self, cross: usize) -> f32 {
        self.margin[cross][0] + if cross == X { 0.0 } else { self.first_line() }
    }

    /// The first baseline, from the top of the border box.
    fn first_line(&self) -> f32 {
        let border_box = self.outer(Y) - self.margin[Y][0] - self.margin[Y][1];
        self.first.unwrap_or(border_box)
    }
}

impl Flex {
    /// What the styles say.
    fn new<M: TextMeasurer>(
        tree: &BoxTree,
        id: BoxId,
        heights: Limits,
        pass: Pass,
        cx: &Cx<M>,
    ) -> Flex {
        let b = tree.get(id);
        let style = style_of(cx.styled, b.style);
        let width = b.dimensions.content.width;
        let main = if style.flex_direction.is_row() { X } else { Y };
        let gaps = [
            gap(style.column_gap, Some(width)),
            gap(style.row_gap, heights.size),
        ];
        let mut flex = Flex {
            pass,
            main,
            cross: 1 - main,
            reverse: style.flex_direction.is_reverse(),
            single: style.flex_wrap == FlexWrap::Nowrap,
            justify: style.justify_content,
            align_items: style.align_items,
            main_gap: gaps[main],
            cross_gap: gaps[1 - main],
            known: [Some(width), heights.size],
            heights,
            size: [width, 0.0],
            items: Vec::new(),
            lines: Vec::new(),
        };
        for child in &b.children {
            if tree.get(*child).level != Level::Positioned {
                let item = flex.item(tree, *child, cx);
                flex.items.push(item);
            }
        }
        flex
    }

    fn item<M: TextMeasurer>(&self, tree: &BoxTree, id: BoxId, cx: &Cx<M>) -> Item {
        let b = tree.get(id);
        let s = style_of(cx.styled, b.style);
        let width = self.size[X];
        let d = b.edges(&s, width);
        let pb = [
            d.padding.left + d.padding.right + d.border.left + d.border.right,
            d.padding.top + d.padding.bottom + d.border.top + d.border.bottom,
        ];
        let margin = [
            [d.margin.left, d.margin.right],
            [d.margin.top, d.margin.bottom],
        ];
        let is_auto = |l: Length| l == Length::Auto;
        let auto_margin = [
            [s.margin_left, s.margin_right].map(is_auto),
            [s.margin_top, s.margin_bottom].map(is_auto),
        ];
        let limits = [
            width_limits(&s, Some(width), pb[X]),
            height_limits(&s, self.known[Y], pb[Y]),
        ];
        let outside = match s.box_sizing {
            BoxSizing::ContentBox => 0.0,
            BoxSizing::BorderBox => pb[self.main],
        };
        // A percentage of a height that is not known is `content`.
        let basis = match s.flex_basis {
            Length::Auto => limits[self.main].size,
            l => resolve_if_known(l, self.known[self.main]).map(|b| (b - outside).max(0.0)),
        };
        let align = match align_of(s.align_self, self.align_items) {
            AlignItems::Baseline if auto_margin[self.cross] != [false; 2] => AlignItems::FlexStart,
            align => align,
        };
        let cross_size = [s.width, s.height][self.cross];
        let image = (b.kind == BoxKind::Image).then(|| {
            let natural = natural(b.style.node(), cx);
            let mut s = s.clone().into_owned();
            if self.main == X {
                [s.width, s.min_width, s.max_width] = [Length::Auto; 3];
            } else {
                [s.height, s.min_height, s.max_height] = [Length::Auto; 3];
            }
            let room = width - pb[X] - margin[X][0] - margin[X][1];
            let (w, h) = replaced_size(&s, natural.filled(room), Some(width), self.known[Y]);
            Image {
                natural,
                main: [w, h][self.main],
            }
        });
        Item {
            id,
            grow: s.flex_grow,
            shrink: s.flex_shrink,
            basis,
            limits,
            // What is cut does not have to fit (§4.5).
            auto_min: is_auto([s.min_width, s.min_height][self.main])
                && !clips(tree, id, cx.styled)
                && !cuts_picture(tree, id, &s, cx.doc),
            image,
            align,
            stretch: align == AlignItems::Stretch
                && is_auto(cross_size)
                && auto_margin[self.cross] == [false; 2],
            margin,
            auto_margin,
            edges: [
                pb[X] + margin[X][0] + margin[X][1],
                pb[Y] + margin[Y][0] + margin[Y][1],
            ],
            base: 0.0,
            min: 0.0,
            max: 0.0,
            size: [0.0; 2],
            content_height: 0.0,
            first: None,
            at: [0.0; 2],
        }
    }

    /// The flex base size of an item and the limits of its main size (§9.2, §4.5), and in a column
    /// its width.
    fn find_base<M: TextMeasurer>(&mut self, tree: &mut BoxTree, i: usize, cx: &Cx<M>) {
        let fills = self.stretched(i);
        let it = &mut self.items[i];
        let is_table = tree.get(it.id).part == Some(TablePart::Table);
        if is_table {
            // It is no narrower than its columns.
            let least = content_widths(tree, it.id, None, cx).min;
            let widths = &mut it.limits[X];
            (widths.min, widths.max) = (widths.min.max(least), widths.max.max(least));
            widths.size = widths.size.map(|w| w.max(least));
        }
        if let Some(cross) = fills {
            it.size[self.cross] = cross;
        }
        let (min, max) = if let Some(image) = &it.image {
            let main = match (fills, image.natural.ratio) {
                (Some(h), Some((w, of))) if self.main == X => other_side(h, of, w),
                (Some(w), Some((of, h))) => other_side(w, of, h),
                _ => image.main,
            };
            (main, main)
        } else if self.main == X {
            // An item that is stretched has that height for the percentages in it (§9.8).
            let height = inner_height(tree, it, fills, self.known[Y]);
            let widths = content_widths(tree, it.id, height, cx);
            (widths.min, widths.max)
        } else {
            if fills.is_none() {
                let limits = it.limits[X];
                let own = limits.size.unwrap_or_else(|| {
                    let height = inner_height(tree, it, None, self.known[Y]);
                    let widths = if is_table {
                        // Percentages of its columns count here, other than in a row.
                        table_widths(tree, it.id, false, cx)
                    } else {
                        content_widths(tree, it.id, height, cx)
                    };
                    widths.fit(self.size[X] - it.edges[X])
                });
                it.size[X] = limits.clamp(own);
            }
            // Where nothing can grow or shrink, the item has the height it has by itself, and the
            // baseline that goes with it.
            let flexes = self.heights != Limits::fixed(None) || it.basis != it.limits[Y].size;
            let pass = if flexes {
                Pass::MeasureContent
            } else {
                Pass::Measure
            };
            let key = MeasureKey {
                pass,
                width: it.size[X],
                cb_width: self.size[X],
                cb_height: None,
            };
            let measured = measure(tree, it.id, key, cx);
            (it.content_height, it.first) = (measured.height, measured.first);
            if is_table {
                // It is no lower than its rows. Its captions come on top of its height, but not of
                // the limits of that (as in Chrome).
                let least = measured.height;
                let heights = &mut it.limits[Y];
                (heights.min, heights.max) = (heights.min.max(least), heights.max.max(least));
                heights.size = heights.size.map(|h| h.max(least));
                it.basis = it.basis.map(|b| b + captions_height(tree, it.id));
            }
            (measured.height, measured.height)
        };
        let limits = it.limits[self.main];
        it.base = it.basis.unwrap_or(max);
        it.max = limits.max;
        it.min = if it.auto_min {
            min.min(limits.size.unwrap_or(f32::INFINITY))
                .min(limits.max)
        } else {
            limits.min
        };
    }

    /// The cross size of an item that is stretched to that of the container, if this is known.
    fn stretched(&self, i: usize) -> Option<f32> {
        let it = &self.items[i];
        let cross = self.known[self.cross].filter(|_| self.single && it.stretch)?;
        Some(it.filling(self.cross, cross))
    }

    /// Break the items into lines (§9.3), and find their main sizes and that of the container.
    fn break_lines(&mut self) {
        let main = self.main;
        let room = match self.known[main] {
            _ if self.single => f32::INFINITY,
            Some(size) => size,
            None => self.heights.max,
        };
        let line = |items: Range<usize>| Line {
            items,
            cross: 0.0,
            at: 0.0,
            ascent: None,
        };
        let (mut start, mut used, mut longest) = (0, 0.0, 0.0f32);
        for (i, it) in self.items.iter().enumerate() {
            let outer = it.hypothetical() + it.edges[main];
            if i > start && used + outer > room + EPSILON {
                self.lines.push(line(start..i));
                (start, used) = (i, 0.0);
            }
            used += outer;
            longest = longest.max(used);
            used += self.main_gap;
        }
        self.lines.push(line(start..self.items.len()));
        self.size[main] = self.known[main].unwrap_or(self.heights.clamp(longest));
        for line in &self.lines {
            let room = self.size[main] - self.gaps(line);
            flex_line(&mut self.items[line.items.clone()], main, room);
        }
    }

    /// All gaps between the items of a line.
    fn gaps(&self, line: &Line) -> f32 {
        self.main_gap * line.items.len().saturating_sub(1) as f32
    }

    /// The cross size and the baseline of an item with its main size (§9.4 step 7).
    fn find_cross<M: TextMeasurer>(&mut self, tree: &mut BoxTree, i: usize, cx: &Cx<M>) {
        let fills = self.stretched(i);
        let it = &mut self.items[i];
        if self.main == Y {
            // An image that shrinks gets narrower, too.
            if let Some(image) = it.image.as_ref().filter(|_| fills.is_none()) {
                let limits = it.limits[X];
                let of_height = || {
                    let Natural { size, ratio, .. } = image.natural;
                    ratio.map_or(size.0, |(w, h)| other_side(it.size[Y], h, w))
                };
                it.size[X] = limits.clamp(limits.size.unwrap_or_else(of_height));
            }
            return;
        }
        // To place it is enough then. But who measures the container wants its baseline.
        if fills.is_some() && self.pass == Pass::Place {
            return;
        }
        let key = MeasureKey {
            pass: Pass::Measure,
            width: it.size[X],
            cb_width: self.size[X],
            cb_height: self.known[Y],
        };
        let measured = measure(tree, it.id, key, cx);
        it.first = measured.first;
        it.size[Y] = fills.unwrap_or(measured.height);
    }

    /// Find the cross sizes of the lines and of what is stretched to them (§9.4), and where all
    /// items are (§9.5, §9.6).
    fn align(&mut self) {
        let cross = self.cross;
        let mut total = self.cross_gap * self.lines.len().saturating_sub(1) as f32;
        for line in &mut self.lines {
            let (mut largest, mut ascent, mut descent) = (0.0f32, None::<f32>, f32::NEG_INFINITY);
            for it in &self.items[line.items.clone()] {
                largest = largest.max(it.outer(cross));
                if it.align == AlignItems::Baseline {
                    ascent = Some(it.ascent(cross).max(ascent.unwrap_or(f32::NEG_INFINITY)));
                    descent = descent.max(it.outer(cross) - it.ascent(cross));
                }
            }
            // A baseline can be below the box.
            line.cross = largest.max(ascent.map_or(0.0, |a| a + descent));
            line.ascent = ascent;
            total += line.cross;
        }
        self.size[cross] = self.known[cross].unwrap_or(self.heights.clamp(total));
        // The lines share what is left.
        let each = (self.size[cross] - total).max(0.0) / self.lines.len() as f32;
        let mut at = 0.0;
        for l in 0..self.lines.len() {
            let line = &mut self.lines[l];
            let end = at
                + if self.single {
                    self.size[cross]
                } else {
                    line.cross + each
                };
            line.at = nearest(at);
            line.cross = nearest(end) - line.at;
            at = end + self.cross_gap;
            self.align_line(l);
        }
    }

    fn align_line(&mut self, l: usize) {
        let (main, cross) = (self.main, self.cross);
        let line = &self.lines[l];
        let room = self.size[main] - self.gaps(line);
        let items = &mut self.items[line.items.clone()];
        let free = room - items.iter().map(|it| it.outer(main)).sum::<f32>();
        let count = |auto: [bool; 2]| u8::from(auto[0]) + u8::from(auto[1]);
        let autos: f32 = items
            .iter()
            .map(|it| f32::from(count(it.auto_margin[main])))
            .sum();
        let (mut at, between) = if autos > 0.0 && free > 0.0 {
            (0.0, 0.0)
        } else {
            let n = items.len() as f32;
            let (at, between) = justified(self.justify, free, n, self.reverse);
            // The space at the left or top is whole, and what follows from there on.
            if self.reverse {
                let inside = between * (n - 1.0);
                (free - inside - cut(free - inside - at), between)
            } else {
                (cut(at), between)
            }
        };
        for it in items {
            if it.stretch {
                it.size[cross] = it.filling(cross, line.cross);
            }
            // `auto` margins share what is left.
            let shares = |auto: [bool; 2], free: f32, autos: f32| {
                auto.map(|a| if a { free.max(0.0) / autos } else { 0.0 })
            };
            let before_after = shares(it.auto_margin[main], free, autos);
            let outer = it.outer(main) + before_after[0] + before_after[1];
            let start = if self.reverse {
                self.size[main] - at - outer
            } else {
                at
            };
            it.at[main] = nearest(start + before_after[0]);
            at += outer + self.main_gap + between;

            let free = line.cross - it.outer(cross);
            let autos = count(it.auto_margin[cross]);
            let aligned = match it.align {
                _ if autos > 0 => cut(shares(it.auto_margin[cross], free, f32::from(autos))[0]),
                AlignItems::FlexEnd => free,
                AlignItems::Center => cut(free / 2.0),
                AlignItems::Baseline => line.ascent.unwrap_or(0.0) - it.ascent(cross),
                AlignItems::Stretch | AlignItems::FlexStart => 0.0,
            };
            it.at[cross] = line.at + aligned;
        }
    }

    fn place<M: TextMeasurer>(&mut self, tree: &mut BoxTree, id: BoxId, i: usize, cx: &Cx<M>) {
        let it = &mut self.items[i];
        let is_table = tree.get(it.id).part == Some(TablePart::Table);
        let mut cb = tree.get(id).dimensions;
        cb.content.x += it.at[X];
        cb.content.height = it.at[Y];
        let gives = if self.main == X {
            it.stretch
        } else {
            // Percentages inside see a height that is given as known, which it is with that of the
            // container or a base size that is (§9.8). Else only a flex container or a grid gets it, if
            // it is to share out another height than it has by itself.
            it.image.is_some()
                || is_table
                || self.known[Y].is_some()
                || it.basis.is_some()
                || (holds_items(tree, it.id, cx.styled) && (it.size[Y] - it.alone()).abs() > EPSILON)
        };
        let given = Given {
            width: Some(it.size[X]),
            height: gives.then_some(it.size[Y]),
            cb_height: self.known[Y],
            ..Given::default()
        };
        let laid = layout_block(tree, it.id, cb, given, &mut FloatContext::default(), cx);
        it.first = laid.first;
        // A table has heeded it, but stays as high as its rows.
        if !is_table {
            tree.get_mut(it.id).dimensions.content.height = it.size[Y];
        }
        move_relative(tree, it.id, cb.content.width, self.known[Y], cx.styled);
    }

    /// Leave the static positions of the children that are out of the flow: each is where it would
    /// be as the only item (§4.1).
    fn leave_positioned<M: TextMeasurer>(&self, tree: &mut BoxTree, id: BoxId, cx: &Cx<M>) {
        let content = tree.get(id).dimensions.content;
        let main = match self.justify {
            JustifyContent::Normal | JustifyContent::FlexStart | JustifyContent::SpaceBetween => 0.0,
            JustifyContent::Center | JustifyContent::SpaceAround | JustifyContent::SpaceEvenly => {
                0.5
            }
            JustifyContent::FlexEnd => 1.0,
        };
        for i in 0..tree.get(id).children.len() {
            let child = tree.get(id).children[i];
            if tree.get(child).level != Level::Positioned {
                continue;
            }
            let align = style_of(cx.styled, tree.get(child).style).align_self;
            let mut point = [0.0; 2];
            point[self.main] = if self.reverse { 1.0 - main } else { main };
            point[self.cross] = point_of(align_of(align, self.align_items));
            let x = content.x + cut(self.size[X] * point[X]);
            let y = content.y + cut(self.size[Y] * point[Y]);
            set_static_position(tree, child, x, y);
            tree.memo[child.index()].static_align = point;
        }
    }

    /// The baseline is that of the first line of a row, or else of its item that is nearest to the
    /// left or top edge (§8.5).
    fn content(&self) -> Content {
        let line = self.lines.first().filter(|_| self.main == X);
        let shared = line.and_then(|l| l.ascent.map(|a| l.at + a));
        let of = |it: &Item| it.at[Y] + it.margin[Y][0] + it.first_line();
        let items = self
            .lines
            .first()
            .and_then(|l| self.items.get(l.items.clone()));
        let nearest = items.and_then(|i| if self.reverse { i.last() } else { i.first() });
        let first = shared.or(nearest.map(of));
        Content {
            height: self.size[Y],
            first,
            last: first,
        }
    }
}

/// The alignment of an item in a container with this `align-items`, or the same across.
pub(crate) fn align_of(own: AlignSelf, items: AlignItems) -> AlignItems {
    match own {
        AlignSelf::Auto => items,
        AlignSelf::Stretch => AlignItems::Stretch,
        AlignSelf::FlexStart => AlignItems::FlexStart,
        AlignSelf::FlexEnd => AlignItems::FlexEnd,
        AlignSelf::Center => AlignItems::Center,
        AlignSelf::Baseline => AlignItems::Baseline,
    }
}

/// The `Memo::static_align` of a box that is aligned so.
pub(crate) fn point_of(align: AlignItems) -> f32 {
    match align {
        AlignItems::Stretch | AlignItems::FlexStart | AlignItems::Baseline => 0.0,
        AlignItems::Center => 0.5,
        AlignItems::FlexEnd => 1.0,
    }
}

/// The height that percentages in an item are of: that it is `stretched` to, or its own. In an
/// anonymous one they are of the container.
fn inner_height(
    tree: &BoxTree,
    it: &Item,
    stretched: Option<f32>,
    container: Option<f32>,
) -> Option<f32> {
    match tree.get(it.id).kind {
        BoxKind::AnonymousBlock => container,
        _ => stretched.or(it.limits[Y].known()),
    }
}

/// Resolve the flexible lengths of the items of a line, which have `room` without the gaps (§9.7).
fn flex_line(items: &mut [Item], main: usize, room: f32) {
    let outer = |it: &Item| it.hypothetical() + it.edges[main];
    let grows = items.iter().map(outer).sum::<f32>() < room;
    let factor = |it: &Item| if grows { it.grow } else { it.shrink };
    let weight = |it: &Item| {
        if grows { it.grow } else { it.shrink * it.base }
    };
    // The items that can still change.
    let mut open: Vec<usize> = Vec::new();
    for (i, it) in items.iter_mut().enumerate() {
        let size = it.hypothetical();
        let fixed = factor(it) == 0.0 || (grows && it.base > size) || (!grows && it.base < size);
        it.size[main] = if fixed { size } else { it.base };
        if !fixed {
            open.push(i);
        }
    }
    let free = |items: &[Item]| room - items.iter().map(|it| it.outer(main)).sum::<f32>();
    let initial = free(items);
    while !open.is_empty() {
        for i in &open {
            items[*i].size[main] = items[*i].base;
        }
        let factors: f32 = open.iter().map(|i| factor(&items[*i])).sum();
        let mut free = free(items);
        // Factors under 1 in all take only that part of the space.
        if factors < 1.0 && (initial * factors).abs() < free.abs() {
            free = cut(initial * factors);
        }
        let weights: f32 = open.iter().map(|i| weight(&items[*i])).sum();
        // What the limits add in all decides which items are done.
        let mut violation = 0.0;
        let mut over: Vec<f32> = Vec::with_capacity(open.len());
        for i in &open {
            let it = &mut items[*i];
            let share = if weights > 0.0 && free != 0.0 {
                free * (weight(it) / weights)
            } else {
                0.0
            };
            let want = it.base + share;
            it.size[main] = want.min(it.max).max(it.min).max(0.0);
            over.push(it.size[main] - want);
            violation += it.size[main] - want;
        }
        let mut over = over.into_iter();
        open.retain(|_| {
            let by = over.next().unwrap_or(0.0);
            // No item is left when the sums overflow to something that is not a number.
            (violation > 0.0 && by <= 0.0) || (violation < 0.0 && by >= 0.0)
        });
    }
    // Whole sizes that add up to that of the line. Chrome can have the odd 1/64 px in another item.
    let mut rest = 0.0;
    for it in items {
        let size = it.size[main] + rest;
        // Not `-nearest(-size)`, which is -0.0 for 0.
        it.size[main] = 0.0 - nearest(-size);
        rest = size - it.size[main];
    }
}

/// Where the first of `n` items starts, and what is between two of them besides the gap, with
/// `free` space, which may be negative.
pub(crate) fn justified(justify: JustifyContent, free: f32, n: f32, reverse: bool) -> (f32, f32) {
    let shared = free.max(0.0);
    match justify {
        // Too long, they do not leave the container at its left or top edge.
        JustifyContent::SpaceAround | JustifyContent::SpaceEvenly if reverse && free < 0.0 => {
            (free, 0.0)
        }
        JustifyContent::Normal | JustifyContent::FlexStart => (0.0, 0.0),
        JustifyContent::FlexEnd => (free, 0.0),
        JustifyContent::Center => (free / 2.0, 0.0),
        JustifyContent::SpaceBetween if n > 1.0 => (0.0, shared / (n - 1.0)),
        JustifyContent::SpaceBetween => (0.0, 0.0),
        JustifyContent::SpaceAround => (shared / n / 2.0, shared / n),
        JustifyContent::SpaceEvenly => (shared / (n + 1.0), shared / (n + 1.0)),
    }
}
