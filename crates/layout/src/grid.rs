//! The content of a grid container (CSS Grid 1). The shape is that of `flex.rs`: an item is measured at most once
//! and placed once (docs/PLAN-M6.md, 2), and the columns come from `content_widths`, which lays nothing out.

mod place;
mod tracks;

use std::collections::BTreeMap;

use starfish_style::{AlignItems, Breadth, JustifyContent, Length, MAX_LINE, Position, StyledTree, TrackSize};

use crate::Cx;
use crate::absolute::{move_relative, set_static_position};
use crate::block::{Content, Given, MeasureKey, Pass, box_size, layout_block, measure};
use crate::boxtree::{BoxId, BoxKind, BoxTree, Level, TablePart, clips, style_of, transform_of, translate};
use crate::dimensions::Dimensions;
use crate::flex::{align_of, justified, point_of};
use crate::float::FloatContext;
use crate::inline::outer_widths;
use crate::intrinsic::content_widths;
use crate::measure::TextMeasurer;
use crate::replaced::cuts_picture;
use crate::sizes::{Limits, cut, gap, height_limits, width_limits};
use crate::table::table_widths;
use place::{Axis, Places, Want, place_along, want};
use tracks::{AUTO, Need, Room, Track, size_tracks, units};

const X: usize = 0;
const Y: usize = 1;

/// The most tracks that the grids of a page have in all, with those that each item is over and the rows that are gone
/// through to place it, each time that one is laid out, before their numbers go no further than `FEW`. A few bytes make
/// a grid of `MAX_LINE` tracks each way, or items that are in the way of each other in as many rows. 10,000 items of
/// one cell in three columns are under 80,000 of it. An item that is measured again, as its grid has other rows by then,
/// counts by its `weight`.
// shortcut: the lines of the grids after that are cut, and an item for which the first place is not free goes below or
// after all others, and a grid keeps the `auto-fill` rows that it was measured with; raise it if a page needs more.
const MAX_WORK: usize = 20_000_000;
const FEW: u32 = 20;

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
    let width = tree.get(id).dimensions.content.width;
    let mut grid = Grid::new(tree, id, [Limits::fixed(Some(width)), limits], cx);
    let needs = grid.across(tree, cx);
    grid.size(X, Some(width), Room::Definite(units(width)), &needs);
    grid.arrange(X, width);
    let is_again = grid.measure(tree, cx);
    grid.share_lines(tree, limits.size, false, cx.styled);
    let needs = grid.down(tree, cx);
    // What is of the height of the grid is `auto` until that is known (§12.1).
    let natural = limits.size.is_none().then(|| grid.size(Y, None, Room::MaxContent, &needs));
    let height = limits.size.unwrap_or(limits.clamp(natural.unwrap_or(0.0)));
    // As in Chrome, only more room or rows that hang on the height make other rows: in the height that they gave,
    // what is shared out would not always get back to their limits.
    if natural.is_none_or(|natural| natural < height) || grid.hangs_on_height() {
        grid.size(Y, Some(height), Room::Definite(units(height)), &needs);
    }
    drop(needs);
    grid.arrange(Y, height);
    grid.share_lines(tree, Some(height), true, cx.styled);
    // Of the first row with an item, those that are aligned by their baselines come first.
    let key = |i: &Item| (i.first[Y], i.align[Y] != AlignItems::Baseline, i.first[X]);
    let lead = (0..grid.items.len()).min_by_key(|i| key(&grid.items[*i]));
    let mut first = lead.map(|i| baseline_of(tree, &grid.items[i], cx.styled));
    if pass == Pass::Place {
        tree.grids_again += u32::from(is_again);
        for (i, item) in grid.items.iter().enumerate() {
            let baseline = place_item(tree, id, item, cx);
            if lead == Some(i) {
                first = Some(baseline);
            }
        }
        tree.grids_again -= u32::from(is_again);
        leave_positioned(tree, id, height, cx.styled);
    }
    Content { height, first, last: first }
}

/// Leave the static positions of the children out of the flow: each is where it would be as the only item in the
/// content of the grid, which is `height` high, or in its padding if it is their containing block (as in Chrome).
#[inline(never)]
fn leave_positioned(tree: &mut BoxTree, id: BoxId, height: f32, styled: &StyledTree) {
    let b = tree.get(id);
    let is_transformed = transform_of(b.kind, b.style, styled).is_some();
    let style = style_of(styled, b.style);
    let (position, items) = (style.position, [style.justify_items, style.align_items]);
    let mut d = b.dimensions;
    d.content.height = height;
    let (content, padding) = (d.content, d.padding_box());
    for i in 0..b.children.len() {
        let child = tree.get(id).children[i];
        if tree.get(child).level == Level::Positioned {
            let own = style_of(styled, tree.get(child).style);
            let point = [align_of(own.justify_self, items[X]), align_of(own.align_self, items[Y])].map(point_of);
            let holds = is_transformed || position != Position::Static && own.position != Position::Fixed;
            let area = if holds { padding } else { content };
            let (x, y) = (cut(area.width * point[X]), cut(area.height * point[Y]));
            set_static_position(tree, child, area.x + x, area.y + y);
            tree.memo[child.index()].static_align = point;
        }
    }
}

/// The `(min, max)` widths of the content of a grid, for `content_widths`.
pub(crate) fn grid_widths<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, cx: &Cx<M>) -> (f32, f32) {
    let limits = own_limits(tree, id, cx.styled);
    let mut grid = Grid::new(tree, id, limits, cx);
    let needs = grid.across(tree, cx);
    (grid.size(X, None, Room::MinContent, &needs), grid.size(X, None, Room::MaxContent, &needs))
}

/// The limits of the content of `id` as far as they are known without its containing block, and no width.
// shortcut: an `auto-fill` in a float is not counted for a `max-width` in percent; `content_widths` would have to know
// what that is of.
// Apart from what nests: a style takes a lot of stack.
#[inline(never)]
fn own_limits(tree: &BoxTree, id: BoxId, styled: &StyledTree) -> [Limits; 2] {
    let b = tree.get(id);
    let s = style_of(styled, b.style);
    let border = b.edges(&s, 0.0).border_box();
    [Limits { size: None, ..width_limits(&s, None, border.width) }, height_limits(&s, None, border.height)]
}

/// Pairs are across and down.
struct Grid {
    gaps: [Length; 2],
    /// `justify-content` and `align-content`.
    content: [JustifyContent; 2],
    /// The tracks of each axis, with those as one that are alike and between the same edges of items. None are those
    /// without an item in an `auto-fit`, which have no gap either.
    sets: [Vec<(TrackSize, u32)>; 2],
    /// Their sizes, and the gap between two of them.
    tracks: [(Vec<Track>, i64); 2],
    items: Vec<Item>,
    /// It has not as many rows as when it was last laid out, which can give it other columns.
    turns: bool,
}

struct Item {
    id: BoxId,
    /// `Baseline` only down.
    align: [AlignItems; 2],
    /// Which margins are `auto`: at the start and at the end.
    auto_margins: [[bool; 2]; 2],
    /// The first track, and over how many it goes.
    first: [u32; 2],
    len: [u32; 2],
    /// Where they are in `sets`.
    range: [[usize; 2]; 2],
    /// Where its area is in the grid, and how large.
    at: [f32; 2],
    area: [f32; 2],
    /// The height of its content by itself.
    height: f32,
    /// Its first baseline from the top of its border box, which has it at the bottom if there is none.
    line: Option<f32>,
    /// How far it is moved down to the baseline that it shares.
    shift: f32,
}

impl Grid {
    /// Finds the tracks of the items. `room` has the sizes of the grid as far as they are known.
    // Apart from what nests: a style takes a lot of stack.
    #[inline(never)]
    fn new<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, room: [Limits; 2], cx: &Cx<M>) -> Grid {
        let limit = if tree.grid_work > MAX_WORK { FEW } else { MAX_LINE };
        let b = tree.get(id);
        let style = style_of(cx.styled, b.style);
        let gaps = [style.column_gap, style.row_gap];
        let content = [style.justify_content, style.align_content];
        let around = [style.justify_items, style.align_items];
        let style = style.grid.clone().unwrap_or_default();
        // A height is often known only when the grid is placed, and nested ones would each measure all in them again.
        let was = tree.memo[id.index()].row_repeats;
        let kept = [None, Some(was).filter(|was| *was > 0 && tree.grid_work > MAX_WORK)];
        let axes = [X, Y].map(|axis| Axis::new(axis, &style, limit, (room[axis], gaps[axis]), kept[axis]));
        // Without a width it is not laid out, but asked for its widths.
        let turns = room[X].size.is_some() && was != axes[Y].repeats;
        if turns {
            tree.memo[id.index()].row_repeats = axes[Y].repeats;
        }
        let explicit = axes.map(|a| a.explicit);
        let (mut items, mut wants) = (Vec::new(), Vec::new());
        for id in tree.get(id).children.iter().copied().filter(|c| tree.get(*c).level != Level::Positioned) {
            let b = tree.get(id);
            // An anonymous box has the initial values.
            let own = style_of(cx.styled, b.style);
            let auto_margins = [[own.margin_left, own.margin_right], [own.margin_top, own.margin_bottom]]
                .map(|margins| margins.map(|l| l == Length::Auto));
            let align = [align_of(own.justify_self, around[X]), align_of(own.align_self, around[Y])];
            let align = [X, Y].map(|axis| match align[axis] {
                AlignItems::Baseline if axis == X || auto_margins[Y] != [false; 2] => AlignItems::FlexStart,
                align => align,
            });
            let own = own.grid.clone().unwrap_or_default();
            let (column, row) = (want(&own.column, axes[X], limit), want(&own.row, axes[Y], limit));
            wants.push(Want { at: [column.0, row.0], len: [column.1, row.1] });
            items.push(Item {
                id,
                align,
                auto_margins,
                first: [0; 2],
                len: [1; 2],
                range: [[0; 2]; 2],
                at: [0.0; 2],
                area: [0.0; 2],
                height: 0.0,
                line: None,
                shift: 0.0,
            });
        }
        let places = place_along(style.by_column, &mut wants, explicit, &mut tree.grid_work);
        for (item, (at, want)) in items.iter_mut().zip(places.at.iter().zip(&wants)) {
            (item.first, item.len) = (*at, want.len);
        }
        tree.grid_work += places.count[X] as usize + places.count[Y] as usize;
        let columns = sets(axes[X], style.auto_columns.as_deref(), &places, &mut items);
        let rows = sets(axes[Y], style.auto_rows.as_deref(), &places, &mut items);
        // Tracks that are alike are sized as one, and all others take more time.
        tree.grid_work += 4 * (columns.len() + rows.len());
        // What sizes the tracks goes through those of each item. In one grid `MAX_SPANS` bounds that.
        tree.grid_work += items.iter().flat_map(|i| i.range).map(|[first, last]| last - first).sum::<usize>();
        Grid { gaps, content, sets: [columns, rows], tracks: [(vec![], 0), (vec![], 0)], items, turns }
    }

    /// Size the tracks of an axis. Returns the size of all.
    fn size(&mut self, axis: usize, basis: Option<f32>, room: Room, needs: &[Need]) -> f32 {
        let gap = units(gap(self.gaps[axis], basis));
        let sets = self.sets[axis].iter();
        let mut tracks: Vec<Track> = sets.map(|(size, count)| Track::new(size, *count, basis)).collect();
        size_tracks(&mut tracks, room, gap, needs, self.content[axis] == JustifyContent::Normal);
        self.tracks[axis] = (tracks, gap);
        self.long(axis)
    }

    /// The size of all tracks and gaps. Less than 0 without a track, which `Limits` cut.
    fn long(&self, axis: usize) -> f32 {
        let (tracks, gap) = &self.tracks[axis];
        px(tracks.iter().map(|t| t.base + gap * t.count).sum::<i64>() - gap)
    }

    /// Find where the areas of the items are along an axis, in a grid of this `size`.
    fn arrange(&mut self, axis: usize, size: f32) {
        let free = size - self.long(axis);
        let (tracks, gap) = &self.tracks[axis];
        let count = tracks.iter().map(|t| t.count).sum::<i64>();
        let (start, between) = justified(self.content[axis], free, count as f32, false);
        let gap = gap + units(cut(between));
        // Where each track starts.
        let mut starts = Vec::with_capacity(tracks.len());
        let mut end = units(cut(start));
        for t in tracks {
            starts.push(end);
            end += t.base + gap * t.count;
        }
        for item in &mut self.items {
            let [first, last] = item.range[axis];
            item.at[axis] = px(starts[first]);
            item.area[axis] = px(starts.get(last).copied().unwrap_or(end) - gap - starts[first]);
        }
    }

    fn hangs_on_height(&self) -> bool {
        let is_percent = |b: Breadth| matches!(b, Breadth::Length(l) | Breadth::FitContent(l) if l.has_percent());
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

    /// Find the heights and the baselines of the items by themselves, in the width of their areas. Returns whether some
    /// were measured before, in another width that the rows gave them.
    // shortcut: a height in percent or of the area is not known here. A line that stretches with it, as one in the
    // middle of a flex container, is moved, and the others in the row or around the grid are not aligned with that.
    // Measure again if a page needs it, but not twice at each level of nesting.
    fn measure<M: TextMeasurer>(&mut self, tree: &mut BoxTree, cx: &Cx<M>) -> bool {
        let mut is_again = false;
        for item in &mut self.items {
            if tree.get(item.id).kind == BoxKind::Image {
                item.height = box_size(tree, item.id, item.area[X], Given::default(), cx).d.content.height;
                continue;
            }
            let width = width_in(tree, item, cx);
            let key = MeasureKey { pass: Pass::Measure, width, cb_width: item.area[X], cb_height: None };
            if self.turns && tree.memo[item.id.index()].measured.is_some_and(|(known, _)| known != key) {
                // A few boxes can take a lot of time, so what each level measures again is soon too much, however small.
                tree.grid_work += weight(tree, item.id) << (4 * tree.grids_again);
                is_again = true;
            }
            let measured = measure(tree, item.id, key, cx);
            (item.height, item.line) = (measured.height, measured.first);
        }
        is_again
    }

    /// Find how far the items that are aligned by their baselines go down to that of their first row. `height` is that
    /// of the grid, if it is known, and `has_areas` says whether those of the items are.
    fn share_lines(&mut self, tree: &BoxTree, height: Option<f32>, has_areas: bool, styled: &StyledTree) {
        let is_fixed = |b: Breadth| matches!(b, Breadth::Length(l) if height.is_some() || !l.has_percent());
        // By the row.
        let mut lines: BTreeMap<u32, f32> = BTreeMap::new();
        // In two rounds: first to find the lines.
        for round in 0..2 {
            for item in self.items.iter_mut().filter(|i| i.align[Y] == AlignItems::Baseline) {
                let rows = &self.sets[Y][item.range[Y][0]..item.range[Y][1]];
                let is_known = rows.iter().all(|(size, _)| is_fixed(size.min) && is_fixed(size.max));
                let Some(ascent) = ascent_of(tree, item, [is_known, has_areas], styled) else {
                    // Nor is it the one that the grid has its own from.
                    if has_areas {
                        item.align[Y] = AlignItems::FlexStart;
                    }
                    continue;
                };
                let line = lines.entry(item.first[Y]).or_insert(ascent);
                if round == 0 {
                    *line = line.max(ascent);
                } else {
                    item.shift = *line - ascent;
                }
            }
        }
    }

    /// What the items need down.
    fn down<M: TextMeasurer>(&self, tree: &BoxTree, cx: &Cx<M>) -> Vec<Need> {
        let mut needs = Vec::with_capacity(self.items.len());
        for item in &self.items {
            let height = item.height + edges_of(tree, item, cx.styled).margin_box().height + item.shift;
            needs.push(need(tree, item, Y, [height; 2], cx));
        }
        needs
    }
}

/// How much of `MAX_WORK` it is to lay out the box `id` again: up to 1 MB of text can be so once or twice.
fn weight(tree: &BoxTree, id: BoxId) -> usize {
    let (mut work, mut boxes) = (0, vec![id]);
    while let Some(id) = boxes.pop() {
        let b = tree.get(id);
        work += 64 + 16 * b.text.as_ref().map_or(0, String::len);
        boxes.extend(&b.children);
    }
    work
}

/// The baseline of `item` from the top of its margin box. As in Chrome there is none if it is the bottom of a height
/// that is a part of rows which are not `known` without that.
// Apart from what nests, as `need`.
#[inline(never)]
fn ascent_of(tree: &BoxTree, item: &Item, [is_known, has_area]: [bool; 2], styled: &StyledTree) -> Option<f32> {
    let d = edges_of(tree, item, styled);
    let s = style_of(styled, tree.get(item.id).style);
    let is_part = [s.height, s.min_height, s.max_height].iter().any(|l| l.has_percent());
    let height = if is_part && has_area { height_in(tree, item, styled).0 } else { item.height };
    let has_one = item.line.is_some() || is_known || !is_part;
    has_one.then(|| d.margin.top + line_in(tree, item, item.line, d.border_box().height + height, styled))
}

/// The baseline of `item` from the top of its border box, which is `height` high: `line`, or else its bottom.
fn line_in(tree: &BoxTree, item: &Item, line: Option<f32>, height: f32, styled: &StyledTree) -> f32 {
    let line = line.unwrap_or(height);
    // As in Chrome.
    if clips(tree, item.id, styled) { line.min(height).max(0.0) } else { line }
}

/// Where the baseline of `item` is in the grid, as far as it is known before it is placed.
#[inline(never)]
fn baseline_of(tree: &BoxTree, item: &Item, styled: &StyledTree) -> f32 {
    let d = edges_of(tree, item, styled);
    let height = height_in(tree, item, styled).0;
    let down = item.at[Y] + item.offset(Y, item.area[Y] - d.margin_box().height - height);
    down + d.margin.top + line_in(tree, item, item.line, d.border_box().height + height, styled)
}

fn px(v: i64) -> f32 {
    v as f32 / 64.0
}

/// What is around the content of `item`, which has no size here.
// Apart from what nests, as `need`.
#[inline(never)]
fn edges_of(tree: &BoxTree, item: &Item, styled: &StyledTree) -> Dimensions {
    let b = tree.get(item.id);
    b.edges(&style_of(styled, b.style), item.area[X])
}

/// The tracks of an axis with a template and a pattern for the others, and where the `items` are in them.
fn sets(
    of: Axis,
    auto: Option<&Vec<TrackSize>>,
    places: &Places,
    items: &mut [Item],
) -> Vec<(TrackSize, u32)> {
    let Axis { axis, list, explicit, .. } = of;
    let fits = list.and_then(|list| list.repeat.as_ref()).is_some_and(|repeat| repeat.fits);
    let auto = auto.map_or(&[AUTO][..], |sizes| &sizes[..]);
    let (before, count) = (places.before[axis], places.count[axis]);
    // Where each pattern ends, from where it is counted, and whether it is an `auto-fit`. That of the implicit tracks
    // goes on from both ends.
    let mut patterns = vec![(before, before, auto, false)];
    let mut end = before;
    let last = before + explicit;
    for (times, sizes) in list.iter().flat_map(|list| &list.tracks) {
        if end == last {
            break;
        }
        let start = end;
        end = end.saturating_add(of.often(*times).saturating_mul(sizes.len() as u32)).min(last);
        patterns.push((end, start, &sizes[..], fits && *times == 0));
    }
    patterns.push((count, end, auto, false));
    let mut edges: Vec<u32> = patterns.iter().map(|p| p.0).collect();
    // As in Chrome, the tracks that only areas give are apart from those after them.
    edges.extend([0, last]);
    for item in items.iter() {
        edges.extend([item.first[axis], item.first[axis] + item.len[axis]]);
    }
    edges.sort_unstable();
    edges.dedup();
    // How many items begin at each edge, less those that end there.
    let mut begin = vec![0i64; edges.len()];
    for item in items.iter_mut() {
        let edge = |edge: u32| edges.partition_point(|e| *e < edge);
        item.range[axis] = [edge(item.first[axis]), edge(item.first[axis] + item.len[axis])];
        begin[item.range[axis][0]] += 1;
        begin[item.range[axis][1]] -= 1;
    }
    let mut sets = Vec::new();
    // Where each edge is in `sets`.
    let mut at = vec![0];
    let mut patterns = patterns.into_iter();
    let mut pattern = patterns.next();
    let mut holds = 0;
    for (edge, begin) in edges.windows(2).zip(begin) {
        holds += begin;
        while pattern.is_some_and(|p| p.0 <= edge[0]) {
            pattern = patterns.next();
        }
        let Some((_, from, sizes, fits)) = pattern else { break };
        if fits && holds == 0 {
            let none = Breadth::Length(Length::Px(0.0));
            sets.push((TrackSize { min: none, max: none }, 0));
            at.push(sets.len());
            continue;
        }
        let (len, n) = (edge[1] - edge[0], sizes.len() as u32);
        let phase = (i64::from(edge[0]) - i64::from(from)).rem_euclid(i64::from(n)) as u32;
        sets.extend((0..len.min(n)).map(|i| (sizes[((phase + i) % n) as usize], (len - i).div_ceil(n))));
        at.push(sets.len());
    }
    for item in items {
        item.range[axis] = item.range[axis].map(|edge| at[edge]);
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
    let (size, least, limits, mut outside) = if axis == X {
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
    if axis == Y {
        // In Chrome the one above goes without this.
        outside += item.shift;
    }
    Need {
        range: item.range[axis],
        span: item.len[axis],
        least: least.map(units),
        outside: units(outside),
        shift: if axis == Y { units(item.shift) } else { 0 },
        min: units(min),
        max: units(max),
    }
}

/// The content width of `item` in its area.
fn width_in<M: TextMeasurer>(tree: &mut BoxTree, item: &Item, cx: &Cx<M>) -> f32 {
    let (limits, room, height) = limits_across(tree, item, cx.styled);
    let own = match limits.size {
        Some(size) => size,
        None if item.align[X] == AlignItems::Stretch && item.auto_margins[X] == [false; 2] => room,
        // Percentages of its columns count here.
        None if tree.get(item.id).part == Some(TablePart::Table) => table_widths(tree, item.id, false, cx).fit(room),
        None => content_widths(tree, item.id, height, cx).fit(room),
    };
    let width = limits.clamp(own);
    // A table is no narrower than its columns.
    if tree.get(item.id).part == Some(TablePart::Table) {
        width.max(content_widths(tree, item.id, None, cx).min)
    } else {
        width
    }
}

/// The limits of the content width of `item`, what its area leaves for that, and its height as far as `across` knew it.
// Apart from what nests, as `need`.
#[inline(never)]
fn limits_across(tree: &BoxTree, item: &Item, styled: &StyledTree) -> (Limits, f32, Option<f32>) {
    let b = tree.get(item.id);
    let s = style_of(styled, b.style);
    let d = b.edges(&s, item.area[X]);
    let height = height_limits(&s, None, d.border_box().height).known();
    (
        width_limits(&s, Some(item.area[X]), d.border_box().width),
        item.area[X] - d.margin_box().width,
        height.filter(|_| b.kind != BoxKind::AnonymousBlock),
    )
}

/// The content height of `item` in its area, and whether it is given to it and not its own.
// Apart from what nests, as `need`.
#[inline(never)]
fn height_in(tree: &BoxTree, item: &Item, styled: &StyledTree) -> (f32, bool) {
    let b = tree.get(item.id);
    let s = style_of(styled, b.style);
    let d = b.edges(&s, item.area[X]);
    let limits = height_limits(&s, Some(item.area[Y]), d.border_box().height);
    let fills = item.align[Y] == AlignItems::Stretch && item.auto_margins[Y] == [false; 2];
    if fills && s.height == Length::Auto {
        return (limits.clamp(item.area[Y] - d.margin_box().height), true);
    }
    let own = limits.clamp(limits.size.unwrap_or(item.height));
    // A table is no lower than its rows.
    (if b.part == Some(TablePart::Table) { own.max(item.height) } else { own }, false)
}

impl Item {
    /// How far its margin box, which leaves `free` of its area, is from the start of that.
    fn offset(&self, axis: usize, free: f32) -> f32 {
        match (self.auto_margins[axis], self.align[axis]) {
            ([true, true], _) => cut(free.max(0.0) / 2.0),
            ([true, false], _) => free.max(0.0),
            ([false, true], _) => 0.0,
            (_, AlignItems::FlexEnd) => free,
            (_, AlignItems::Center) => cut(free / 2.0),
            (_, AlignItems::Baseline) => self.shift,
            (_, AlignItems::Stretch | AlignItems::FlexStart) => 0.0,
        }
    }
}

/// Lay out `item` in its area of the grid `id`. Returns where its baseline is in the grid.
fn place_item<M: TextMeasurer>(tree: &mut BoxTree, id: BoxId, item: &Item, cx: &Cx<M>) -> f32 {
    let mut given = Given { cb_height: Some(item.area[Y]), ..Given::default() };
    let mut free = item.area;
    if tree.get(item.id).kind == BoxKind::Image {
        // It has its own size.
        let outer = box_size(tree, item.id, item.area[X], given, cx).d.margin_box();
        // `layout_block` heeds its `auto` margins across.
        free[X] = if item.auto_margins[X] == [false; 2] { free[X] - outer.width } else { 0.0 };
        free[Y] -= outer.height;
    } else {
        let width = width_in(tree, item, cx);
        let (height, is_given) = height_in(tree, item, cx.styled);
        let around = edges_of(tree, item, cx.styled).margin_box();
        (given.width, given.height) = (Some(width), is_given.then_some(height));
        free = [free[X] - around.width - width, free[Y] - around.height - height];
    }
    let mut cb = tree.get(id).dimensions;
    let mut down = item.at[Y] + item.offset(Y, free[Y]);
    cb.content.x += item.at[X] + item.offset(X, free[X]);
    (cb.content.width, cb.content.height) = (item.area[X], down);
    let first = layout_block(tree, item.id, cb, given, &mut FloatContext::default(), cx).first;
    let d = tree.get(item.id).dimensions;
    // An `auto-fill` can have more rows in a least height in percent, which was not known when it was measured.
    let left = item.area[Y] - d.margin_box().height;
    if tree.get(item.id).kind != BoxKind::Image && left != free[Y] {
        let moved = item.offset(Y, left) - item.offset(Y, free[Y]);
        translate(tree, item.id, 0.0, moved);
        down += moved;
    }
    move_relative(tree, item.id, item.area[X], given.cb_height, cx.styled);
    down + d.margin.top + line_in(tree, item, first, d.border_box().height, cx.styled)
}
