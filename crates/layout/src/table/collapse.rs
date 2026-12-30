//! Tables with `border-collapse: collapse`: one line between two cells, for which the borders on
//! both sides of it compete (CSS 2.1 §17.6.2). Not from starfish-rs: what is open there, as who has
//! a crossing, was measured in Chrome.

use std::ops::Range;

use starfish_style::{ComputedStyle, Display, Length, Overflow, Position, Rgba};

use super::grid::{Col, Grid};
use crate::Cx;
use crate::boxtree::{BoxId, BoxStyleRef, BoxTree, CellBorders, Line, TablePart, transform_of};
use crate::dimensions::Rect;
use crate::measure::TextMeasurer;

/// How many places for a cell the tables of a page can have in all. Few cells with large spans make
/// a lot of them.
// shortcut: a table after that has the borders of its cells side by side; keep lines by cells, and
// not by places, when a page has that many.
const MAX_PLACES: usize = 2_000_000;

/// The colors that the style has for `<table border>` and its cells, in place of `outset` and
/// `inset`, which it does not know.
const OUTSET: [u32; 4] = [0xa8a8a8, 0x545454, 0x545454, 0xa8a8a8];
const INSET: [u32; 4] = [0x545454, 0xa8a8a8, 0xa8a8a8, 0x545454];

/// Between two crossings.
#[derive(Clone, Copy)]
struct Edge {
    /// Infinite inside of a cell, where there is no line.
    width: f32,
    color: Rgba,
    /// Of two with the same width the one with the lower rank wins.
    rank: u32,
}

impl Edge {
    const NONE: Edge = Edge {
        width: 0.0,
        color: Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        },
        rank: u32::MAX,
    };

    fn width(&self) -> f32 {
        if self.width.is_finite() {
            self.width
        } else {
            0.0
        }
    }

    fn is_below(&self, other: &Edge) -> bool {
        let (a, b) = (self.width(), other.width());
        a < b || a == b && self.rank > other.rank
    }
}

/// The edges around all places of a table, by rows.
struct Edges {
    rows: usize,
    tracks: usize,
    /// `rows + 1` times `tracks`.
    across: Vec<Edge>,
    /// `rows` times `tracks + 1`.
    down: Vec<Edge>,
    rank: u32,
}

/// The width and color of the top, right, bottom and left border.
type Sides = [(f32, Rgba); 4];

/// Find the lines of all tables with joined borders, once they have their boxes and before
/// anything asks for a width.
pub(crate) fn collapse_borders<M: TextMeasurer>(tree: &mut BoxTree, cx: &Cx<M>) {
    let mut left = MAX_PLACES;
    for id in tree.ids() {
        let b = tree.get(id);
        // An anonymous table has it of the element around it.
        let is_joined = b.part == Some(TablePart::Table)
            && cx
                .styled
                .get(b.style.node())
                .is_some_and(|s| s.border_collapse);
        if is_joined {
            collapse(tree, id, &mut left, cx);
        }
    }
}

fn collapse<M: TextMeasurer>(tree: &mut BoxTree, table: BoxId, left: &mut usize, cx: &Cx<M>) {
    let mut grid = Grid::of(tree, table, cx);
    trim(&mut grid, tree, table, cx);
    let (rows, tracks) = (grid.rows.len(), grid.tracks.len());
    // Cells can overlap, so those inside of them count, too.
    let places = |n: usize, c: &super::Cell| n.saturating_add(c.rows.len() * c.columns.len());
    let places = (grid.cells.iter()).fold(rows.saturating_mul(tracks), places);
    let Some(rest) = left.checked_sub(places) else {
        return;
    };
    *left = rest;

    let mut edges = Edges {
        rows,
        tracks,
        across: vec![Edge::NONE; (rows + 1) * tracks],
        down: vec![Edge::NONE; rows * (tracks + 1)],
        rank: 0,
    };
    for c in &grid.cells {
        edges.close(&c.rows, &c.columns);
    }
    // Those that come first win if they are as wide.
    let of_table = own_style(tree, table, cx);
    for c in &grid.cells {
        let mut sides = sides_of(tree, c.id, cx);
        let own = own_style(tree, c.id, cx).is_some_and(|s| rgb(s) != INSET);
        if let Some(s) = of_table.filter(|s| !own && rgb(s) != OUTSET) {
            // Those of `<table border>` take over the color of the table.
            (0..4).for_each(|i| sides[i].1 = s.border_color[i]);
        }
        edges.add(&c.rows, &c.columns, sides);
    }
    for (i, row) in grid.rows.iter().enumerate() {
        edges.add(&(i..i + 1), &(0..tracks), sides_of(tree, *row, cx));
    }
    for s in &grid.sections {
        if let Some(group) = s.group.filter(|_| !s.rows.is_empty()) {
            edges.add(&s.rows, &(0..tracks), sides_of(tree, group, cx));
        }
    }
    // A group without columns is in the grid as if it was one.
    let is_group = |c: &Col| {
        let style = cx.styled.get(c.node);
        style.is_some_and(|s| s.display == Display::TableColumnGroup)
    };
    // All columns have the same rank.
    let rank = edges.rank;
    for c in &grid.cols {
        for i in c.columns.clone().filter(|_| !is_group(c)) {
            edges.rank = rank;
            edges.add(&(0..rows), &(i..i + 1), sides(cx.styled.get(c.node)));
        }
    }
    for of_group in grid
        .cols
        .chunk_by(|a, b| a.group.is_some() && a.group == b.group)
    {
        let (first, last) = (&of_group[0], &of_group[of_group.len() - 1]);
        let group = first.group.or(Some(first.node).filter(|_| is_group(first)));
        if let Some(group) = group {
            let columns = first.columns.start..last.columns.end;
            edges.add(&(0..rows), &columns, sides(cx.styled.get(group)));
        }
    }
    edges.add(&(0..rows), &(0..tracks), sides_of(tree, table, cx));

    for c in &grid.cells {
        let width = edges.halves(&c.rows, &c.columns);
        tree.get_mut(c.id).borders = Some(Box::new(CellBorders {
            width,
            is_raised: false,
            lines: Vec::new(),
        }));
    }
    for s in &grid.sections {
        let of_group = s.group.is_some_and(|g| is_raised(tree, g, cx));
        for row in &grid.rows[s.rows.clone()] {
            let of_row = of_group || is_raised(tree, *row, cx);
            for cell in tree.get(*row).children.clone() {
                let is_raised = of_row || is_cell_raised(tree, cell, cx);
                if let Some(borders) = &mut tree.get_mut(cell).borders {
                    borders.is_raised = is_raised;
                }
            }
        }
    }
    tree.get_mut(table).borders = Some(Box::new(CellBorders {
        width: edges.halves(&(0..rows), &(0..tracks)),
        is_raised: false,
        lines: edges.lines(),
    }));
}

/// Take the columns off the end that have no width, as no cell starts in them and no `<col>` gives
/// them one: the right border of the table is before them.
fn trim<M: TextMeasurer>(grid: &mut Grid, tree: &BoxTree, table: BoxId, cx: &Cx<M>) {
    let is_fixed =
        own_style(tree, table, cx).is_some_and(|s| s.table_fixed && s.width != Length::Auto);
    if is_fixed {
        return;
    }
    let has_width = |c: &&Col| {
        cx.styled
            .get(c.node)
            .is_some_and(|s| s.width != Length::Auto)
    };
    let cols = grid.cols.iter().filter(has_width).map(|c| c.columns.end);
    let cells = grid.cells.iter().map(|c| c.columns.start + 1);
    let end = cells.chain(cols).max().unwrap_or(0);
    grid.tracks.truncate(end);
    for c in &mut grid.cells {
        c.columns.end = c.columns.end.min(end);
    }
    grid.cols.retain(|c| c.columns.start < end);
    for c in &mut grid.cols {
        c.columns.end = c.columns.end.min(end);
    }
}

/// Whether what is in the box `id` is painted above the lines of its table.
fn is_raised<M: TextMeasurer>(tree: &BoxTree, id: BoxId, cx: &Cx<M>) -> bool {
    let b = tree.get(id);
    transform_of(b.kind, b.style, cx.styled).is_some()
        || own_style(tree, id, cx).is_some_and(|s| s.position != Position::Static || s.opacity < 1.0)
}

/// Chrome paints one that cuts its content like one that is raised.
fn is_cell_raised<M: TextMeasurer>(tree: &BoxTree, id: BoxId, cx: &Cx<M>) -> bool {
    let cuts = own_style(tree, id, cx).is_some_and(|s| s.overflow == Overflow::Hidden);
    cuts || is_raised(tree, id, cx)
}

pub(super) fn own_style<'a, M: TextMeasurer>(
    tree: &BoxTree,
    id: BoxId,
    cx: &Cx<'a, M>,
) -> Option<&'a ComputedStyle> {
    match tree.get(id).style {
        BoxStyleRef::Node(n) => cx.styled.get(n),
        BoxStyleRef::Anonymous(_) => None,
    }
}

fn sides_of<M: TextMeasurer>(tree: &BoxTree, id: BoxId, cx: &Cx<M>) -> Sides {
    sides(own_style(tree, id, cx))
}

/// To compare them with `OUTSET` and `INSET`; no translucent color is the same as one of those.
fn rgb(style: &ComputedStyle) -> [u32; 4] {
    let of = |c: Rgba| u32::from_be_bytes([255 - c.a, c.r, c.g, c.b]);
    style.border_color.map(of)
}

fn sides(style: Option<&ComputedStyle>) -> Sides {
    let Some(s) = style else {
        return [(0.0, Edge::NONE.color); 4];
    };
    let mut colors = s.border_color;
    if [OUTSET, INSET].contains(&rgb(s)) {
        // shortcut: wider ones have a dark and a light half in Chrome.
        colors = [s.color; 4];
    }
    [
        (s.border_top_width, colors[0]),
        (s.border_right_width, colors[1]),
        (s.border_bottom_width, colors[2]),
        (s.border_left_width, colors[3]),
    ]
}

impl Edges {
    /// There is nothing between the places of one cell.
    fn close(&mut self, rows: &Range<usize>, columns: &Range<usize>) {
        for r in rows.clone() {
            for c in columns.clone() {
                if r > rows.start {
                    self.across[r * self.tracks + c].width = f32::INFINITY;
                }
                if c > columns.start {
                    self.down[r * (self.tracks + 1) + c].width = f32::INFINITY;
                }
            }
        }
    }

    /// Take in the border of a box around `rows` and `columns`, where it is wider than what is
    /// there.
    fn add(&mut self, rows: &Range<usize>, columns: &Range<usize>, sides: Sides) {
        self.rank += 1;
        let rank = self.rank;
        let put = |edge: &mut Edge, (width, color): (f32, Rgba)| {
            if width > edge.width {
                *edge = Edge { width, color, rank };
            }
        };
        let [top, right, bottom, left] = sides;
        if top.0 > 0.0 || bottom.0 > 0.0 {
            for c in columns.clone() {
                put(&mut self.across[rows.start * self.tracks + c], top);
                put(&mut self.across[rows.end * self.tracks + c], bottom);
            }
        }
        if left.0 > 0.0 || right.0 > 0.0 {
            for r in rows.clone() {
                let row = r * (self.tracks + 1);
                put(&mut self.down[row + columns.start], left);
                put(&mut self.down[row + columns.end], right);
            }
        }
    }

    /// Half of the widest line on each side of `rows` and `columns`.
    fn halves(&self, rows: &Range<usize>, columns: &Range<usize>) -> [f32; 4] {
        let half = |widest: f32, e: &Edge| widest.max(e.width() / 2.0);
        let across = |r: usize| {
            let from = r * self.tracks;
            let edges = &self.across[from + columns.start..from + columns.end];
            edges.iter().fold(0.0, half)
        };
        let down = |c: usize| {
            let edges = rows.clone().map(|r| &self.down[r * (self.tracks + 1) + c]);
            edges.fold(0.0, half)
        };
        if self.rows == 0 || self.tracks == 0 {
            return [0.0; 4];
        }
        [
            across(rows.start),
            down(columns.end),
            across(rows.end),
            down(columns.start),
        ]
    }

    /// What there is to paint, in the order of Chrome: later ones are on top of the crossings that
    /// they share with earlier ones.
    fn lines(&self) -> Vec<Line> {
        let mut out = Vec::new();
        for r in 0..=self.rows {
            for c in 0..=self.tracks {
                for is_down in [true, false] {
                    let to = if is_down { (r + 1, c) } else { (r, c + 1) };
                    if to.0 > self.rows || to.1 > self.tracks {
                        continue;
                    }
                    let edge = match is_down {
                        true => self.down[r * (self.tracks + 1) + c],
                        false => self.across[r * self.tracks + c],
                    };
                    let width = edge.width();
                    if width == 0.0 {
                        continue;
                    }
                    let before = self.reach(&edge, is_down, (r, c));
                    let length = before + self.reach(&edge, is_down, to);
                    let rect = match is_down {
                        true => Rect {
                            x: -width / 2.0,
                            y: -before,
                            width,
                            height: length,
                        },
                        false => Rect {
                            x: -before,
                            y: -width / 2.0,
                            width: length,
                            height: width,
                        },
                    };
                    out.push(Line {
                        rect,
                        color: edge.color,
                        // There are at most `MAX_PLACES` of each.
                        at: [r as u32, c as u32],
                        is_down,
                    });
                }
            }
        }
        out
    }

    /// How far `edge`, which ends at the crossing `(r, c)`, goes over it: half of the lines through
    /// it that way, or as much less if one of them wins.
    fn reach(&self, edge: &Edge, is_down: bool, (r, c): (usize, usize)) -> f32 {
        let down = |r: usize| self.down[r * (self.tracks + 1) + c];
        let across = |c: usize| self.across[r * self.tracks + c];
        let above = if r > 0 { down(r - 1) } else { Edge::NONE };
        let below = if r < self.rows { down(r) } else { Edge::NONE };
        let before = if c > 0 { across(c - 1) } else { Edge::NONE };
        let after = if c < self.tracks {
            across(c)
        } else {
            Edge::NONE
        };
        let crossing = if is_down {
            [before, after]
        } else {
            [above, below]
        };
        let half = crossing[0].width().max(crossing[1].width()) / 2.0;
        let all = [above, below, before, after];
        if all.iter().any(|other| edge.is_below(other)) {
            -half
        } else {
            half
        }
    }
}
