// Ported from starfish-rs crates/layout/src/table.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! Which rows and columns each cell of a table is in.

use std::collections::BTreeMap;
use std::ops::Range;

use starfish_dom::{Document, NodeId};
use starfish_style::Display;

use crate::Cx;
use crate::boxtree::{BoxId, BoxStyleRef, BoxTree, TablePart};
use crate::measure::TextMeasurer;

/// The most columns and rows that one cell takes (HTML, "colspan" and "rowspan").
const MAX_COLSPAN: usize = 1000;
const MAX_ROWSPAN: usize = 65534;

pub(super) struct Cell {
    pub(super) id: BoxId,
    pub(super) rows: Range<usize>,
    /// Indices in `Grid::tracks`.
    pub(super) columns: Range<usize>,
}

/// Rows that belong together: a row group, which can be without any, or the rows between two of
/// them.
pub(super) struct Rows {
    pub(super) group: Option<BoxId>,
    pub(super) rows: Range<usize>,
    /// It is neither the header nor the footer.
    pub(super) is_body: bool,
}

/// A `<col>`, or a `<colgroup>` without any.
pub(super) struct Col {
    pub(super) node: NodeId,
    /// Around it, if that is another.
    pub(super) group: Option<NodeId>,
    pub(super) columns: Range<usize>,
}

pub(super) struct Grid {
    /// From top to bottom: the header first, and the footer last.
    pub(super) rows: Vec<BoxId>,
    pub(super) sections: Vec<Rows>,
    /// By rows.
    pub(super) cells: Vec<Cell>,
    pub(super) cols: Vec<Col>,
    /// How many columns there are in each track. A cell or `<col>` starts and ends only between two
    /// tracks, so that wide ones do not take memory for each column.
    pub(super) tracks: Vec<usize>,
}

impl Grid {
    pub(super) fn of<M: TextMeasurer>(tree: &BoxTree, table: BoxId, cx: &Cx<M>) -> Grid {
        let mut grid = Grid {
            rows: Vec::new(),
            sections: Vec::new(),
            cells: Vec::new(),
            cols: cols_of(tree, table, cx),
            tracks: Vec::new(),
        };
        grid.collect_rows(tree, table, cx);
        for s in 0..grid.sections.len() {
            let mut taken = Taken::default();
            for r in grid.sections[s].rows.clone() {
                let end = grid.sections[s].rows.end;
                grid.place_row(tree, r, end, &mut taken, cx);
            }
        }
        grid.make_tracks();
        grid
    }

    fn collect_rows<M: TextMeasurer>(&mut self, tree: &BoxTree, table: BoxId, cx: &Cx<M>) {
        let children = &tree.get(table).children;
        let first = |display: Display| {
            children.iter().position(|c| {
                let b = tree.get(*c);
                let style = match b.style {
                    BoxStyleRef::Node(n) => cx.styled.get(n),
                    BoxStyleRef::Anonymous(_) => None,
                };
                b.part == Some(TablePart::Group) && style.is_some_and(|s| s.display == display)
            })
        };
        let header = first(Display::TableHeaderGroup);
        let footer = first(Display::TableFooterGroup);
        let body = (0..children.len()).filter(|i| Some(*i) != header && Some(*i) != footer);
        for i in header.into_iter().chain(body).chain(footer) {
            let is_body = Some(i) != header && Some(i) != footer;
            let (id, from) = (children[i], self.rows.len());
            let group = match tree.get(id).part {
                Some(TablePart::Group) => Some(id),
                Some(TablePart::Row) => None,
                _ => continue,
            };
            match group {
                Some(id) => self.rows.extend(&tree.get(id).children),
                None => self.rows.push(id),
            }
            let to = self.rows.len();
            match self.sections.last_mut() {
                Some(last) if last.group.is_none() && group.is_none() => last.rows.end = to,
                _ => self.sections.push(Rows {
                    group,
                    rows: from..to,
                    is_body,
                }),
            }
        }
    }

    /// Put the cells of the row `r` next to each other in the columns that no cell from above
    /// takes. The section of the row ends at `end`, and all its cells do.
    fn place_row<M: TextMeasurer>(
        &mut self,
        tree: &BoxTree,
        r: usize,
        end: usize,
        taken: &mut Taken,
        cx: &Cx<M>,
    ) {
        taken.release(r);
        let mut at = 0;
        for id in &tree.get(self.rows[r]).children {
            let (across, down) = spans(tree, *id, cx.doc);
            let start = taken.next_free(at);
            at = start + across;
            let to = end.min(r + down);
            if to > r + 1 {
                taken.take(start..at, to);
            }
            self.cells.push(Cell {
                id: *id,
                rows: r..to,
                columns: start..at,
            });
        }
    }

    fn make_tracks(&mut self) {
        let mut edges = vec![0];
        let columns = self.cells.iter().map(|c| &c.columns);
        for c in columns.chain(self.cols.iter().map(|c| &c.columns)) {
            edges.push(c.start);
            edges.push(c.end);
        }
        edges.sort_unstable();
        edges.dedup();
        let track = |column: usize| edges.partition_point(|e| *e < column);
        for c in &mut self.cells {
            c.columns = track(c.columns.start)..track(c.columns.end);
        }
        for c in &mut self.cols {
            c.columns = track(c.columns.start)..track(c.columns.end);
        }
        self.tracks = edges.windows(2).map(|e| e[1] - e[0]).collect();
    }
}

/// The columns that cells of the rows above take.
struct Taken {
    /// Ranges of free columns, by their start.
    free: BTreeMap<usize, usize>,
    /// The other ones: their end, and the row that they are free in again.
    taken: BTreeMap<usize, (usize, usize)>,
    /// Where to look in `taken` for what gets free, by the row.
    until: BTreeMap<usize, Vec<Range<usize>>>,
}

impl Default for Taken {
    fn default() -> Taken {
        Taken {
            free: BTreeMap::from([(0, usize::MAX)]),
            taken: BTreeMap::new(),
            until: BTreeMap::new(),
        }
    }
}

impl Taken {
    /// The free range that has `at` in it, or else the next one.
    fn range_at(&self, at: usize) -> Range<usize> {
        let before = self.free.range(..=at).next_back();
        let found = before.filter(|(_, end)| **end > at);
        let found = found.or_else(|| self.free.range(at..).next());
        let (start, end) = found.expect("the last free range does not end");
        *start..*end
    }

    fn next_free(&self, at: usize) -> usize {
        self.range_at(at).start.max(at)
    }

    /// Take `columns` until the row `row`, but for those that are taken for longer: cells can
    /// overlap.
    fn take(&mut self, columns: Range<usize>, row: usize) {
        self.until.entry(row).or_default().push(columns.clone());
        let before = self.taken.range(..columns.start).next_back();
        let from = before.map_or(columns.start, |(start, _)| *start);
        let shorter = self.taken.range(from..columns.end);
        let shorter = shorter.filter(|(_, (end, until))| *end > columns.start && *until < row);
        for (start, (end, until)) in shorter.map(|(s, t)| (*s, *t)).collect::<Vec<_>>() {
            let (from, to) = (start.max(columns.start), end.min(columns.end));
            self.taken.remove(&start);
            if start < from {
                self.taken.insert(start, (from, until));
            }
            if to < end {
                self.taken.insert(to, (end, until));
            }
            self.taken.insert(from, (to, row));
        }
        let mut at = columns.start;
        loop {
            let free = self.range_at(at);
            let from = free.start.max(at);
            if from >= columns.end {
                return;
            }
            let to = free.end.min(columns.end);
            self.free.remove(&free.start);
            if free.start < from {
                self.free.insert(free.start, from);
            }
            if to < free.end {
                self.free.insert(to, free.end);
            }
            self.taken.insert(from, (to, row));
            at = to;
        }
    }

    /// The cells that end above the row `row` are over.
    fn release(&mut self, row: usize) {
        for columns in self.until.remove(&row).unwrap_or_default() {
            let over = self.taken.range(columns).filter(|(_, t)| t.1 == row);
            for (mut start, mut end) in over.map(|(s, t)| (*s, t.0)).collect::<Vec<_>>() {
                self.taken.remove(&start);
                if let Some(after) = self.free.remove(&end) {
                    end = after;
                }
                let before = self.free.range(..start).next_back();
                if let Some((before, _)) = before.filter(|b| *b.1 == start) {
                    start = *before;
                }
                self.free.insert(start, end);
            }
        }
    }
}

/// `colspan` and `rowspan`.
fn spans(tree: &BoxTree, cell: BoxId, doc: &Document) -> (usize, usize) {
    let BoxStyleRef::Node(node) = tree.get(cell).style else {
        return (1, 1);
    };
    if !matches!(doc.tag_name(node), Some("td" | "th")) {
        return (1, 1);
    }
    let across = number(doc, node, "colspan").filter(|n| *n > 0).unwrap_or(1);
    let down = match number(doc, node, "rowspan") {
        // All rows up to the end of the group.
        Some(0) => MAX_ROWSPAN,
        down => down.unwrap_or(1).min(MAX_ROWSPAN),
    };
    (across.min(MAX_COLSPAN), down)
}

/// HTML, "rules for parsing non-negative integers". One that is too large is as large as can be.
fn number(doc: &Document, node: NodeId, name: &str) -> Option<usize> {
    let value = doc.get_attribute(node, name)?;
    let value = value.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let value = value.strip_prefix('+').unwrap_or(value);
    let digits = value.bytes().take_while(|b| b.is_ascii_digit()).count();
    match digits {
        0 => None,
        n => Some(value[..n].parse().unwrap_or(usize::MAX)),
    }
}

/// The columns that the document has for a table. They have no boxes.
fn cols_of<M: TextMeasurer>(tree: &BoxTree, table: BoxId, cx: &Cx<M>) -> Vec<Col> {
    let BoxStyleRef::Node(table) = tree.get(table).style else {
        return Vec::new();
    };
    let is = |n: NodeId, display: Display| cx.styled.get(n).is_some_and(|s| s.display == display);
    let span = |n: NodeId| number(cx.doc, n, "span").unwrap_or(1).clamp(1, MAX_COLSPAN);
    let mut out: Vec<Col> = Vec::new();
    let mut at = 0;
    let mut add = |node: NodeId, group: Option<NodeId>| {
        let columns = at..at + span(node);
        at = columns.end;
        out.push(Col {
            node,
            group,
            columns,
        });
    };
    for child in cx.doc.children(table) {
        if is(child, Display::TableColumn) {
            add(child, None);
        } else if is(child, Display::TableColumnGroup) {
            let mut cols = cx.doc.children(child);
            cols.retain(|c| is(*c, Display::TableColumn));
            if cols.is_empty() {
                add(child, None);
            }
            for col in cols {
                add(col, Some(child));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_columns() {
        let mut t = Taken::default();
        t.take(2..4, 3);
        t.take(6..7, 2);
        assert_eq!(
            [0, 1, 2, 3, 4, 6, 9].map(|c| t.next_free(c)),
            [0, 1, 4, 4, 4, 7, 9]
        );
        // Over one that is taken for less long.
        t.take(5..9, 4);
        assert_eq!([4, 5, 8, 9].map(|c| t.next_free(c)), [4, 9, 9, 9]);
        t.release(2);
        assert_eq!([4, 5, 6, 7].map(|c| t.next_free(c)), [4, 9, 9, 9]);
        t.release(3);
        assert_eq!([1, 2, 5].map(|c| t.next_free(c)), [1, 2, 9]);
        t.release(4);
        assert_eq!(t.free, BTreeMap::from([(0, usize::MAX)]));
        assert!(t.taken.is_empty());
    }
}
