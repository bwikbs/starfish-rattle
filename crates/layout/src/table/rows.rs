// Ported from starfish-rs crates/layout/src/table.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The heights of the rows of a table. CSS leaves open who gets the height that is left over (CSS
//! 2.1 §17.5.3), so that is as measured in Chrome.

use std::ops::Range;

use starfish_style::Length;

use super::grid::Rows;
use crate::Cx;
use crate::boxtree::{BoxId, BoxTree, style_of};
use crate::measure::TextMeasurer;
use crate::sizes::{cut, resolve};

/// How many rows the cells over several rows may look at to grow them, all together. Then the rows
/// stay as they are.
// shortcut: such a cell goes over the rows below then; share out by ranges of rows when a page has
// that many.
const MAX_WORK: usize = 20_000_000;

pub(super) struct Row {
    pub(super) height: f32,
    /// The height of the groups without rows that are right above it.
    pub(super) gap: f32,
    /// Its baseline from its top.
    pub(super) above: f32,
    percent: Option<f32>,
    /// It has a height, or a cell in it alone has.
    is_fixed: bool,
    /// A cell that goes further down starts here.
    pub(super) starts_span: bool,
}

/// A height as `(px, percentage)`.
fn height_of<M: TextMeasurer>(tree: &BoxTree, id: BoxId, cx: &Cx<M>) -> (Option<f32>, Option<f32>) {
    match style_of(cx.styled, tree.get(id).style).height {
        Length::Percent(p) => (None, Some(p)),
        height if height.has_percent() => (None, None),
        height => (resolve(height, 0.0), None),
    }
}

impl Row {
    pub(super) fn of<M: TextMeasurer>(tree: &BoxTree, id: BoxId, cx: &Cx<M>) -> Row {
        let (px, percent) = height_of(tree, id, cx);
        Row {
            height: px.unwrap_or(0.0),
            gap: 0.0,
            above: 0.0,
            percent,
            is_fixed: px.is_some() || percent.is_some(),
            starts_span: false,
        }
    }

    /// Take in the `height` of a cell in this row alone.
    pub(super) fn take_cell<M: TextMeasurer>(&mut self, tree: &BoxTree, id: BoxId, cx: &Cx<M>) {
        let (px, percent) = height_of(tree, id, cx);
        self.is_fixed |= px.is_some() || percent.is_some();
        if let Some(p) = percent {
            self.percent = Some(self.percent.map_or(p, |own| own.max(p)));
        }
    }
}

/// Rows that belong together, and their height with the spacing between them.
pub(super) struct Section {
    rows: Range<usize>,
    height: f32,
    percent: Option<f32>,
    is_fixed: bool,
    is_body: bool,
}

impl Section {
    /// Its rows grow to the height it has of its own.
    pub(super) fn of<M: TextMeasurer>(
        tree: &BoxTree,
        section: &Rows,
        rows: &mut [Row],
        spacing: f32,
        cx: &Cx<M>,
    ) -> Section {
        let (px, percent) = section
            .group
            .map_or((None, None), |g| height_of(tree, g, cx));
        let mut made = Section {
            rows: section.rows.clone(),
            height: 0.0,
            percent,
            is_fixed: px.is_some() || percent.is_some(),
            is_body: section.is_body,
        };
        let own = &mut rows[section.rows.clone()];
        // Percentages over 100 in all do not count.
        let mut left = 100.0f32;
        for p in own.iter_mut().filter_map(|r| r.percent.as_mut()) {
            *p = p.min(left);
            left -= *p;
        }
        made.height = extent(own, spacing);
        if own.is_empty() {
            made.height = px.unwrap_or(0.0);
        } else if let Some(px) = px.filter(|px| *px > made.height) {
            grow(own, px, spacing, Some(px), false);
            made.height = px;
        }
        made
    }
}

fn extent(rows: &[Row], spacing: f32) -> f32 {
    let sum: f64 = rows.iter().map(|r| f64::from(r.height)).sum();
    sum as f32 + spacing * rows.len().saturating_sub(1) as f32
}

/// Give `spare` to `members` by their shares, equally if these are all 0, and what is left over to
/// the last one.
fn give(
    members: &[usize],
    spare: f32,
    share: impl Fn(usize) -> f32,
    mut to: impl FnMut(usize, f32),
) {
    let all: f64 = members.iter().map(|i| f64::from(share(*i))).sum();
    let mut left = spare;
    for i in members {
        let part = if all > 0.0 {
            f64::from(spare) * f64::from(share(*i)) / all
        } else {
            f64::from(spare) / members.len() as f64
        };
        let part = cut(part as f32);
        to(*i, part);
        left -= part;
    }
    if let Some(last) = members.last() {
        to(*last, left);
    }
}

fn some(rows: &[Row], is: impl Fn(&Row) -> bool) -> Vec<usize> {
    (0..rows.len()).filter(|i| is(&rows[*i])).collect()
}

/// Make `rows` as high as `height`, with the spacing between them. Percentages are of `basis`.
/// `for_span`: for a cell over them.
fn grow(rows: &mut [Row], height: f32, spacing: f32, basis: Option<f32>, for_span: bool) {
    let mut spare = height - extent(rows, spacing);
    if spare <= 0.0 {
        return;
    }
    let missing = |r: &Row| {
        let whole = r
            .percent
            .zip(basis)
            .map(|(p, basis)| cut(basis * p / 100.0));
        (whole.unwrap_or(0.0) - r.height).max(0.0)
    };
    let short = some(rows, |r| missing(r) > 0.0);
    if !short.is_empty() {
        let miss: Vec<f32> = rows.iter().map(missing).collect();
        let given = spare.min(short.iter().map(|i| miss[*i]).sum());
        give(&short, given, |i| miss[i], |i, more| rows[i].height += more);
        spare -= given;
        if spare <= 0.0 {
            return;
        }
    }
    let heights: Vec<f32> = rows.iter().map(|r| r.height).collect();
    if for_span {
        // Those that other cells grow, too.
        let mut starts = some(rows, |r| r.starts_span);
        starts.retain(|i| *i > 0);
        if !starts.is_empty() {
            return give(&starts, spare, |_| 0.0, |i, more| rows[i].height += more);
        }
    }
    // A percentage is of nothing for a span, and then a height in px of the row does not count
    // either (as in Chrome).
    let is_fixed = |r: &Row| r.is_fixed && !(for_span && r.percent.is_some());
    let open = some(rows, |r| r.height > 0.0 && !is_fixed(r));
    if !open.is_empty() {
        return give(
            &open,
            spare,
            |i| heights[i],
            |i, more| rows[i].height += more,
        );
    }
    let empty = some(rows, |r| r.height == 0.0);
    if for_span {
        if empty.len() == rows.len() {
            return rows[empty.len() - 1].height += spare;
        }
    } else if !empty.is_empty() {
        let mut to = some(rows, |r| r.height == 0.0 && !r.is_fixed);
        if to.is_empty() {
            to = empty;
        }
        return give(&to, spare, |_| 0.0, |i, more| rows[i].height += more);
    }
    let filled = some(rows, |r| r.height > 0.0);
    give(
        &filled,
        spare,
        |i| heights[i],
        |i, more| rows[i].height += more,
    );
}

/// Grow the rows for the cells over several of them, each with its rows and its height.
pub(super) fn grow_spanned(rows: &mut [Row], mut spans: Vec<(Range<usize>, f32)>, spacing: f32) {
    if spans.is_empty() {
        return;
    }
    // From the top down, but one that is beside a part of another before that.
    spans.sort_by_key(|(r, _)| (r.end, usize::MAX - r.start));
    // How high all rows above each one are, to tell at once which cells have room.
    let mut tops = tops_of(rows);
    let mut work = 0;
    for (span, height) in spans {
        let inner =
            tops[span.end] - tops[span.start] + f64::from(spacing) * (span.len() - 1) as f64;
        if f64::from(height) <= inner || work > MAX_WORK {
            continue;
        }
        work += rows.len();
        grow(&mut rows[span], height, spacing, None, true);
        tops = tops_of(rows);
    }
}

fn tops_of(rows: &[Row]) -> Vec<f64> {
    let mut at = 0.0;
    let mut tops = vec![at];
    for r in rows {
        at += f64::from(r.height);
        tops.push(at);
    }
    tops
}

/// Give the rows what `height`, that of the table, leaves over. Returns the height of the groups
/// without rows that are below all rows.
pub(super) fn grow_sections(
    rows: &mut [Row],
    sections: &mut [Section],
    height: f32,
    spacing: f32,
) -> f32 {
    let before: Vec<f32> = sections.iter().map(|s| s.height).collect();
    share_height(sections, height, spacing);
    let mut end = 0.0;
    for (s, before) in sections.iter().zip(before) {
        if s.rows.is_empty() {
            let gap = rows.get_mut(s.rows.start).map(|below| &mut below.gap);
            *gap.unwrap_or(&mut end) += s.height;
        } else if s.height > before {
            grow(
                &mut rows[s.rows.clone()],
                s.height,
                spacing,
                Some(s.height),
                false,
            );
        }
    }
    end
}

/// First to the sections with a percentage, then to the bodies, and of these to those without a
/// height or else those without a percentage.
fn share_height(sections: &mut [Section], height: f32, spacing: f32) {
    // The spacing in the sections is theirs. Groups without rows have some around them for this
    // alone.
    let whole = height - spacing * (sections.len() + 1) as f32;
    let sum: f64 = sections.iter().map(|s| f64::from(s.height)).sum();
    let mut spare = whole - sum as f32;
    if spare <= 0.0 {
        return;
    }
    let missing = |s: &Section| {
        let part = s.percent.map_or(0.0, |p| cut(whole * p / 100.0));
        (part - s.height).max(0.0)
    };
    let miss: Vec<f32> = sections.iter().map(missing).collect();
    let short: Vec<usize> = (0..sections.len()).filter(|i| miss[*i] > 0.0).collect();
    let given = spare.min(miss.iter().sum());
    give(
        &short,
        given,
        |i| miss[i],
        |i, more| sections[i].height += more,
    );
    spare -= given;
    if spare > 0.0 {
        let has_body = sections.iter().any(|s| s.is_body);
        let mut to: Vec<usize> = (0..sections.len())
            .filter(|i| sections[*i].is_body == has_body)
            .collect();
        if to.iter().any(|i| !sections[*i].is_fixed) {
            to.retain(|i| !sections[*i].is_fixed);
        } else if to.iter().any(|i| sections[*i].percent.is_none()) {
            to.retain(|i| sections[*i].percent.is_none());
        }
        let heights: Vec<f32> = sections.iter().map(|s| s.height).collect();
        give(
            &to,
            spare,
            |i| heights[i],
            |i, more| sections[i].height += more,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_that_have_room_take_nothing_of_the_limit() {
        let row = || Row {
            height: 0.0,
            gap: 0.0,
            above: 0.0,
            percent: None,
            is_fixed: false,
            starts_span: false,
        };
        let mut rows: Vec<Row> = (0..2000).map(|_| row()).collect();
        // Only the first of the equal ones has to grow its rows.
        let mut spans = vec![(0..2, 10.0); MAX_WORK / 2000 + 2];
        spans.push((0..3, 50.0));
        grow_spanned(&mut rows, spans, 0.0);
        assert_eq!(extent(&rows[..3], 0.0), 50.0);
    }
}
