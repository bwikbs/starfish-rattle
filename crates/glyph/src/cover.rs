//! The coverage of a filled path of any size, by the same signed areas as a glyph's.

/// The most pixels that `cover` takes at once, which need some 21 MB. A larger shape is drawn in bands.
pub const MAX_COVER: usize = 1 << 22;

/// The covered part of each pixel of `area` (left, top, right, bottom), times 255, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct Coverage {
    pub area: [i32; 4],
    pub data: Vec<u8>,
}

/// Fills closed contours, given as lines `[x0, y0, x1, y1]` in px. `None` if none of them is in `clip`,
/// if a value is not finite, or if `clip` has more than `MAX_COVER` pixels.
// shortcut: parts that go around in opposite directions take each other away where they share a pixel, as
// `nonzero` counts the sum of the areas; `merged` of the paint crate leaves only the lines around what is covered.
pub fn cover(lines: &[[f32; 4]], clip: [i32; 4], even_odd: bool) -> Option<Coverage> {
    let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for [x0, y0, x1, y1] in lines {
        if ![x0, y0, x1, y1].iter().all(|v| v.is_finite()) {
            return None;
        }
        bounds[0] = bounds[0].min(x0.min(*x1));
        bounds[1] = bounds[1].min(y0.min(*y1));
        bounds[2] = bounds[2].max(x0.max(*x1));
        bounds[3] = bounds[3].max(y0.max(*y1));
    }
    let size = |[left, top, right, bottom]: [i32; 4]| {
        (left < right && top < bottom).then(|| (right.abs_diff(left) as usize, bottom.abs_diff(top) as usize))
    };
    let is_small = |(w, h): (usize, usize)| w.checked_mul(h).is_some_and(|n| n <= MAX_COVER);
    size(clip).filter(|s| is_small(*s))?;
    // The casts keep what is far away in range.
    let area = [
        clip[0].max(bounds[0].floor() as i32),
        clip[1].max(bounds[1].floor() as i32),
        clip[2].min(bounds[2].ceil() as i32),
        clip[3].min(bounds[3].ceil() as i32),
    ];
    let (width, height) = size(area)?;
    // A line at the right edge also writes to the next cell, and one there to the one after that.
    let stride = width + 2;
    let mut cells = vec![0.0f32; stride * height];
    for line in lines {
        add_cut(&mut cells, *line, area);
    }
    let mut data = vec![0; width * height];
    for (row, covered) in cells.chunks_exact(stride).zip(data.chunks_exact_mut(width)) {
        let mut sum = 0.0f32;
        for (cell, covered) in row.iter().zip(covered) {
            sum += cell;
            let turns = sum.abs();
            let part = if even_odd { 1.0 - (turns - 2.0 * (turns / 2.0).floor() - 1.0).abs() } else { turns.min(1.0) };
            *covered = (part * 255.0 + 0.5) as u8;
        }
    }
    Some(Coverage { area, data })
}

/// Adds what of a line counts in `area`: nothing above, below and to the right of it. What is to the left
/// covers all of its rows, so that goes along the edge.
fn add_cut(cells: &mut [f32], line: [f32; 4], [left, top, right, bottom]: [i32; 4]) {
    // From the corner of the area, and in `f64`: 1e9 less a pixel is no `f32`.
    let [x0, y0, x1, y1] = line.map(f64::from);
    let (x0, x1) = (x0 - left as f64, x1 - left as f64);
    let (y0, y1) = (y0 - top as f64, y1 - top as f64);
    let (width, height) = (right as f64 - left as f64, bottom as f64 - top as f64);
    if y0.max(y1) <= 0.0 || y0.min(y1) >= height || y0 == y1 {
        return;
    }
    let x_at = |y: f64| x0 + (y - y0) * ((x1 - x0) / (y1 - y0));
    let y_at = |x: f64| (y0 + (x - x0) * ((y1 - y0) / (x1 - x0))).clamp(0.0, height);
    let cut = |x: f64, y: f64| if (0.0..=height).contains(&y) { (x, y) } else { (x_at(y.clamp(0.0, height)), y.clamp(0.0, height)) };
    let (from, to) = (cut(x0, y0), cut(x1, y1));
    let mut add = |(x0, y0): (f64, f64), (x1, y1): (f64, f64)| {
        add_line(cells, width as usize + 2, (x0.clamp(0.0, width), y0), (x1.clamp(0.0, width), y1));
    };
    // The part within the edges, and those before and after it.
    let mut at = from;
    let (enter, leave) = if from.0 <= to.0 { (0.0, width) } else { (width, 0.0) };
    for edge in [enter, leave] {
        if (at.0 < edge && edge < to.0) || (to.0 < edge && edge < at.0) {
            let next = (edge, y_at(edge));
            add(at, next);
            at = next;
        }
    }
    add(at, to);
}

/// Adds a line that is inside of the area, row by row. `Accumulator::line` does not do for it: it sums up its steps in
/// `f32`, and where the middle of one rounds to the next pixel, as on a side that is almost upright, it is a pixel off.
fn add_line(cells: &mut [f32], stride: usize, from: (f64, f64), to: (f64, f64)) {
    if from.1 == to.1 {
        return;
    }
    let (way, top, bottom) = if from.1 < to.1 { (1.0, from, to) } else { (-1.0, to, from) };
    let slope = (bottom.0 - top.0) / (bottom.1 - top.1);
    let (least, most) = (top.0.min(bottom.0), top.0.max(bottom.0));
    let (mut x, mut y) = top;
    // Above the end of the line, which is at most that of the cells, so this row is one of them.
    let first = top.1 as usize;
    // rattle: `skip` steps through each row above the line there, which takes seconds for many short lines far down.
    let rows = (first..bottom.1.ceil() as usize).zip(cells[first * stride..].chunks_exact_mut(stride));
    for (row, cells) in rows {
        let next_y = bottom.1.min(row as f64 + 1.0);
        let next_x = (top.0 + (next_y - top.1) * slope).clamp(least, most);
        let (mut left, right) = (x.min(next_x), x.max(next_x));
        let height = way * (next_y - y);
        let mut add = |cell: usize, height: f64, twice_middle: f64| {
            let after = height * (twice_middle * 0.5 - cell as f64);
            if let Some([a, b]) = cells.get_mut(cell..).and_then(|c| c.first_chunk_mut::<2>()) {
                *a += (height - after) as f32;
                *b += after as f32;
            }
        };
        let mut cell = left as usize;
        if right > cell as f64 + 1.0 {
            let slant = height / (right - left);
            while left < right {
                let end = right.min(cell as f64 + 1.0);
                add(cell, slant * (end - left), left + end);
                (left, cell) = (end, cell + 1);
            }
        } else {
            // Most rows of a long line.
            add(cell, height, left + right);
        }
        (x, y) = (next_x, next_y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn polygon(points: &[(f32, f32)]) -> Vec<[f32; 4]> {
        (0..points.len()).map(|i| (points[i], points[(i + 1) % points.len()])).map(|(a, b)| [a.0, a.1, b.0, b.1]).collect()
    }

    fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<[f32; 4]> {
        polygon(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
    }

    const CLIP: [i32; 4] = [0, 0, 40, 30];

    /// All of `CLIP`, with 0 where `cover` has nothing.
    fn page(lines: &[[f32; 4]], even_odd: bool) -> Vec<u8> {
        placed(cover(lines, CLIP, even_odd))
    }

    fn placed(c: Option<Coverage>) -> Vec<u8> {
        let mut out = vec![0; 40 * 30];
        if let Some(Coverage { area: [left, top, right, bottom], data }) = c {
            let mut data = data.into_iter();
            for y in top..bottom {
                for x in left..right {
                    out[(y * 40 + x) as usize] = data.next().unwrap();
                }
            }
            assert_eq!(data.next(), None);
        }
        out
    }

    /// The part of each pixel of `CLIP` that a path covers, by the exact crossings of 64 rows in each.
    fn sampled(lines: &[[f32; 4]], even_odd: bool) -> Vec<f64> {
        let mut out = vec![0.0; 40 * 30];
        for row in 0..30 * 64 {
            let y = (row as f64 + 0.5) / 64.0;
            let mut hits: Vec<(f64, i32)> = Vec::new();
            for l in lines {
                let [x0, y0, x1, y1] = l.map(f64::from);
                if (y0 <= y) != (y1 <= y) {
                    hits.push((x0 + (y - y0) * (x1 - x0) / (y1 - y0), if y0 < y1 { 1 } else { -1 }));
                }
            }
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut turns = 0;
            for pair in hits.windows(2) {
                turns += pair[0].1;
                if if even_odd { turns % 2 == 0 } else { turns == 0 } {
                    continue;
                }
                let (from, to) = (pair[0].0.clamp(0.0, 40.0), pair[1].0.clamp(0.0, 40.0));
                for x in from as usize..(to.ceil() as usize).min(40) {
                    let part = to.min(x as f64 + 1.0) - from.max(x as f64);
                    out[row / 64 * 40 + x] += part.max(0.0) * 255.0 / 64.0;
                }
            }
        }
        out
    }

    fn assert_near(got: &[u8], want: &[f64], most: f64, what: &str) {
        for (i, (g, w)) in got.iter().zip(want).enumerate() {
            assert!((*g as f64 - w).abs() <= most, "{what}: {g}, not {w}, at {}, {}", i % 40, i / 40);
        }
    }

    #[test]
    fn a_rect_covers_its_share_of_each_pixel() {
        for lines in [rect(1.0, 0.25, 3.5, 2.0), rect(3.5, 0.25, 1.0, 2.0)] {
            let want = Coverage { area: [1, 0, 4, 2], data: vec![191, 191, 96, 255, 255, 128] };
            assert_eq!(cover(&lines, CLIP, false), Some(want.clone()));
            assert_eq!(cover(&lines, CLIP, true), Some(want));
        }
    }

    #[test]
    fn the_two_rules() {
        // A square in another that goes the same way, or the other way around.
        let inner = rect(10.0, 10.0, 20.0, 20.0);
        let hole: Vec<[f32; 4]> = inner.iter().map(|[a, b, c, d]| [*c, *d, *a, *b]).collect();
        let at = |inner: &[[f32; 4]], even_odd: bool| page(&[&rect(5.0, 5.0, 30.0, 25.0), inner].concat(), even_odd)[15 * 40 + 15];
        assert_eq!([at(&inner, false), at(&inner, true), at(&hole, false), at(&hole, true)], [255, 0, 0, 0]);
        // Three times is odd, and half of it is half.
        let thrice = [rect(5.0, 5.0, 8.5, 9.0), rect(5.0, 5.0, 8.5, 9.0), rect(5.0, 5.0, 8.5, 9.0)].concat();
        assert_eq!((page(&thrice, true)[6 * 40 + 5], page(&thrice, true)[6 * 40 + 8]), (255, 128));
        assert_eq!(page(&thrice, false)[6 * 40 + 8], 255);
    }

    #[test]
    fn what_is_outside_changes_nothing_inside() {
        for far in [1e3, 1e9, 1e10, 3e38] {
            for (lines, name) in [
                (rect(-far, -far, far, far), "all around"),
                (rect(-far, 10.0, far, 20.0), "a band across"),
                (rect(10.0, -far, 20.0, far), "a band down"),
                (rect(-far, 5.0, 20.5, far), "a corner"),
                (rect(20.5, -far, far, 9.0), "the other one"),
            ] {
                let near: Vec<[f32; 4]> = lines.iter().map(|l| l.map(|v| v.clamp(-50.0, 50.0))).collect();
                assert_eq!(page(&lines, false), page(&near, false), "{name} {far}");
                assert!(page(&lines, true).contains(&255), "{name} {far}");
            }
        }
        // Lines that cross the edges at an angle, some of them twice.
        for points in [
            &[(-35.0, 3.0), (90.0, 14.0), (-20.0, 28.5)][..],
            &[(20.0, -40.0), (71.0, 22.0), (12.0, 80.0), (-33.0, 9.0)],
            &[(-10.0, -10.0), (50.0, 40.0), (50.0, -10.0), (-10.0, 40.0)],
            &[(41.0, -5.0), (60.0, 15.0), (39.5, 31.0)],
        ] {
            let lines = polygon(points);
            // Each pixel that a line goes through is off by the half of a sampled row at most.
            assert_near(&page(&lines, false), &sampled(&lines, false), 3.0, "slanted");
        }
    }

    #[test]
    fn parts_of_a_clip_are_as_the_whole() {
        let star = polygon(&[(20.2, -4.0), (31.1, 36.3), (-3.0, 11.4), (44.0, 12.1), (9.0, 33.7)]);
        for even_odd in [false, true] {
            let whole = page(&star, even_odd);
            for edge in [1, 7, 12, 29] {
                let [above, below, before, after] =
                    [[0, 0, 40, edge], [0, edge, 40, 30], [0, 0, edge, 30], [edge, 0, 40, 30]].map(|c| placed(cover(&star, c, even_odd)));
                for parts in [[above, below], [before, after]] {
                    for i in 0..whole.len() {
                        // The places of the lines are rounded from another corner.
                        assert!((parts[0][i] + parts[1][i]).abs_diff(whole[i]) <= 1, "{edge} at {}, {}", i % 40, i / 40);
                    }
                }
            }
        }
    }

    #[test]
    fn sides_that_are_nearly_upright() {
        // Four relative sides that come back to 2.9999998, and `z` that goes on to 3.
        let (x, right) = (3.0f32, 3.0f32 + 5.73);
        let back = right - 5.73;
        assert!(back < x);
        let lines = polygon(&[(x, 2.87), (right, 2.87), (right, 12.37), (back, 12.37), (back, 2.87)]);
        assert_eq!([2, 3].map(|x| page(&lines, false)[5 * 40 + x]), [0, 255]);

        // The right side of a shape from 0, off by some float steps or a little more, to, from and over the edge of a pixel.
        let mut wrong = Vec::new();
        for x in [1.0f32, 3.0, 64.0, 1000.0, 4095.0] {
            let step = f32::from_bits(x.to_bits() + 1) - x;
            for off in [step, 2.0 * step, 3.0 * step, 1.0 / 600.0, 1.0 / 500.0, 1.0 / 300.0, 1.0 / 60.0, 1.0 / 9.0] {
                for (above, below) in [(x - off, x), (x, x - off), (x + off, x), (x, x + off), (x - off, x + off)] {
                    for (top, bottom) in [(0.0, 1.0), (0.25, 9.5), (-7.0, 131.0), (-900.0, 310.5)] {
                        let lines = polygon(&[(0.0, top as f32), (above, top as f32), (below, bottom as f32), (0.0, bottom as f32)]);
                        // From the start, where the numbers are large, and from just before the side.
                        for left in [0, x as i32 - 1] {
                            let c = cover(&lines, [left, 0, x as i32 + 2, 140], false).unwrap();
                            let width = (c.area[2] - c.area[0]) as usize;
                            for (row, covered) in c.data.chunks_exact(width).enumerate() {
                                for pixel in x as i32 - 1..c.area[2] {
                                    let share = |i: i32| {
                                        let y = (row as f64) + (i as f64 + 0.5) / 32.0;
                                        let side = above as f64 + (y - top) * (below as f64 - above as f64) / (bottom - top);
                                        if y > top && y < bottom { (side - pixel as f64).clamp(0.0, 1.0) } else { 0.0 }
                                    };
                                    let want = (0..32).map(share).sum::<f64>() / 32.0 * 255.0;
                                    let got = covered[(pixel - c.area[0]) as usize] as f64;
                                    if (got - want).abs() > 9.0 {
                                        wrong.push((x, off, above, below, top, bottom, left, row, pixel, got, want));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} wrong, such as {:?}", wrong.len(), &wrong[..wrong.len().min(6)]);
    }

    #[test]
    fn a_long_line_ends_where_it_should() {
        // The end of a line of thousands of pixels, in the whole and in a clip where little is before it.
        let lines = polygon(&[(0.3, 0.2), (3999.1, 777.7), (0.3, 777.7)]);
        let (whole, end) = (cover(&lines, [0, 0, 4000, 800], false).unwrap(), cover(&lines, [3900, 750, 4000, 800], false).unwrap());
        let at = |c: &Coverage, x: i32, y: i32| {
            let [left, top, right, bottom] = c.area;
            if x < left || x >= right || y < top || y >= bottom { 0 } else { c.data[((y - top) * (right - left) + x - left) as usize] }
        };
        let off = |x: i32, y: i32| at(&whole, x, y).abs_diff(at(&end, x, y));
        let most = (750..800).flat_map(|y| (3900..4000).map(move |x| (x, y))).map(|(x, y)| off(x, y)).max();
        assert!(most <= Some(1), "{most:?}");
    }

    #[test]
    fn nothing_to_cover() {
        let square = rect(5.0, 5.0, 9.0, 9.0);
        assert_eq!(cover(&[], CLIP, false), None);
        assert_eq!(cover(&square, [9, 0, 40, 30], false), None);
        assert_eq!(cover(&square, [0, 9, 40, 30], false), None);
        for clip in [[5, 5, 5, 9], [9, 5, 5, 9], [i32::MIN, i32::MIN, i32::MAX, i32::MAX], [0, 0, 4096, 1025]] {
            assert_eq!(cover(&square, clip, false), None, "{clip:?}");
        }
        assert!(cover(&square, [0, 0, 4096, 1024], false).is_some());
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for i in 0..4 {
                let mut lines = square.clone();
                lines[1][i] = bad;
                assert_eq!(cover(&lines, CLIP, false), None);
            }
        }
    }

    #[test]
    fn random_paths_are_covered_by_their_area() {
        let mut seed = 1u32;
        let mut next = |most: f32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            ((seed >> 8) as f32 / (1 << 24) as f32) * most
        };
        for round in 0..200 {
            // On the grid, near it and anywhere, in the clip and far out of it.
            let (span, step) = ([50.0, 90.0, 1e5][round % 3], [1.0, 0.25, 1e-3, 1e-6][round % 4]);
            let points: Vec<(f32, f32)> = (0..3 + round % 6)
                .map(|_| (next(span) - (span - 40.0) / 2.0, next(span) - (span - 30.0) / 2.0))
                .map(|(x, y)| ((x / step).round() * step, (y / step).round() * step))
                .collect();
            let lines = polygon(&points);
            // Not `nonzero`, which has the known limit where lines cross.
            let (got, want) = (page(&lines, true), sampled(&lines, true));
            let wrong = got.iter().zip(&want).filter(|(g, w)| (**g as f64 - **w).abs() > 4.0).count();
            // Where two edges are in one pixel the rules count areas and no places.
            let crossings = lines.len() * lines.len() * 3;
            assert!(wrong <= crossings, "{round}: {wrong} of {points:?}");
        }
    }
}
