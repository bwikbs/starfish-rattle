// Ported from starfish-rs crates/layout/src/table.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! Tables: the grid of the cells, the widths of its columns, the heights of its rows.
//!
//! The widths are those of CSS Tables 3 §4, and where that is open, or browsers differ from it,
//! those measured in Chrome. Each cell is laid out twice: once at its width for its height, once in
//! its place.

mod collapse;
mod columns;
mod grid;
mod rows;

use std::ops::Range;

use starfish_dom::Mode;
use starfish_style::{BoxSizing, Length, VerticalAlign};

use crate::Cx;
use crate::absolute::{move_relative, relative_offset};
use crate::block::{Content, Given, Pass, align_content, layout_block};
use crate::boxtree::{BoxId, BoxKind, BoxTree, Line, TablePart, style_of};
use crate::dimensions::{Dimensions, Rect};
use crate::float::FloatContext;
use crate::inline::outer_widths;
use crate::intrinsic::ContentWidths;
use crate::measure::TextMeasurer;
use crate::sizes::{Limits, cut, height_limits};

pub(crate) use collapse::collapse_borders;
use collapse::own_style;
use columns::{Column, columns_of, preferred, shares};
use grid::{Cell, Grid};
use rows::{Row, Section, grow_sections, grow_spanned};

/// As wide as there is room: percentages that leave nothing for a column without one.
const ENDLESS: f32 = 1_000_000.0;

/// What of the style of a table its grid needs.
struct Look {
    /// Between two columns and between two rows.
    spacing: [f32; 2],
    /// Even a percentage of what is not known.
    has_height: bool,
    /// `table-layout: fixed`, and there is a width to share out.
    is_fixed: bool,
    has_percent_width: bool,
    /// The horizontal border and padding, percentages as 0.
    around: f32,
}

// Apart from what nests, as all here that has a style: that takes a lot of stack.
fn look_of<M: TextMeasurer>(tree: &BoxTree, id: BoxId, cx: &Cx<M>) -> Look {
    let b = tree.get(id);
    let style = style_of(cx.styled, b.style);
    // Both are inherited, so an anonymous table has them of the element around it.
    let inherited = cx.styled.get(b.style.node());
    let spacing = inherited.map_or([0.0; 2], |s| {
        if s.border_collapse {
            [0.0; 2]
        } else {
            s.border_spacing.map(cut)
        }
    });
    Look {
        spacing,
        has_height: style.height != Length::Auto,
        is_fixed: style.table_fixed && style.width != Length::Auto,
        has_percent_width: style.width.has_percent(),
        around: b.edges(&style, 0.0).border_box().width,
    }
}

/// The `(min, max)` widths of the content of the table `id`. For `content_widths`, which keeps
/// them. `ignores_percent`: for a cell or a flex item around the table, percentages of columns do
/// not count.
pub(crate) fn table_widths<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    ignores_percent: bool,
    cx: &Cx<M>,
) -> ContentWidths {
    let look = look_of(tree, id, cx);
    let grid = Grid::of(tree, id, cx);
    let columns = columns_of(tree, &grid, &look, cx);
    let spacing = spacing_of(&columns, look.spacing[0]);
    let mut min = columns::least(&columns, look.is_fixed) + spacing;
    let mut max = preferred(&columns, ignores_percent) + spacing;
    for c in captions(tree, id) {
        min = min.max(outer_widths(tree, c, None, None, cx).0 - look.around);
    }
    if look.is_fixed && look.has_percent_width && !ignores_percent {
        max = ENDLESS;
    }
    min = min.min(ENDLESS);
    ContentWidths {
        min,
        max: max.min(ENDLESS).max(min),
    }
}

/// All the spacing beside the columns.
fn spacing_of(columns: &[Column], spacing: f32) -> f32 {
    match columns.iter().map(|c| c.count).sum::<usize>() {
        0 => 0.0,
        n => spacing * (n + 1) as f32,
    }
}

/// How much height the captions take, once they are laid out.
pub(crate) fn captions_height(tree: &BoxTree, id: BoxId) -> f32 {
    let of = |c: &BoxId| tree.get(*c).dimensions.margin_box().height;
    captions(tree, id).iter().map(of).sum()
}

fn captions(tree: &BoxTree, id: BoxId) -> Vec<BoxId> {
    let is_caption = |c: &BoxId| tree.get(*c).part == Some(TablePart::Caption);
    let children = tree.get(id).children.iter();
    children.copied().filter(is_caption).collect()
}

/// Where columns start, each after the spacing before it, and where one after the last would.
/// Each is `(size, how many spacings follow it)`.
fn offsets(tracks: impl Iterator<Item = (f32, usize)>, spacing: f32) -> Vec<f32> {
    // The sum of many can be more than an `f32` has in 1/64 px.
    let mut at = f64::from(spacing);
    let mut out = vec![spacing];
    for (size, count) in tracks {
        at += f64::from(size) + f64::from(spacing) * count as f64;
        out.push(at as f32);
    }
    out
}

/// Lay out the table `id`, whose content x, y and width are set. `limits` are those of the height
/// of its grid, or with `true` of that and the captions, as a flex container gives it one. The
/// height of the content has the captions in it, which are above the border of the grid: they are
/// where the border of the box starts, and all of the grid is as much lower.
pub(crate) fn layout_table<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    (limits, with_captions): (Limits, bool),
    pass: Pass,
    cx: &Cx<M>,
) -> Content {
    let look = look_of(tree, id, cx);
    let grid = Grid::of(tree, id, cx);
    let columns = columns_of(tree, &grid, &look, cx);
    let captions = place_captions(tree, id, pass, cx);
    let content = tree.get(id).dimensions.content;
    let spacing = if columns.iter().any(|c| c.count > 0) {
        look.spacing
    } else {
        [0.0; 2]
    };
    let room = content.width - spacing_of(&columns, spacing[0]);
    let widths = shares(&columns, room, look.is_fixed);
    let tracks = widths.iter().zip(&columns).map(|(w, c)| (*w, c.count));
    let mut layout = Layout {
        x: offsets(tracks, spacing[0]),
        y: Vec::new(),
        spacing,
        width: content.width,
        has_height: look.has_height,
        slots: Vec::with_capacity(grid.cells.len()),
        rows: Vec::new(),
    };
    layout.measure(tree, &grid, cx);
    let mut sections = layout.rows_and_sections(tree, &grid, cx);
    let least = limits.size.unwrap_or(limits.min);
    let least = if with_captions {
        (least - captions).max(0.0)
    } else {
        least
    };
    let end = grow_sections(&mut layout.rows, &mut sections, least, spacing[1]);
    let mut bottom = 0.0;
    for r in &layout.rows {
        let top = bottom + f64::from(spacing[1] + r.gap);
        layout.y.push(top as f32);
        bottom = top + f64::from(r.height);
    }
    if !sections.is_empty() {
        bottom += f64::from(spacing[1]);
    }
    bottom += f64::from(end);
    let first = layout.first_baseline(&grid);
    if pass == Pass::Place {
        let at = (content.x, content.y + captions);
        layout.place(tree, &grid, at, cx);
        let offsets = layout.group_offsets(tree, &grid, cx);
        if let Some(borders) = &mut tree.get_mut(id).borders {
            layout.place_lines(&mut borders.lines, captions, bottom as f32);
            move_lines(&mut borders.lines, &offsets);
        }
    }
    let height = captions + (bottom as f32).max(least);
    let first = first.map(|b| captions + b);
    // A block around a table does not take its last baseline from it, but a line around an inline
    // one has the first one of that.
    let last = first.filter(|_| tree.get(id).is_inline_level());
    Content {
        height,
        first,
        last,
    }
}

/// Lay out the captions, each below the one before, from the top of the box on and as wide as its
/// border box. Returns how much height they take.
fn place_captions<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, pass: Pass, cx: &Cx<M>) -> f32 {
    let around = tree.get(id).dimensions.border_box();
    let mut cb = Dimensions::default();
    cb.content = Rect {
        height: 0.0,
        ..around
    };
    for c in captions(tree, id) {
        let given = Given {
            pass,
            ..Given::default()
        };
        layout_block(tree, c, cb, given, &mut FloatContext::default(), cx);
        cb.content.height += tree.get(c).dimensions.margin_box().height;
        if pass == Pass::Place {
            move_relative(tree, c, around.width, None, cx.styled);
        }
    }
    cb.content.height
}

/// A cell at its width.
struct Slot {
    /// What is around its content: across, above, below.
    around: [f32; 3],
    /// The height of its border box.
    height: f32,
    /// Its baseline from the top of the border box, and from there to the bottom edge that it would
    /// have without a height of its own.
    above: f32,
    below: f32,
    align: Align,
    /// It has a height in px of its own.
    has_height: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Align {
    Baseline,
    Top,
    Middle,
    Bottom,
}

struct Layout {
    /// Where the columns start in the content box, with one more at the end.
    x: Vec<f32>,
    /// Where the rows do.
    y: Vec<f32>,
    spacing: [f32; 2],
    /// Of the content box: what percentages in cells are of.
    width: f32,
    /// The table has a height of its own.
    has_height: bool,
    /// By the index of the cell in the grid.
    slots: Vec<Slot>,
    rows: Vec<Row>,
}

impl Layout {
    /// The width of a cell's border box.
    fn width_of(&self, c: &Cell) -> f32 {
        self.x[c.columns.end] - self.x[c.columns.start] - self.spacing[0]
    }

    /// From the top of the first of `rows` to the bottom of the last one.
    fn height_of(&self, rows: &Range<usize>) -> f32 {
        match rows.is_empty() {
            true => 0.0,
            false => self.y[rows.end - 1] + self.rows[rows.end - 1].height - self.y[rows.start],
        }
    }

    /// Lay out each cell at its width for its height and baseline. Percentages of its height are
    /// `auto` here, but for those of images.
    fn measure<M: TextMeasurer>(&mut self, tree: &mut BoxTree, grid: &Grid, cx: &Cx<M>) {
        let mut cb = Dimensions::default();
        cb.content.width = self.width;
        for c in &grid.cells {
            let (mut slot, own, for_images) = slot_of(tree, c.id, self.width, cx);
            let given = Given {
                pass: Pass::Measure,
                width: Some((self.width_of(c) - slot.around[0]).max(0.0)),
                ..Given::default()
            };
            if own.is_some() {
                tell_images(tree, c.id, for_images);
            }
            let laid = layout_block(tree, c.id, cb, given, &mut FloatContext::default(), cx);
            let height = tree.get(c.id).dimensions.content.height;
            let [_, above, below] = slot.around;
            slot.height = above + height.max(own.unwrap_or(0.0)) + below;
            slot.above = laid.first.unwrap_or(above + height);
            slot.below = above + height + below - slot.above;
            self.slots.push(slot);
        }
    }

    /// The heights of the rows but for that of the table, and the sections they are in.
    fn rows_and_sections<M: TextMeasurer>(
        &mut self,
        tree: &BoxTree,
        grid: &Grid,
        cx: &Cx<M>,
    ) -> Vec<Section> {
        self.rows = grid.rows.iter().map(|r| Row::of(tree, *r, cx)).collect();
        let mut below = vec![0.0f32; self.rows.len()];
        for (c, slot) in grid.cells.iter().zip(&self.slots) {
            let row = &mut self.rows[c.rows.start];
            if slot.align == Align::Baseline {
                row.above = row.above.max(slot.above);
            }
            if c.rows.len() > 1 {
                row.starts_span = true;
                continue;
            }
            row.take_cell(tree, c.id, cx);
            row.height = row.height.max(slot.height);
            if slot.align == Align::Baseline {
                let under = &mut below[c.rows.start];
                *under = under.max(slot.below);
            }
        }
        for (row, below) in self.rows.iter_mut().zip(below) {
            row.height = row.height.max(row.above + below);
        }
        let mut spans: Vec<(Range<usize>, f32)> = Vec::new();
        for (c, slot) in grid.cells.iter().zip(&self.slots) {
            if c.rows.len() > 1 {
                spans.push((c.rows.clone(), slot.height));
            }
        }
        grow_spanned(&mut self.rows, spans, self.spacing[1]);
        let sections = grid.sections.iter();
        sections
            .map(|s| Section::of(tree, s, &mut self.rows, self.spacing[1], cx))
            .collect()
    }

    /// The baseline of the first row, from the top of the content box: that of the cells that are
    /// aligned to it, else the lowest bottom edge of the content of a cell.
    fn first_baseline(&self, grid: &Grid) -> Option<f32> {
        let row = self.rows.first()?;
        let cells = grid.cells.iter().zip(&self.slots);
        let mut first = cells.take_while(|(c, _)| c.rows.start == 0);
        let baseline = if first.clone().any(|(_, s)| s.align == Align::Baseline) {
            row.above
        } else {
            let single = first.by_ref().filter(|(c, _)| c.rows.len() == 1);
            single.fold(0.0, |b, (_, s)| (row.height - s.around[2]).max(b))
        };
        Some(self.y[0] + baseline)
    }

    /// Put all in its place, for a grid whose top left is `at`.
    fn place<M: TextMeasurer>(&self, tree: &mut BoxTree, grid: &Grid, at: (f32, f32), cx: &Cx<M>) {
        // The baselines again, as those of cells with percentages in them can be other ones here.
        let mut baselines = vec![0.0f32; self.rows.len()];
        let mut firsts = Vec::with_capacity(grid.cells.len());
        for (c, slot) in grid.cells.iter().zip(&self.slots) {
            let height = self.height_of(&c.rows);
            let [across, above, below] = slot.around;
            let inside = (height - above - below).max(0.0);
            // A cell without a height that its row does not stretch stays as it was measured.
            let is_known = slot.has_height || self.has_height && height != slot.height;
            let cb = Dimensions {
                content: Rect {
                    x: at.0 + self.x[c.columns.start],
                    y: at.1 + self.y[c.rows.start],
                    width: self.width,
                    height: 0.0,
                },
                ..Dimensions::default()
            };
            let given = Given {
                width: Some((self.width_of(c) - across).max(0.0)),
                basis: Some(inside).filter(|_| is_known),
                ..Given::default()
            };
            let laid = layout_block(tree, c.id, cb, given, &mut FloatContext::default(), cx);
            let content = tree.get(c.id).dimensions.content.height;
            let first = laid.first.unwrap_or(above + content);
            firsts.push(first);
            if slot.align == Align::Baseline {
                let baseline = &mut baselines[c.rows.start];
                *baseline = baseline.max(first);
            }
            let d = &mut tree.get_mut(c.id).dimensions;
            // What is left goes above the content, below.
            d.content.height = inside - content;
            // A column of a fixed layout can be narrower than the padding.
            d.padding.right += (self.width_of(c) - across).min(0.0);
        }
        for ((c, slot), first) in grid.cells.iter().zip(&self.slots).zip(firsts) {
            let spare = tree.get(c.id).dimensions.content.height;
            let down = match slot.align {
                Align::Top => 0.0,
                Align::Middle => cut(spare / 2.0),
                Align::Bottom => spare,
                Align::Baseline => baselines[c.rows.start] - first,
            };
            align_content(tree, c.id, down.max(0.0));
            let inside = self.height_of(&c.rows) - slot.around[1] - slot.around[2];
            tree.get_mut(c.id).dimensions.content.height = inside.max(0.0);
        }
        let left = at.0 + self.spacing[0];
        let width = (self.width - 2.0 * self.spacing[0]).max(0.0);
        let mut put = |id: BoxId, rows: Range<usize>| {
            let content = Rect {
                x: left,
                // shortcut: a group without rows has no height and is at the top; that shows
                // nothing but a shadow.
                y: at.1
                    + self
                        .y
                        .get(rows.start)
                        .filter(|_| !rows.is_empty())
                        .unwrap_or(&0.0),
                width,
                height: self.height_of(&rows),
            };
            tree.get_mut(id).dimensions = Dimensions {
                content,
                ..Dimensions::default()
            };
        };
        for (i, row) in grid.rows.iter().enumerate() {
            put(*row, i..i + 1);
        }
        for s in &grid.sections {
            if let Some(group) = s.group {
                put(group, s.rows.clone());
            }
        }
        // Each with all that is in it.
        let cells = grid.cells.iter().map(|c| c.id);
        let groups = grid.sections.iter().filter_map(|s| s.group);
        for part in cells.chain(grid.rows.iter().copied()).chain(groups) {
            move_relative(tree, part, self.width, None, cx.styled);
        }
    }
}

impl Layout {
    /// The rows of each group that `position: relative` moves, and how far.
    fn group_offsets<M: TextMeasurer>(
        &self,
        tree: &BoxTree,
        grid: &Grid,
        cx: &Cx<M>,
    ) -> Vec<(Range<usize>, (f32, f32))> {
        let mut out = Vec::new();
        for s in &grid.sections {
            let style = s.group.and_then(|g| own_style(tree, g, cx));
            let offset = style.map_or((0.0, 0.0), |s| relative_offset(s, self.width, None));
            if offset != (0.0, 0.0) {
                out.push((s.rows.clone(), offset));
            }
        }
        out
    }

    /// Put the lines of joined borders between the rows, which end at `bottom`, and the columns.
    fn place_lines(&self, lines: &mut [Line], captions: f32, bottom: f32) {
        let x = |c: usize| self.x[c];
        let y = |r: usize| self.y.get(r).copied().unwrap_or(bottom);
        for l in lines {
            let [r, c] = l.at.map(|i| i as usize);
            l.rect.x += x(c);
            l.rect.y += y(r) + captions;
            match l.is_down {
                true => l.rect.height += y(r + 1) - y(r),
                false => l.rect.width += x(c + 1) - x(c),
            }
        }
    }
}

/// Move the lines with the groups they belong to: one between two groups is of the first of them, as
/// in Chrome.
fn move_lines(lines: &mut [Line], offsets: &[(Range<usize>, (f32, f32))]) {
    if offsets.is_empty() {
        return;
    }
    for l in lines {
        let r = l.at[0] as usize;
        let row = if l.is_down { r } else { r.saturating_sub(1) };
        // They are in the order of their rows.
        let i = offsets.partition_point(|(rows, _)| rows.end <= row);
        if let Some((_, (dx, dy))) = offsets.get(i).filter(|(rows, _)| rows.contains(&row)) {
            l.rect.x += dx;
            l.rect.y += dy;
        }
    }
}

/// Set `Memo::cell_height` of the images that are directly in a cell.
fn tell_images(tree: &mut BoxTree, cell: BoxId, height: Option<f32>) {
    let mut todo = vec![cell];
    while let Some(id) = todo.pop() {
        for c in tree.get(id).children.clone() {
            match tree.get(c).kind {
                BoxKind::Image => tree.memo[c.index()].cell_height = height,
                BoxKind::InlineBox | BoxKind::AnonymousBlock => todo.push(c),
                _ => {}
            }
        }
    }
}

/// What the style of a cell says, the height it has of its own, and that for the images in it.
fn slot_of<M: TextMeasurer>(
    tree: &BoxTree,
    id: BoxId,
    cb_width: f32,
    cx: &Cx<M>,
) -> (Slot, Option<f32>, Option<f32>) {
    let b = tree.get(id);
    let style = style_of(cx.styled, b.style);
    let d = b.edges(&style, cb_width);
    let (above, below) = (
        d.border.top + d.padding.top,
        d.padding.bottom + d.border.bottom,
    );
    let for_images = height_limits(&style, None, above + below).size;
    let mut own = for_images;
    if cx.doc.mode == Mode::Quirks && style.box_sizing == BoxSizing::ContentBox {
        // As with `border-box`, but not for images (as in Chrome).
        own = own.map(|h| (h - above - below).max(0.0));
    }
    let align = match style.vertical_align {
        VerticalAlign::Top => Align::Top,
        VerticalAlign::Middle => Align::Middle,
        VerticalAlign::Bottom => Align::Bottom,
        _ => Align::Baseline,
    };
    let slot = Slot {
        around: [d.border_box().width, above, below],
        height: 0.0,
        above: 0.0,
        below: 0.0,
        align,
        has_height: own.is_some(),
    };
    (slot, own, for_images)
}
