//! The content of a grid container (CSS Grid 1). The shape is that of `flex.rs`: an item is measured at most once
//! and placed once (docs/PLAN-M6.md, 2), and the columns come from `content_widths`, which lays nothing out.
// shortcut: all items fill their areas, and `auto` margins are 0. `justify-content`, `align-items` and `align-self` do
// nothing, and a grid has no baseline; docs/PLAN-M6.md, ALIGN, adds these.

mod place;
mod tracks;

use starfish_style::{Breadth, Length, MAX_LINE, Position, StyledTree, TrackSize};

use crate::Cx;
use crate::absolute::{move_relative, set_static_position};
use crate::block::{Content, Given, MeasureKey, Pass, box_size, layout_block, measure};
use crate::boxtree::{BoxId, BoxKind, BoxTree, Level, clips, style_of, transform_of};
use crate::float::FloatContext;
use crate::inline::outer_widths;
use crate::measure::TextMeasurer;
use crate::replaced::cuts_picture;
use crate::sizes::{Limits, gap, height_limits, width_limits};
use place::{Axis, Places, Want, place, want};
use tracks::{AUTO, Need, Room, Track, size_tracks, units};

const X: usize = 0;
const Y: usize = 1;

/// The most tracks that the grids of a page have in all, with the rows that are gone through to place their items, each
/// time that one is laid out, before their numbers go no further than `FEW`. A few bytes make a grid of `MAX_LINE`
/// tracks each way, or items that are in the way of each other in as many rows. 10,000 items of one cell in
/// three columns are 30,000 of it.
// shortcut: the lines of the grids after that are cut, and an item for which the first place is not free goes below or
// after all others; raise it if a page needs more.
const MAX_WORK: usize = 20_000_000;
const FEW: u32 = 100;

/// Lay out the content of the grid `id`, whose content x, y and width are set. `limits` is its content height, as for
/// `layout_flex`. Only `Place` places the items and leaves the static positions.
/// Recursion depth is that of the box tree.
pub(crate) fn layout_grid<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    limits: Limits,
    pass: Pass,
    cx: &Cx<M>,
) -> Content {
    let mut grid = Grid::new(tree, id, cx);
    let needs = grid.across(tree, cx);
    let width = tree.get(id).dimensions.content.width;
    grid.size(X, Some(width), Room::Definite(units(width)), &needs);
    let needs = grid.down(tree, cx);
    // What is of the height of the grid is `auto` until that is known (§12.1).
    let natural = limits.size.is_none().then(|| grid.size(Y, None, Room::MaxContent, &needs));
    let height = limits.size.unwrap_or(limits.clamp(natural.unwrap_or(0.0)));
    if pass == Pass::Place {
        // As in Chrome, only more room or rows that hang on the height make other rows: in the height that they gave,
        // what is shared out would not always get back to their limits.
        if natural.is_none_or(|natural| natural < height) || grid.hangs_on_height() {
            grid.size(Y, Some(height), Room::Definite(units(height)), &needs);
        }
        drop(needs);
        for item in grid.items {
            place_item(tree, id, item, cx);
        }
        leave_positioned(tree, id, cx.styled);
    }
    Content { height, first: None, last: None }
}

/// Leave the static positions of the children out of the flow: the corner of the content, or that of the padding if the
/// grid is their containing block (as in Chrome).
#[inline(never)]
fn leave_positioned(tree: &mut BoxTree, id: BoxId, styled: &StyledTree) {
    let b = tree.get(id);
    let is_transformed = transform_of(b.kind, b.style, styled).is_some();
    let position = style_of(styled, b.style).position;
    let (content, padding) = (b.dimensions.content, b.dimensions.padding_box());
    for i in 0..b.children.len() {
        let child = tree.get(id).children[i];
        if tree.get(child).level == Level::Positioned {
            let is_fixed = style_of(styled, tree.get(child).style).position == Position::Fixed;
            let holds = is_transformed || position != Position::Static && !is_fixed;
            let corner = if holds { padding } else { content };
            set_static_position(tree, child, corner.x, corner.y);
        }
    }
}

/// The `(min, max)` widths of the content of a grid, for `content_widths`.
pub(crate) fn grid_widths<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, cx: &Cx<M>) -> (f32, f32) {
    let mut grid = Grid::new(tree, id, cx);
    let needs = grid.across(tree, cx);
    (grid.size(X, None, Room::MinContent, &needs), grid.size(X, None, Room::MaxContent, &needs))
}

/// Pairs are across and down.
struct Grid {
    gaps: [Length; 2],
    /// The tracks of each axis, with those as one that are alike and between the same edges of items.
    sets: [Vec<(TrackSize, u32)>; 2],
    items: Vec<Item>,
}

#[derive(Clone, Copy)]
struct Item {
    id: BoxId,
    /// The first track, and over how many it goes.
    first: [u32; 2],
    len: [u32; 2],
    /// Where they are in `sets`.
    range: [[usize; 2]; 2],
    /// Where its area is in the grid, and how large.
    at: [f32; 2],
    area: [f32; 2],
}

impl Grid {
    /// Finds the tracks of the items.
    // Apart from what nests: a style takes a lot of stack.
    #[inline(never)]
    fn new<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, cx: &Cx<M>) -> Grid {
        let limit = if tree.grid_work > MAX_WORK { FEW } else { MAX_LINE };
        let b = tree.get(id);
        let style = style_of(cx.styled, b.style);
        let gaps = [style.column_gap, style.row_gap];
        let style = style.grid.clone().unwrap_or_default();
        let axes = [X, Y].map(|axis| Axis::new(axis, &style, limit));
        let explicit = axes.map(|a| a.explicit);
        let (mut items, mut wants) = (Vec::new(), Vec::new());
        for id in b.children.iter().copied().filter(|c| tree.get(*c).level != Level::Positioned) {
            let b = tree.get(id);
            // An anonymous box has the initial values.
            let own = style_of(cx.styled, b.style).grid.clone().unwrap_or_default();
            let (column, row) = (want(&own.column, axes[X], limit), want(&own.row, axes[Y], limit));
            wants.push(Want { at: [column.0, row.0], len: [column.1, row.1] });
            items.push(Item { id, first: [0; 2], len: [1; 2], range: [[0; 2]; 2], at: [0.0; 2], area: [0.0; 2] });
        }
        let places = place(&mut wants, explicit, &mut tree.grid_work);
        for (item, (at, want)) in items.iter_mut().zip(places.at.iter().zip(&wants)) {
            (item.first, item.len) = (*at, want.len);
        }
        tree.grid_work += places.count[X] as usize + places.count[Y] as usize;
        let columns = sets(axes[X], style.auto_columns.as_deref(), &places, &mut items);
        let rows = sets(axes[Y], style.auto_rows.as_deref(), &places, &mut items);
        Grid { gaps, sets: [columns, rows], items }
    }

    /// Size the tracks of an axis, and find where the areas of the items are along it. Returns the size of all.
    fn size(&mut self, axis: usize, basis: Option<f32>, room: Room, needs: &[Need]) -> f32 {
        let gap = units(gap(self.gaps[axis], basis));
        let sets = self.sets[axis].iter();
        let mut tracks: Vec<Track> = sets.map(|(size, count)| Track::new(size, *count, basis)).collect();
        size_tracks(&mut tracks, room, gap, needs);
        let px = |v: i64| v as f32 / 64.0;
        // Where each track starts.
        let mut starts = Vec::with_capacity(tracks.len());
        let mut end = 0;
        for t in &tracks {
            starts.push(end);
            end += t.base + gap * t.count;
        }
        for item in &mut self.items {
            let [first, last] = item.range[axis];
            item.at[axis] = px(starts[first]);
            item.area[axis] = px(starts.get(last).copied().unwrap_or(end) - gap - starts[first]);
        }
        // Less than 0 without a track, which `Limits` cut.
        px(end - gap)
    }

    fn hangs_on_height(&self) -> bool {
        let is_percent = |b: Breadth| matches!(b, Breadth::Length(l) if l.has_percent());
        let hangs = |t: &TrackSize| matches!(t.max, Breadth::Fr(_)) || is_percent(t.min) || is_percent(t.max);
        self.gaps[Y].has_percent() || self.sets[Y].iter().any(|(size, _)| hangs(size))
    }

    /// What the items need across.
    fn across<M: TextMeasurer>(&self, tree: &mut BoxTree, cx: &Cx<M>) -> Vec<Need> {
        let mut needs = Vec::with_capacity(self.items.len());
        // No `map`: without optimization it takes stack at each level of nesting.
        for item in &self.items {
            let (min, max) = outer_widths(tree, item.id, None, None, cx);
            needs.push(need(tree, item, X, [min, max], cx));
        }
        needs
    }

    /// What the items need down, in the width of their areas.
    fn down<M: TextMeasurer>(&self, tree: &mut BoxTree, cx: &Cx<M>) -> Vec<Need> {
        let mut needs = Vec::with_capacity(self.items.len());
        for item in &self.items {
            let height = if tree.get(item.id).kind == BoxKind::Image {
                box_size(tree, item.id, item.area[X], Given::default(), cx).d.margin_box().height
            } else {
                let (width, _, outside) = fill(tree, item, cx);
                let key = MeasureKey { pass: Pass::Measure, width, cb_width: item.area[X], cb_height: None };
                measure(tree, item.id, key, cx).height + outside
            };
            needs.push(need(tree, item, Y, [height; 2], cx));
        }
        needs
    }
}

/// The tracks of an axis with a template and a pattern for the others, and where the `items` are in them.
fn sets(
    Axis { axis, list, explicit, .. }: Axis,
    auto: Option<&Vec<TrackSize>>,
    places: &Places,
    items: &mut [Item],
) -> Vec<(TrackSize, u32)> {
    let auto = auto.map_or(&[AUTO][..], |sizes| &sizes[..]);
    let (before, count) = (places.before[axis], places.count[axis]);
    // Where each pattern ends, and from where it is counted. That of the implicit tracks goes on from both ends.
    let mut patterns = vec![(before, before, auto)];
    let mut end = before;
    let last = before + explicit;
    for (times, sizes) in list.iter().flat_map(|list| &list.tracks) {
        let start = end;
        end = end.saturating_add(times.saturating_mul(sizes.len() as u32)).min(last);
        patterns.push((end, start, &sizes[..]));
    }
    patterns.push((count, end, auto));
    let mut edges: Vec<u32> = patterns.iter().map(|p| p.0).collect();
    // As in Chrome, the tracks that only areas give are apart from those after them.
    edges.extend([0, last]);
    for item in items.iter() {
        edges.extend([item.first[axis], item.first[axis] + item.len[axis]]);
    }
    edges.sort_unstable();
    edges.dedup();
    let mut sets = Vec::new();
    // Where each edge is in `sets`.
    let mut at = vec![0];
    let mut patterns = patterns.into_iter();
    let mut pattern = patterns.next();
    for edge in edges.windows(2) {
        while pattern.is_some_and(|p| p.0 <= edge[0]) {
            pattern = patterns.next();
        }
        let Some((_, from, sizes)) = pattern else { break };
        let (len, n) = (edge[1] - edge[0], sizes.len() as u32);
        let phase = (i64::from(edge[0]) - i64::from(from)).rem_euclid(i64::from(n)) as u32;
        sets.extend((0..len.min(n)).map(|i| (sizes[((phase + i) % n) as usize], (len - i).div_ceil(n))));
        at.push(sets.len());
    }
    for item in items {
        let set = |edge: u32| at[edges.partition_point(|e| *e < edge)];
        item.range[axis] = [set(item.first[axis]), set(item.first[axis] + item.len[axis])];
    }
    sets
}

/// What `item` needs along an axis, with its min-content and max-content size. Percentages of its area do not count,
/// but those of the width of its edges do for its height.
// Apart from what nests: a style takes a lot of stack.
#[inline(never)]
fn need<M: TextMeasurer>(tree: &BoxTree, item: &Item, axis: usize, [min, max]: [f32; 2], cx: &Cx<M>) -> Need {
    let b = tree.get(item.id);
    let s = style_of(cx.styled, b.style);
    let d = b.edges(&s, if axis == X { 0.0 } else { item.area[X] });
    let (size, least, limits, outside) = if axis == X {
        (s.width, s.min_width, width_limits(&s, None, d.border_box().width), d.margin_box().width)
    } else {
        (s.height, s.min_height, height_limits(&s, None, d.border_box().height), d.margin_box().height)
    };
    // What is cut does not have to fit (§6.6).
    let cuts = || clips(tree, item.id, cx.styled) || cuts_picture(tree, item.id, &s, cx.doc);
    let least = if size != Length::Auto && !size.has_percent() {
        Some(min)
    } else {
        (least != Length::Auto || cuts()).then_some(limits.min + outside)
    };
    Need {
        range: item.range[axis],
        span: item.len[axis],
        least: least.map(units),
        outside: units(outside),
        min: units(min),
        max: units(max),
    }
}

/// The content size of `item` in its area, the height only if it is `auto`, and what is around that height.
// Apart from what nests, as `need`.
#[inline(never)]
fn fill<M: TextMeasurer>(tree: &BoxTree, item: &Item, cx: &Cx<M>) -> (f32, Option<f32>, f32) {
    let b = tree.get(item.id);
    let s = style_of(cx.styled, b.style);
    let [width, height] = item.area;
    let d = b.edges(&s, width);
    let (border, outer) = (d.border_box(), d.margin_box());
    let widths = width_limits(&s, Some(width), border.width);
    let heights = height_limits(&s, Some(height), border.height);
    (
        widths.clamp(widths.size.unwrap_or(width - outer.width)),
        (s.height == Length::Auto).then(|| heights.clamp(height - outer.height)),
        outer.height,
    )
}

fn place_item<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, item: Item, cx: &Cx<M>) {
    let mut cb = tree.get(id).dimensions;
    cb.content.x += item.at[X];
    (cb.content.width, cb.content.height) = (item.area[X], item.at[Y]);
    let mut given = Given { cb_height: Some(item.area[Y]), ..Given::default() };
    // An image has its own size.
    if tree.get(item.id).kind != BoxKind::Image {
        let (width, height, _) = fill(tree, &item, cx);
        (given.width, given.height) = (Some(width), height);
    }
    layout_block(tree, item.id, cb, given, &mut FloatContext::default(), cx);
    move_relative(tree, item.id, item.area[X], given.cb_height, cx.styled);
}
