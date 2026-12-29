// Ported from starfish-rs crates/layout/src/table.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The widths of the columns of a table (CSS Tables 3 §4). How the parts are cut to 1/64 px, and
//! who gets what is left then, was measured in Chrome.

use starfish_dom::{Mode, NodeId};
use starfish_style::{BoxSizing, Length};

use super::grid::{Col, Grid};
use super::{ENDLESS, Look};
use crate::Cx;
use crate::boxtree::{BoxId, BoxTree, style_of};
use crate::intrinsic::content_widths;
use crate::measure::TextMeasurer;
use crate::sizes::{Limits, cut, height_limits, width_limits};

/// What the cells and the `<col>` of the columns of a track ask for, all together, as widths of
/// border boxes.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Column {
    /// How many columns these are, one like the other. 0 where no cell starts and no `<col>` asks
    /// for anything: such columns have no width and no spacing.
    pub(super) count: usize,
    min: f32,
    max: f32,
    percent: Option<f32>,
    /// `max` is a width that was asked for.
    is_fixed: bool,
    /// `percent` was more than the columns before it have left.
    is_cut: bool,
    /// In a fixed layout: what comes on top of `percent`.
    around: f32,
}

impl Column {
    fn n(&self) -> f32 {
        self.count as f32
    }

    /// The width of columns with a percentage of `width`.
    fn part_of(&self, percent: f32, width: f32) -> f32 {
        let n = self.n().max(1.0);
        (cut(width * (percent / n) / 100.0) * n).max(self.min)
    }

    /// Take in a cell in this column alone.
    fn add(&mut self, cell: &Ask) {
        self.max = match (self.is_fixed, cell.is_fixed) {
            // What a cell without a width would like does not count beside one with a width.
            (true, false) => self.max.max(cell.min),
            (false, true) => cell.max.max(self.min),
            _ => self.max.max(cell.max),
        };
        self.min = self.min.max(cell.min);
        self.is_fixed |= cell.is_fixed;
        self.percent = match (self.percent, cell.percent) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
    }
}

/// What a cell asks for.
struct Ask {
    min: f32,
    max: f32,
    percent: Option<f32>,
    is_fixed: bool,
    around: f32,
}

/// What the style of a cell asks for: without its content that is `min` 0, and `max` 0 if it has no
/// width. Also its limits, and its height if that is known.
struct Own {
    ask: Ask,
    least: f32,
    most: f32,
    height: Option<f32>,
    /// The horizontal border and padding.
    pb: f32,
}

// Apart from what nests: a style takes a lot of stack.
fn own_of<M: TextMeasurer>(tree: &BoxTree, id: BoxId, cx: &Cx<M>) -> Own {
    let b = tree.get(id);
    let style = style_of(cx.styled, b.style);
    let d = b.edges(&style, 0.0).border_box();
    let limits = width_limits(&style, None, d.width);
    let percent = match style.width {
        Length::Percent(p) => Some(p),
        _ => None,
    };
    let size = limits.size.map(|w| limits.clamp(w) + d.width);
    Own {
        ask: Ask {
            min: 0.0,
            max: size.unwrap_or(0.0).min(ENDLESS),
            percent,
            is_fixed: size.is_some(),
            around: match style.box_sizing {
                BoxSizing::ContentBox => d.width,
                BoxSizing::BorderBox => 0.0,
            },
        },
        least: limits.min + d.width,
        most: limits.max + d.width,
        height: height_limits(&style, None, d.height).size,
        pb: d.width,
    }
}

fn ask_of<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, cx: &Cx<M>) -> Ask {
    let own = own_of(tree, id, cx);
    let content = content_widths(tree, id, own.height, cx);
    let mut ask = own.ask;
    if !ask.is_fixed {
        ask.max = (content.max + own.pb).min(own.most).min(ENDLESS);
    }
    ask.min = (content.min + own.pb)
        .min(own.most)
        .max(own.least)
        .min(ENDLESS);
    let node = tree.get(id).style.node();
    let is_quirks = cx.doc.mode == Mode::Quirks;
    if ask.is_fixed && is_quirks && cx.doc.get_attribute(node, "nowrap").is_some() {
        ask.min = ask.min.max(ask.max);
    }
    ask.max = ask.max.max(ask.min);
    ask
}

/// The tracks of the grid as columns.
pub(super) fn columns_of<M: TextMeasurer>(
    tree: &mut BoxTree,
    grid: &Grid,
    look: &Look,
    cx: &Cx<M>,
) -> Vec<Column> {
    let mut columns = vec![Column::default(); grid.tracks.len()];
    for col in &grid.cols {
        let own = col_style(col, cx);
        for (column, tracks) in columns[col.columns.clone()]
            .iter_mut()
            .zip(&grid.tracks[col.columns.clone()])
        {
            *column = own;
            if own.is_fixed || own.percent.is_some() {
                let n = *tracks as f32;
                *column = Column {
                    count: *tracks,
                    min: own.min * n,
                    max: own.max * n,
                    percent: own.percent.map(|p| p * n),
                    ..own
                };
            }
        }
    }
    if look.is_fixed {
        for (column, tracks) in columns.iter_mut().zip(&grid.tracks) {
            column.count = *tracks;
        }
        for c in grid.cells.iter().take_while(|c| c.rows.start == 0) {
            let own = own_of(tree, c.id, cx);
            ask_all(&mut columns[c.columns.clone()], &own.ask, look.spacing[0]);
        }
        return columns;
    }
    // Those over more columns go by what the others have made of these.
    let mut wide = Vec::new();
    for (i, c) in grid.cells.iter().enumerate() {
        if c.columns.len() == 1 && grid.tracks[c.columns.start] == 1 {
            let ask = ask_of(tree, c.id, cx);
            let column = &mut columns[c.columns.start];
            column.count = 1;
            column.add(&ask);
        } else {
            let first = &mut columns[c.columns.start];
            first.count = first.count.max(1);
            wide.push((
                grid.tracks[c.columns.clone()].iter().sum::<usize>(),
                c.columns.start,
                i,
            ));
        }
    }
    // A `<col>` with only a minimum needs a cell to be there.
    for c in columns.iter_mut().filter(|c| c.count == 0) {
        *c = Column::default();
    }
    wide.sort();
    for (_, _, i) in wide {
        let c = &grid.cells[i];
        let ask = ask_of(tree, c.id, cx);
        spread(&mut columns[c.columns.clone()], &ask, look.spacing[0]);
    }
    // Percentages over 100 in all do not count.
    let mut left = 100.0f32;
    for c in &mut columns {
        if let Some(p) = &mut c.percent {
            if *p > left {
                *p = left;
                c.is_cut = true;
            }
            left -= *p;
        }
    }
    columns
}

/// What a `<col>` asks for its columns; without a width of its own that is the one of its group.
fn col_style<M: TextMeasurer>(col: &Col, cx: &Cx<M>) -> Column {
    let of = |n: NodeId| {
        let style = cx.styled.get(n);
        style.map(|s| (s.width, width_limits(s, None, 0.0)))
    };
    let has_width = |found: &(Length, Limits)| found.0 != Length::Auto;
    let own = of(col.node).filter(has_width);
    let found = own.or_else(|| col.group.and_then(of).filter(has_width));
    let Some((width, limits)) = found.or_else(|| of(col.node)) else {
        return Column::default();
    };
    let min = limits.min.min(ENDLESS);
    Column {
        count: 0,
        min,
        max: limits.size.unwrap_or(0.0).min(ENDLESS).max(min),
        percent: match width {
            Length::Percent(p) => Some(p),
            _ => None,
        },
        is_fixed: limits.size.is_some(),
        is_cut: false,
        around: 0.0,
    }
}

/// A fixed layout: a cell of the first row gives its width to its columns, each the same part, but
/// not to those with a `<col>` that has one (CSS 2.1 §17.5.2.1).
fn ask_all(columns: &mut [Column], ask: &Ask, spacing: f32) {
    let n: usize = columns.iter().map(|c| c.count).sum();
    let width = (ask.max - spacing * (n as f32 - 1.0)).max(0.0);
    let each = cut(width / n as f32);
    let mut left = width;
    let last = columns.len() - 1;
    for (i, c) in columns.iter_mut().enumerate() {
        let rest = left;
        left -= each * c.n();
        // Of two percentages the larger one counts, but not that of a cell over more columns.
        let is_less = |own: f32| n == 1 && ask.percent.is_some_and(|p| p > own);
        if c.is_fixed || c.percent.is_some_and(|own| !is_less(own)) {
            continue;
        }
        if let Some(p) = ask.percent {
            c.percent = Some(p / n as f32 * c.n());
            c.around = if n == 1 { ask.around } else { 0.0 };
        } else if ask.is_fixed {
            c.max = if i == last { rest } else { each * c.n() };
            c.is_fixed = true;
        }
    }
}

/// Make room for a cell over several columns.
fn spread(columns: &mut [Column], cell: &Ask, spacing: f32) {
    let n: usize = columns.iter().map(|c| c.count).sum();
    let inner = spacing * (n as f32 - 1.0);
    let (min, max) = ((cell.min - inner).max(0.0), (cell.max - inner).max(0.0));
    if let Some(p) = cell.percent {
        spread_percent(columns, p);
    }
    let sum = |of: fn(&Column) -> f32| columns.iter().map(of).sum::<f32>();
    let no_percent = columns.iter().all(|c| c.percent.is_none());
    if no_percent && min <= sum(|c| c.min) && max <= sum(|c| c.max) {
        return;
    }
    let widths = distribute(columns, min, true);
    for (c, width) in columns.iter_mut().zip(widths) {
        c.min = c.min.max(width);
    }
    let widths = distribute(columns, max, cell.is_fixed);
    for (c, width) in columns.iter_mut().zip(widths) {
        c.max = c.max.max(c.min).max(width);
    }
}

/// Give what is left of the percentage of a cell to its columns without one, by what they ask for.
fn spread_percent(columns: &mut [Column], percent: f32) {
    let given: f32 = columns.iter().filter_map(|c| c.percent).sum();
    let rest = percent - given;
    if rest <= 0.0 {
        return;
    }
    let open = |c: &&mut Column| c.percent.is_none() && c.count > 0;
    let (mut n, mut sum) = (0.0, 0.0);
    for c in columns.iter_mut().filter(open) {
        n += c.n();
        sum += c.max;
    }
    for c in columns.iter_mut().filter(open) {
        c.percent = Some(if sum > 0.0 {
            rest * c.max / sum
        } else {
            rest / n * c.n()
        });
    }
}

/// The least width of all columns.
pub(super) fn least(columns: &[Column], is_fixed: bool) -> f32 {
    // In a fixed layout `max` is 0 for a percentage, or the minimum of a `<col>`.
    let of = |c: &Column| if is_fixed { c.max } else { c.min };
    columns.iter().map(of).sum()
}

/// The width of all columns that gives each what it asks for.
pub(super) fn preferred(columns: &[Column], ignores_percent: bool) -> f32 {
    let mut sum = 0.0f32;
    let (mut others, mut percents) = (0.0f32, 0.0f32);
    // So wide that each percentage is as much as its column asks for.
    let mut widest = 0.0f32;
    for c in columns {
        sum += c.max;
        match c.percent {
            None => others += c.max,
            Some(p) => {
                percents += p;
                if p > 0.0 {
                    widest = widest.max(cut(100.0 / p * c.max));
                } else if c.is_cut && c.max > 0.0 {
                    widest = ENDLESS;
                }
            }
        }
    }
    if ignores_percent {
        return sum;
    }
    if others > 0.0 {
        // And that what they leave is as much as the others ask for.
        widest = widest.max(if percents >= 100.0 {
            ENDLESS
        } else {
            cut(100.0 / (100.0 - percents) * others)
        });
    }
    sum.max(widest)
}

/// The width of each track, for all columns to take `width`.
pub(super) fn shares(columns: &[Column], width: f32, is_fixed: bool) -> Vec<f32> {
    if is_fixed {
        fixed_shares(columns, width)
    } else {
        distribute(columns, width, true)
    }
}

/// `share` of `whole`, where all shares are `all`.
fn part(whole: f32, share: f32, all: f32) -> f32 {
    let part = f64::from(whole) * f64::from(share) / f64::from(all);
    ((part * 64.0).trunc() / 64.0) as f32
}

/// Give the columns that `share` names what there is of `spare`, by their shares, and what is left
/// over of that to the last one.
fn add_spare(
    columns: &[Column],
    sizes: &mut [f32],
    spare: f32,
    share: impl Fn(&Column) -> Option<f32>,
) {
    let (mut all, mut n) = (0.0f32, 0.0f32);
    let mut last = None;
    for (i, c) in columns.iter().enumerate().filter(|(_, c)| c.count > 0) {
        if let Some(s) = share(c) {
            all += s;
            n += c.n();
            last = Some(i);
        }
    }
    let Some(last) = last else { return };
    let mut left = spare;
    for (c, size) in columns
        .iter()
        .zip(sizes.iter_mut())
        .filter(|(c, _)| c.count > 0)
    {
        if let Some(s) = share(c) {
            let each = if all > 0.0 {
                part(spare, s / c.n(), all)
            } else {
                cut(spare / n)
            };
            let more = each * c.n();
            *size += more;
            left -= more;
        }
    }
    sizes[last] += left;
}

/// Share `width` out (CSS Tables 3 §4.3): it is between two of these widths of all columns, or over
/// the last one. The least ones; percentages; widths that were asked for; all that they ask for.
/// `grows_fixed`: whether columns with a width get what is left over when there are no others.
fn distribute(columns: &[Column], width: f32, grows_fixed: bool) -> Vec<f32> {
    #[derive(PartialEq)]
    enum Kind {
        Percent,
        Fixed,
        Auto,
    }
    let kind = |c: &Column| match c.percent {
        Some(_) => Kind::Percent,
        None if c.is_fixed => Kind::Fixed,
        None => Kind::Auto,
    };
    let guess = |c: &Column, i: usize| match (c.percent, kind(c)) {
        (Some(p), _) if i >= 1 => c.part_of(p, width),
        (_, Kind::Fixed) if i >= 2 => c.max,
        (_, Kind::Auto) if i >= 3 => c.max,
        _ => c.min,
    };
    let sum = |i: usize| columns.iter().map(|c| guess(c, i)).sum::<f32>();
    let sizes = |i: usize| columns.iter().map(|c| guess(c, i)).collect::<Vec<f32>>();
    let mut below = sum(0);
    if width <= below {
        return sizes(0);
    }
    for i in 1..4 {
        let above = sum(i);
        if width <= above {
            let mut out = sizes(i - 1);
            let grows = [Kind::Percent, Kind::Fixed, Kind::Auto]
                .into_iter()
                .nth(i - 1);
            add_spare(columns, &mut out, width - below, |c| {
                let grows = grows.as_ref() == Some(&kind(c));
                grows.then(|| guess(c, i) - guess(c, i - 1))
            });
            return out;
        }
        below = above;
    }
    let mut out = sizes(3);
    let has = |k: Kind| columns.iter().any(|c| c.count > 0 && kind(c) == k);
    let spare = width - below;
    if has(Kind::Auto) {
        add_spare(columns, &mut out, spare, |c| {
            (kind(c) == Kind::Auto).then_some(c.max)
        });
    } else if has(Kind::Fixed) && grows_fixed {
        add_spare(columns, &mut out, spare, |c| {
            (kind(c) == Kind::Fixed).then_some(c.max)
        });
    } else {
        add_spare(columns, &mut out, spare, |c| c.percent);
    }
    out
}

/// A fixed layout: columns without a width share what the others leave. If there are none, the
/// others grow, those with a percentage only if there are no others. These shrink, too, when all
/// together take more than there is: first to 100 % in all, and then by what they take.
fn fixed_shares(columns: &[Column], width: f32) -> Vec<f32> {
    let sum: f32 = columns.iter().filter_map(|c| c.percent).sum();
    let by = 100.0 / sum.max(100.0);
    let percent = |c: &Column| c.percent.map(|p| c.part_of(p * by, width) + c.around);
    let is_fixed = |c: &Column| c.percent.is_none() && c.is_fixed;
    let is_open = |c: &Column| c.percent.is_none() && !c.is_fixed;
    let all_percents: f32 = columns.iter().filter_map(&percent).sum();
    let all_fixed: f32 = columns.iter().filter(|c| is_fixed(c)).map(|c| c.max).sum();
    let has_open = columns.iter().any(is_open);
    let has_fixed = columns.iter().any(is_fixed);
    let mut out = vec![0.0; columns.len()];
    // What the columns with a percentage take in all.
    let mut percents = all_percents.min((width - all_fixed).max(0.0));
    if !has_open && !has_fixed {
        percents = width;
    }
    if percents < all_percents {
        for (c, size) in columns.iter().zip(&mut out) {
            *size = percent(c).map_or(0.0, |w| part(percents, w, all_percents));
        }
        // What cutting left over is for those without a width, or else for the last of these.
        let rest = percents - out.iter().sum::<f32>();
        if has_open {
            percents -= rest;
        } else {
            let last = columns.iter().rposition(|c| c.percent.is_some());
            last.into_iter().for_each(|i| out[i] += rest);
        }
    } else if all_percents > 0.0 {
        add_spare(columns, &mut out, percents, &percent);
    }
    let left = (width - percents).max(0.0);
    if has_open {
        for (c, size) in columns.iter().zip(&mut out).filter(|(c, _)| is_fixed(c)) {
            *size = c.max;
        }
        let open = |c: &Column| is_open(c).then_some(0.0);
        add_spare(columns, &mut out, (left - all_fixed).max(0.0), open);
    } else {
        let shares = |c: &Column| is_fixed(c).then_some(c.max);
        add_spare(columns, &mut out, left.max(all_fixed), shares);
    }
    out
}
