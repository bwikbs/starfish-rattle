//! Which tracks the items of a grid are in (CSS Grid 1 §8.3, §8.5), by row and `sparse`.

use starfish_style::{Areas, GridLine, GridStyle, TrackList};

use super::{FEW, MAX_WORK};

/// The most that the spans of the items of a grid have in all along one axis, before that is `FEW`.
// shortcut: the items after that have a span of 1; raise it if a page needs more.
const MAX_SPANS: u32 = 1_000_000;

/// Across and down, what an item asks for: its first track, which can be before the explicit ones, if it says which,
/// and over how many it goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Want {
    pub at: [Option<i32>; 2],
    pub len: [u32; 2],
}

/// What names the lines along an axis, and how many explicit tracks there are.
#[derive(Clone, Copy)]
pub(super) struct Axis<'a> {
    pub axis: usize,
    pub list: Option<&'a TrackList>,
    pub areas: Option<&'a Areas>,
    pub explicit: u32,
}

/// The lines with a name, from 0 and in order.
struct Named<'a> {
    lines: &'a [u32],
    /// That of an area, if it is none of `lines`.
    edge: Option<u32>,
    /// The last explicit one.
    last: i32,
}

impl<'a> Axis<'a> {
    pub(super) fn new(axis: usize, style: &'a GridStyle, limit: u32) -> Axis<'a> {
        let list = if axis == 0 { style.columns.as_deref() } else { style.rows.as_deref() };
        let areas = style.areas.as_deref();
        let tracks = list.map_or(&[][..], |list| &list.tracks[..]).iter();
        let count = tracks.fold(0u32, |n, (times, sizes)| n.saturating_add(times.saturating_mul(sizes.len() as u32)));
        Axis { axis, list, areas, explicit: count.max(areas.map_or(0, |a| a.size[axis])).min(limit) }
    }

    fn named(&self, name: &str) -> Named<'a> {
        let lines = self.list.and_then(|list| list.lines.get(name)).map_or(&[][..], |lines| &lines[..]);
        let side = |suffix: &str, side: usize| {
            let area = self.areas?.lines.get(name.strip_suffix(suffix)?)?;
            Some(area[self.axis][side])
        };
        let edge = side("-start", 0).or_else(|| side("-end", 1));
        Named { lines, edge: edge.filter(|e| lines.binary_search(e).is_err()), last: self.explicit as i32 }
    }
}

/// After the last explicit line and before the first one, each line has every name (§8.3).
impl Named<'_> {
    /// How many are before `line`.
    fn before(&self, line: i32) -> i32 {
        let edge = self.edge.is_some_and(|e| (e as i32) < line);
        self.lines.partition_point(|l| (*l as i32) < line) as i32 + i32::from(edge)
    }

    fn get(&self, i: i32) -> Option<i32> {
        let mut i = usize::try_from(i).ok()?;
        if let Some(edge) = self.edge {
            let at = self.lines.partition_point(|l| *l < edge);
            if i == at {
                return Some(edge as i32);
            }
            i -= usize::from(i > at);
        }
        self.lines.get(i).map(|l| *l as i32)
    }

    /// The `n`th after `line`.
    fn after(&self, line: i32, n: i32) -> i32 {
        let i = self.before(line + 1) + n - 1;
        let count = self.lines.len() as i32 + i32::from(self.edge.is_some());
        self.get(i).unwrap_or(self.last.max(line) + i + 1 - count)
    }

    /// The `n`th back from `line`.
    fn back(&self, line: i32, n: i32) -> i32 {
        let i = self.before(line) - n;
        self.get(i).unwrap_or(line.min(0) + i)
    }
}

/// The place that two lines give along an axis. No number is above `limit`.
pub(super) fn want(lines: &[GridLine; 2], axis: Axis, limit: u32) -> (Option<i32>, u32) {
    let (last, most) = (axis.explicit as i32, limit as i32);
    let line = |side: usize| {
        let (name, n) = match &lines[side] {
            GridLine::Number(n) => {
                let n = (*n).clamp(-most, most);
                return Some(if n > 0 { n - 1 } else { last + 1 + n });
            }
            GridLine::Name(name, n) => (name, *n),
            _ => return None,
        };
        let edge = if n == 0 { axis.named(&format!("{name}{}", ["-start", "-end"][side])).get(0) } else { None };
        let found = edge.unwrap_or_else(|| match axis.named(name) {
            named if n < 0 => named.back(last + 1, -n),
            named => named.after(-1, n.max(1)),
        });
        Some(found.clamp(-most, most))
    };
    let span = |n: u32| n.min(limit);
    match (line(0), line(1)) {
        (Some(a), Some(b)) => (Some(a.min(b)), a.abs_diff(b).max(1)),
        (Some(a), None) => match &lines[1] {
            GridLine::Span(n) => (Some(a), span(*n)),
            GridLine::SpanName(name, n) => (Some(a), span(axis.named(name).after(a, *n as i32).abs_diff(a))),
            _ => (Some(a), 1),
        },
        (None, Some(b)) => {
            let len = match &lines[0] {
                GridLine::Span(n) => span(*n),
                GridLine::SpanName(name, n) => span(axis.named(name).back(b, *n as i32).abs_diff(b)),
                _ => 1,
            };
            (Some(b - len as i32), len)
        }
        (None, None) => match lines {
            [GridLine::Span(n), _] | [GridLine::Auto, GridLine::Span(n)] => (None, span(*n)),
            _ => (None, 1),
        },
    }
}

/// Where the items are, and the tracks of the grid.
#[derive(Debug, PartialEq)]
pub(super) struct Places {
    /// The first column and row of each item, from the first one of the grid.
    pub at: Vec<[u32; 2]>,
    /// How many tracks are before the explicit ones, and how many there are in all.
    pub before: [u32; 2],
    pub count: [u32; 2],
}

/// Place the items: those with both places, then those with a row, then the others, none before the last one. What
/// makes too much of all spans is cut from `items`. The rows that this goes through are added to `work`.
pub(super) fn place(items: &mut [Want], explicit: [u32; 2], work: &mut usize) -> Places {
    let mut left = [if *work > MAX_WORK { FEW } else { MAX_SPANS }; 2];
    let mut before = [0u32; 2];
    for w in items.iter_mut() {
        for axis in 0..2 {
            if w.len[axis] > left[axis] {
                w.len[axis] = 1;
            } else {
                left[axis] -= w.len[axis];
            }
            before[axis] = before[axis].max(w.at[axis].map_or(0, |at| at.min(0).unsigned_abs()));
        }
    }
    let first = |w: &Want, axis: usize| w.at[axis].map(|at| at.saturating_add_unsigned(before[axis]).max(0) as u32);
    let mut taken = Taken { rows: Vec::new(), columns: explicit[0] + before[0], work };
    let mut out = vec![[0u32; 2]; items.len()];
    for (w, out) in items.iter().zip(&mut out) {
        if let (Some(c), Some(r)) = (first(w, 0), first(w, 1)) {
            *out = [c, r];
            taken.take(*out, w.len);
        }
        taken.columns = taken.columns.max(first(w, 0).unwrap_or(0) + w.len[0]);
    }
    // For each row, where the last item that was placed in it by its row ends.
    let mut from: Vec<u32> = Vec::new();
    for (w, out) in items.iter().zip(&mut out) {
        if let (None, Some(r)) = (first(w, 0), first(w, 1)) {
            if from.len() <= r as usize {
                from.resize(r as usize + 1, 0);
            }
            let mut c = from[r as usize];
            while let Some((_, end)) = taken.hit([c, r], w.len) {
                c = end;
            }
            from[r as usize] = c + w.len[0];
            *out = [c, r];
            taken.take(*out, w.len);
            taken.columns = taken.columns.max(c + w.len[0]);
        }
    }
    let (mut c, mut r) = (0u32, 0u32);
    for (w, out) in items.iter().zip(&mut out) {
        match (first(w, 0), first(w, 1)) {
            (Some(at), None) => {
                if at < c {
                    r += 1;
                }
                c = at;
                while let Some((row, _)) = taken.hit([c, r], w.len) {
                    r = row + 1;
                }
            }
            (None, None) => {
                // The least row with something in the way of a column: if all columns have been tried, there is no
                // place above it.
                let (mut least, mut whole) = (u32::MAX, c == 0);
                loop {
                    if c + w.len[0] > taken.columns {
                        r = if whole && least != u32::MAX { least + 1 } else { r + 1 };
                        (c, least, whole) = (0, u32::MAX, true);
                    }
                    let Some((row, end)) = taken.hit([c, r], w.len) else { break };
                    least = least.min(row);
                    c = end;
                }
            }
            _ => continue,
        }
        *out = [c, r];
        taken.take(*out, w.len);
    }
    let rows = (taken.rows.len() as u32).max(explicit[1] + before[1]);
    Places { at: out, before, count: [taken.columns, rows] }
}

/// The taken cells: for each row the ranges of columns, in order. Those that touch are one.
struct Taken<'a> {
    rows: Vec<Vec<(u32, u32)>>,
    /// How many columns there are so far.
    columns: u32,
    /// How many rows have been gone through on the page.
    work: &'a mut usize,
}

impl Taken<'_> {
    /// The lowest row of the area in which something is in the way, and where that ends. After too much work, the last
    /// row and column of all, so that the next try is behind them.
    fn hit(&mut self, at: [u32; 2], len: [u32; 2]) -> Option<(u32, u32)> {
        let rows = self.rows.len() as u32;
        let last = (at[1] + len[1]).min(rows);
        let hit = (at[1]..last).rev().find_map(|r| {
            *self.work += 1;
            let row = &self.rows[r as usize];
            let first = row.get(row.partition_point(|taken| taken.1 <= at[0]))?;
            (first.0 < at[0] + len[0]).then_some((r, first.1))
        });
        if *self.work > MAX_WORK { hit.map(|_| (rows - 1, self.columns)) } else { hit }
    }

    fn take(&mut self, at: [u32; 2], len: [u32; 2]) {
        let end = (at[1] + len[1]) as usize;
        if self.rows.len() < end {
            self.rows.resize(end, Vec::new());
        }
        for row in &mut self.rows[at[1] as usize..end] {
            let (mut from, mut to) = (at[0], at[0] + len[0]);
            let i = row.partition_point(|taken| taken.1 < from);
            // Those behind it are moved.
            *self.work += 1 + (row.len() - i) / 64;
            let touching = row[i..].iter().take_while(|taken| taken.0 <= to).count();
            for (a, b) in row.drain(i..i + touching) {
                (from, to) = (from.min(a), to.max(b));
            }
            row.insert(i, (from, to));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use GridLine::{Auto, Number, Span};

    /// With three explicit tracks, as measured in Chrome.
    #[test]
    fn lines_give_a_place() {
        for (lines, want_) in [
            ([Auto, Auto], (None, 1)),
            ([Number(5), Auto], (Some(4), 1)),
            ([Number(-1), Auto], (Some(3), 1)),
            ([Number(-5), Auto], (Some(-1), 1)),
            ([Number(1), Number(-1)], (Some(0), 3)),
            ([Number(3), Number(1)], (Some(0), 2)),
            ([Number(2), Number(2)], (Some(1), 1)),
            ([Number(2), Span(2)], (Some(1), 2)),
            ([Span(2), Number(3)], (Some(0), 2)),
            ([Span(2), Number(1)], (Some(-2), 2)),
            ([Auto, Number(3)], (Some(1), 1)),
            ([Span(2), Span(3)], (None, 2)),
            ([Span(2), Auto], (None, 2)),
            ([Auto, Span(3)], (None, 3)),
            // Not above the limit.
            ([Number(5000), Span(5000)], (Some(99), 100)),
            ([Number(-5000), Auto], (Some(-96), 1)),
        ] {
            let axis = Axis { axis: 0, list: None, areas: None, explicit: 3 };
            assert_eq!(want(&lines, axis, 100), want_, "{lines:?}");
        }
        // Nor are those that a name gives.
        let list = TrackList { tracks: vec![], lines: [("a".to_string(), vec![0, 200])].into() };
        let axis = Axis { axis: 0, list: Some(&list), areas: None, explicit: 100 };
        for (lines, want_) in [
            ([GridLine::Name("a".into(), 2), Auto], (Some(100), 1)),
            ([GridLine::Name("b".into(), 5000), Auto], (Some(100), 1)),
            ([GridLine::Name("b".into(), -5000), Auto], (Some(-100), 1)),
            ([Number(1), GridLine::SpanName("b".into(), 5000)], (Some(0), 100)),
            ([GridLine::SpanName("b".into(), 5000), Number(1)], (Some(-100), 100)),
        ] {
            assert_eq!(want(&lines, axis, 100), want_, "{lines:?}");
        }
    }

    /// One cell after the other.
    fn place_slowly(items: &[Want], explicit: [u32; 2]) -> Vec<[u32; 2]> {
        let before = [0, 1].map(|axis| items.iter().map(|w| -w.at[axis].unwrap_or(0)).max().unwrap_or(0).max(0));
        let at = |w: &Want, axis: usize| w.at[axis].map(|at| (at + before[axis]) as usize);
        let len = |w: &Want| w.len.map(|n| n as usize);
        let mut cells = vec![vec![false; 99]; 999];
        let free = |cells: &[Vec<bool>], [x, y]: [usize; 2], [w, h]: [usize; 2]| {
            cells[y..y + h].iter().all(|row| row[x..x + w].iter().all(|cell| !cell))
        };
        let mut out = vec![[0u32; 2]; items.len()];
        let mut columns = explicit[0] as usize + before[0] as usize;
        let mut from = [0usize; 99];
        for step in 0..3 {
            let (mut x, mut y) = (0, 0);
            for (i, w) in items.iter().enumerate() {
                let place = match (step, at(w, 0), at(w, 1)) {
                    (0, Some(x), Some(y)) => [x, y],
                    (1, None, Some(y)) => {
                        while !free(&cells, [from[y], y], len(w)) {
                            from[y] += 1;
                        }
                        [from[y], y]
                    }
                    (2, Some(to), None) => {
                        y += usize::from(to < x);
                        x = to;
                        while !free(&cells, [x, y], len(w)) {
                            y += 1;
                        }
                        [x, y]
                    }
                    (2, None, None) => {
                        while x + len(w)[0] > columns || !free(&cells, [x, y], len(w)) {
                            x += 1;
                            if x + len(w)[0] > columns {
                                (x, y) = (0, y + 1);
                            }
                        }
                        [x, y]
                    }
                    _ => continue,
                };
                out[i] = place.map(|n| n as u32);
                columns = columns.max(place[0] + len(w)[0]);
                for row in &mut cells[place[1]..place[1] + len(w)[1]] {
                    row[place[0]..place[0] + len(w)[0]].fill(true);
                }
            }
            // Before the last step, that of a column counts too.
            columns = items.iter().map(|w| at(w, 0).unwrap_or(0) + len(w)[0]).max().unwrap_or(0).max(columns);
        }
        out
    }

    #[test]
    fn items_are_where_a_search_of_each_cell_puts_them() {
        let mut seed = 7u32;
        let mut next = |n: u32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) % n
        };
        for _ in 0..1000 {
            let explicit = [next(6), next(4)];
            let mut items = Vec::new();
            for _ in 0..next(24) {
                let mut at = || (next(3) == 0).then(|| next(9) as i32 - 2);
                let at = [at(), at()];
                items.push(Want { at, len: [1 + next(3) * next(2), 1 + next(3) * next(2)] });
            }
            let want = place_slowly(&items, explicit);
            let got = place(&mut items, explicit, &mut 0);
            assert_eq!(got.at, want, "{items:?} {explicit:?}");
            for axis in 0..2 {
                let ends = items.iter().zip(&got.at).map(|(w, at)| at[axis] + w.len[axis]);
                assert_eq!(got.count[axis], ends.max().unwrap_or(0).max(explicit[axis] + got.before[axis]));
            }
        }
    }

    #[test]
    fn spans_are_cut_when_there_are_too_many() {
        let wide = Want { at: [None; 2], len: [2, 10_000] };
        let mut items = vec![wide; 101];
        let got = place(&mut items, [2, 0], &mut 0);
        assert_eq!((items[99].len, items[100].len), ([2, 10_000], [2, 1]));
        assert_eq!((got.at[100], got.count), ([0, 1_000_000], [2, 1_000_001]));
    }

    /// Many items and what is in their way. A search of each cell, or of each item, does not end.
    #[test]
    fn many_items_take_no_time() {
        let n = 100_000u32;
        let of = |at: [Option<i32>; 2], len: [u32; 2]| Want { at, len };
        let some = |n: u32| Some(n as i32);
        let cell = |c: u32, r: u32| of([some(c), some(r)], [1; 2]);
        let cases: [(&str, u32, Vec<Want>); 7] = [
            ("auto", 3, vec![of([None; 2], [1; 2]); n as usize]),
            ("in a row", 3, vec![of([None, Some(0)], [1; 2]); n as usize]),
            ("tall", 1000, (0..1000).map(|i| of([None; 2], [1 + i % 3, 1000 - i % 7])).collect()),
            (
                "stairs",
                1000,
                (0..n)
                    .map(|i| match i < 20_000 {
                        true => of([some(i * 7 % 1000), some(i % 1000)], [1, 1 + i % 40]),
                        false => of([None; 2], [2 + i % 2, 1 + i % 7]),
                    })
                    .collect(),
            ),
            (
                "holes",
                1000,
                (0..n)
                    .map(|i| match i < 50_000 {
                        true => of([some(i % 500 * 2), some(i / 500)], [1; 2]),
                        false => of([None; 2], [2, 10]),
                    })
                    .collect(),
            ),
            (
                "a hole in each row",
                6000,
                (0..9000)
                    .map(|i| cell(i % 3000 * 2 + 1, i))
                    .chain([of([None, Some(0)], [2, 3000]), of([None; 2], [2, 3000])])
                    .collect(),
            ),
            (
                "tall over a row",
                1,
                (0..5000).map(|i| cell(i * 2, 200)).chain((0..200).map(|i| of([None, some(i)], [2, 5000]))).collect(),
            ),
        ];
        for (name, columns, mut items) in cases {
            let start = std::time::Instant::now();
            place(&mut items, [columns, 0], &mut 0);
            assert!(start.elapsed().as_secs() < 10, "{name}: {:?}", start.elapsed());
        }
    }

    /// Then each item is behind those before it, if its first place is not free.
    #[test]
    fn too_much_work_ends_the_search() {
        let of = |at: [Option<i32>; 2], len: [u32; 2]| Want { at, len };
        let mut items = vec![
            of([Some(1), Some(1)], [1; 2]),
            of([Some(2), Some(4)], [1; 2]),
            of([None, Some(1)], [2, 1]),
            of([None, Some(1)], [2, 1]),
            of([Some(1), None], [1, 2]),
            of([None; 2], [2, 1]),
            of([None; 2], [2, 2]),
        ];
        let free = place(&mut items, [3, 0], &mut 0);
        assert_eq!(free.at, [[1, 1], [2, 4], [2, 1], [4, 1], [1, 2], [2, 2], [4, 2]]);
        let mut work = MAX_WORK;
        let got = place(&mut items, [3, 0], &mut work);
        assert_eq!(got.at, [[1, 1], [2, 4], [3, 1], [5, 1], [1, 5], [0, 7], [0, 8]]);
        assert_eq!(got.count, [7, 10]);
        // The spans, too, are few in all by now.
        let mut items = vec![of([None; 2], [1, 60]); 2];
        assert_eq!(place(&mut items, [1, 0], &mut work).count, [1, 61]);

        work = 0;
        place(&mut vec![of([None; 2], [1; 2]); 10_000], [3, 0], &mut work);
        assert!(work < 40_000, "{work}");
    }
}
