// Ported from starfish-rs crates/paint/src/glyph.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
// That file is a port of fontdue 0.9.3 (MIT, Copyright (c) 2019 Joe C (mooman219)).
//! Rasterises one glyph from its outline. The order of the float operations is part of the result:
//! the coverage is fontdue's, byte for byte.

mod cover;

pub use cover::{Coverage, MAX_COVER, cover};

/// A glyph's 8-bit coverage mask and its place relative to the pen origin on the baseline.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphBitmap {
    pub width: usize,
    pub height: usize,
    /// x of the mask's left edge (right is +).
    pub left: i32,
    /// From the baseline up to the mask's top edge (up is +).
    pub top: i32,
    /// In px: `px / units_per_em * advance_units`.
    pub advance: f32,
    /// `width * height` values, row by row.
    pub coverage: Vec<u8>,
}

/// The size (px per em) curves are flattened for, and how far (px, twice) a
/// chord may be off: `fontdue`'s default `FontSettings::scale`.
const FLATTEN_PX: f32 = 40.0;
const FLATTEN_ERROR: f32 = 3.0;

/// The widest and highest mask, so that a broken font cannot ask for more memory than there is.
/// shortcut: a larger glyph is not drawn; tile it if text above 4096 px has to be.
const MAX_SIDE: usize = 16384;

/// The most lines of an outline that is drawn: a broken font can ask for a thousand per curve.
/// A glyph has at most 65535 points, and those of real fonts flatten to some 3000 lines.
const MAX_LINES: usize = 1 << 17;

/// The longest outline (em, along x plus along y) and the largest box (em²) that are drawn, as the
/// time a glyph takes grows with both. In real fonts they reach some 62 and 11.
const MAX_LENGTH: f32 = 2048.0;
const MAX_AREA: f32 = 8192.0;

/// `v` less its whole part; unlike `f32::fract`, `-0.0` stays `-0.0`, which
/// `rasterize` (as `fontdue`) tells from `0.0`.
fn fract(v: f32) -> f32 {
    v - v as i32 as f32
}

#[derive(Copy, Clone, PartialEq, Default)]
struct Point {
    x: f32,
    y: f32,
}

/// A flattened outline edge and what stepping through its pixels needs.
struct Line {
    from: Point,
    to: Point,
    /// 1 where a whole coordinate belongs to the pixel before it: start x / y
    /// when the line goes backwards, end x / y when it goes forwards.
    nudge: [u32; 4],
    /// From the start pixel to the first pixel border crossed.
    first: [f32; 2],
    /// Both ends at the same x in the outline (before `place` rounds).
    vertical: bool,
}

impl Line {
    fn new(from: Point, to: Point, vertical: bool) -> Line {
        let start = |a: f32, b: f32| if b >= a { (0, 1.0) } else { (1, 0.0) };
        let ((nx, fx), (ny, fy)) = (start(from.x, to.x), start(from.y, to.y));
        let nudge = [nx, ny, (to.x > from.x) as u32, (to.y > from.y) as u32];
        Line { from, to, nudge, first: [fx, fy], vertical }
    }
}

/// Collects an outline as lines, in font units; curves are flattened.
pub struct Outline {
    units_per_em: f32,
    lines: Vec<Line>,
    min: Point,
    max: Point,
    start: Point,
    at: Point,
    area: f32,
    max_area: f32,
    /// How far the lines go along x and along y, together.
    length: f32,
}

impl Outline {
    pub fn new(units_per_em: u16) -> Outline {
        let units_per_em = units_per_em as f32;
        Outline {
            units_per_em,
            lines: Vec::new(),
            min: Point { x: f32::MAX, y: f32::MAX },
            max: Point { x: f32::MIN, y: f32::MIN },
            start: Point::default(),
            at: Point::default(),
            area: 0.0,
            max_area: FLATTEN_ERROR * 2.0 * (units_per_em / FLATTEN_PX),
            length: 0.0,
        }
    }

    /// How many lines there are, and how many pixels they cross at `px` pixels per em.
    pub fn work(&self, px: f32) -> (usize, usize) {
        (self.lines.len(), (self.length * px / self.units_per_em) as usize)
    }

    fn has_too_many_lines(&self) -> bool {
        self.lines.len() > MAX_LINES
    }

    fn push(&mut self, a: Point, b: Point) {
        // Horizontal lines cover nothing; only exactly equal counts.
        if a.y.to_bits() == b.y.to_bits() || self.has_too_many_lines() {
            return;
        }
        self.area += (b.y - a.y) * (b.x + a.x);
        self.length += (b.x - a.x).abs() + (b.y - a.y).abs();
        self.lines.push(Line::new(a, b, a.x.to_bits() == b.x.to_bits()));
        for p in [a, b] {
            self.min = Point { x: self.min.x.min(p.x), y: self.min.y.min(p.y) };
            self.max = Point { x: self.max.x.max(p.x), y: self.max.y.max(p.y) };
        }
    }

    /// Flatten `curve` (its point at `t`) from the current point to `end`.
    fn flatten(&mut self, end: Point, curve: impl Fn(f32) -> Point) {
        let mut stack = vec![(self.at, 0.0, end, 1.0)];
        while let Some((a, at, c, ct)) = stack.pop() {
            if self.has_too_many_lines() {
                break;
            }
            let bt = (at + ct) * 0.5;
            let b = curve(bt);
            // Twice the area of the triangle a-b-c.
            let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
            if area.abs() > self.max_area {
                stack.push((a, at, b, bt));
                stack.push((b, bt, c, ct));
            } else {
                self.push(a, c);
            }
        }
        self.at = end;
    }

    /// Move the box's top left to the origin, y down, every contour wound
    /// the same way.
    fn place(&mut self) {
        if self.lines.is_empty() {
            (self.min, self.max) = (Point::default(), Point::default());
        }
        let (min, max, reverse) = (self.min, self.max, self.area > 0.0);
        let map = |p: Point| Point { x: p.x - min.x, y: (p.y - max.y).abs() };
        for l in &mut self.lines {
            let (a, b) = if reverse { (l.to, l.from) } else { (l.from, l.to) };
            *l = Line::new(map(a), map(b), l.vertical);
        }
    }

    pub fn move_to(&mut self, x: f32, y: f32) {
        self.start = Point { x, y };
        self.at = self.start;
    }

    pub fn line_to(&mut self, x: f32, y: f32) {
        let next = Point { x, y };
        self.push(self.at, next);
        self.at = next;
    }

    pub fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (p, end) = (self.at, Point { x, y });
        self.flatten(end, |t| {
            let tm = 1.0 - t;
            let (a, b, c) = (tm * tm, 2.0 * tm * t, t * t);
            Point { x: a * p.x + b * x1 + c * x, y: a * p.y + b * y1 + c * y }
        });
    }

    pub fn close(&mut self) {
        if self.start != self.at {
            self.push(self.at, self.start);
        }
        self.at = self.start;
    }
}

/// Signed-area accumulation buffer: each cell holds the change of coverage
/// at its pixel; the running sum along the rows is the coverage.
struct Accumulator {
    width: f32,
    cells: Vec<f32>,
}

impl Accumulator {
    fn add(&mut self, index: i32, height: f32, mid_x: f32) {
        // A negative index wraps to one past any buffer: not drawn.
        let pair = self.cells.get_mut(index as usize..).and_then(|c| c.first_chunk_mut::<2>());
        if let Some([a, b]) = pair {
            let m = height * mid_x;
            *a += height - m;
            *b += m;
        }
    }

    /// Add the line `l` scaled by `scale` and moved by `(ox, oy)`.
    fn line(&mut self, l: &Line, scale: f32, ox: f32, oy: f32) {
        let (x0, y0) = (l.from.x * scale + ox, l.from.y * scale + oy);
        let (x1, y1) = (l.to.x * scale + ox, l.to.y * scale + oy);
        // The pixel of each end: one ulp down where `nudge` says so.
        let cell = |v: f32, nudge: u32| f32::from_bits(v.to_bits().wrapping_sub(nudge)) as i32 as f32;
        let (start_x, start_y) = (cell(x0, l.nudge[0]), cell(y0, l.nudge[1]));
        let (end_x, end_y) = (cell(x1, l.nudge[2]), cell(y1, l.nudge[3]));
        let (mut target_x, mut target_y) = (start_x + l.first[0], start_y + l.first[1]);
        let index = |x: f32, y: f32| (x + y * self.width) as i32;
        let (mut at, end) = (index(start_x, start_y), index(end_x, end_y));
        let (dx, dy) = (l.to.x - l.from.x, l.to.y - l.from.y);
        let row = self.width as i32;

        if l.vertical {
            let sy = 1f32.copysign(y1 - y0);
            let mid_x = fract(x0);
            let mut y_prev = y0;
            for _ in 0..(start_y - end_y).abs() as i32 {
                self.add(at, y_prev - target_y, mid_x);
                at += if sy < 0.0 { -row } else { row };
                y_prev = target_y;
                target_y += sy;
            }
            self.add(end, y_prev - y1, mid_x);
            return;
        }

        // Per unit of the outline first, then scaled: the order of the
        // roundings is part of the result.
        let tdx = (if dx == 0.0 { f32::MAX } else { 1.0 / dx }) * (1.0 / scale);
        let tdy = 1.0 / dy * (1.0 / scale);
        let (dx, dy) = (dx * scale, dy * scale);
        let (sx, sy) = (1f32.copysign(tdx), 1f32.copysign(tdy));
        let mut tmx = tdx * (target_x - x0);
        let mut tmy = tdy * (target_y - y0);
        let (tdx, tdy) = (tdx.abs(), tdy.abs());
        let (mut x_prev, mut y_prev) = (x0, y0);
        for _ in 0..((start_x - end_x).abs() + (start_y - end_y).abs()) as i32 {
            let (here, x_next, y_next) = (at, target_x, target_y);
            let (x_next, y_next) = if tmx < tmy {
                let y = tmx * dy + y0;
                tmx += tdx;
                target_x += sx;
                at += sx as i32;
                (x_next, y)
            } else {
                let x = tmy * dx + x0;
                tmy += tdy;
                target_y += sy;
                at += if sy < 0.0 { -row } else { row };
                (x, y_next)
            };
            self.add(here, y_prev - y_next, fract((x_prev + x_next) / 2.0));
            (x_prev, y_prev) = (x_next, y_next);
        }
        self.add(end, y_prev - y1, fract((x_prev + x1) / 2.0));
    }

    /// The coverage of the first `len` cells, summed four at a time as
    /// `fontdue`'s SSE2 path does (float addition is not associative).
    fn coverage(&self, len: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(len + 3);
        let mut sum = 0.0;
        for c in self.cells.chunks_exact(4) {
            let (b, c_, d) = (c[1] + c[0], c[2] + c[1], c[3] + c[2]);
            let x = [c[0] + sum, b + sum, (c_ + c[0]) + sum, (d + b) + sum];
            out.extend(x.map(|v| (v * 255.9).abs() as u8));
            sum = x[3];
        }
        out.truncate(len);
        out
    }
}

/// Rasterise `outline` at `px` pixels per em. `px <= 0` and an outline without lines (space) give
/// an empty mask, the latter with its advance.
pub fn rasterize(mut outline: Outline, px: f32, advance_units: u16) -> GlyphBitmap {
    let empty = GlyphBitmap { width: 0, height: 0, left: 0, top: 0, advance: 0.0, coverage: Vec::new() };
    if px <= 0.0 || outline.units_per_em == 0.0 {
        return empty;
    }
    let scale = px / outline.units_per_em;
    let advance = scale * advance_units as f32;
    outline.place();
    let (min, max) = (outline.min, outline.max);
    let area = (max.x - min.x) * (max.y - min.y);
    let fits = outline.length <= MAX_LENGTH * outline.units_per_em
        && area <= MAX_AREA * outline.units_per_em * outline.units_per_em;
    if outline.has_too_many_lines() || !fits {
        return GlyphBitmap { advance, ..empty };
    }

    let (xmin, ymin) = (min.x * scale, min.y * scale);
    let (w, h) = ((max.x - min.x) * scale, (max.y - min.y) * scale);
    let up = |v: f32| if v.is_sign_negative() { v + 1.0 } else { v };
    let ox = up(fract(xmin));
    let oy = up(fract(1.0 - fract(h) - fract(ymin)));
    let (width, height) = ((w + ox).ceil() as usize, (h + oy).ceil() as usize);
    if width > MAX_SIDE || height > MAX_SIDE {
        return GlyphBitmap { advance, ..empty };
    }
    let mut acc = Accumulator {
        width: width as f32,
        cells: vec![0.0; (width * height + 3).next_multiple_of(4)],
    };
    // Vertical lines first, as `fontdue` adds them.
    let (v, m): (Vec<&Line>, Vec<&Line>) =
        outline.lines.iter().partition(|l| l.vertical);
    for l in v.into_iter().chain(m) {
        acc.line(l, scale, ox, oy);
    }
    GlyphBitmap {
        width,
        height,
        left: xmin.floor() as i32,
        // The bottom row sits at floor(ymin) above the baseline.
        top: (ymin.floor() as i32).saturating_add(height as i32),
        advance,
        coverage: acc.coverage(width * height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_are_more_work_in_large_letters() {
        let mut outline = Outline::new(1000);
        outline.line_to(4000.0, 1.0);
        outline.line_to(0.0, 2.0);
        // Level ones are left out.
        outline.line_to(9.0, 2.0);
        assert_eq!([10.0, 1000.0].map(|px| outline.work(px)), [(2, 80), (2, 8002)]);
    }

    fn polygon(units_per_em: u16, points: &[(f32, f32)]) -> Outline {
        let mut o = Outline::new(units_per_em);
        for (i, &(x, y)) in points.iter().enumerate() {
            if i == 0 { o.move_to(x, y) } else { o.line_to(x, y) }
        }
        o.close();
        o
    }

    /// 1..3.5 by 0.25..2 px: whole pixels, a half column and a three-quarter row.
    const RECT: [(f32, f32); 4] = [(1.0, 0.25), (3.5, 0.25), (3.5, 2.0), (1.0, 2.0)];

    #[test]
    fn a_rectangle_covers_its_share_of_each_pixel() {
        let g = rasterize(polygon(16, &RECT), 16.0, 5);
        let want = GlyphBitmap {
            width: 3,
            height: 2,
            left: 1,
            top: 2,
            advance: 5.0,
            coverage: vec![255, 255, 127, 191, 191, 95],
        };
        assert_eq!(g, want);

        let mut reversed = RECT;
        reversed.reverse();
        assert_eq!(rasterize(polygon(16, &reversed), 16.0, 5), want);
    }

    #[test]
    fn an_empty_outline_only_advances() {
        let g = rasterize(Outline::new(2048), 16.0, 651);
        assert_eq!((g.width, g.height, g.coverage.len()), (0, 0, 0));
        assert_eq!(g.advance, 16.0 / 2048.0 * 651.0);
    }

    #[test]
    fn no_size_gives_nothing() {
        for px in [0.0, -0.0, -16.0] {
            let g = rasterize(polygon(16, &RECT), px, 5);
            assert_eq!((g.width, g.height, g.advance, g.coverage.len()), (0, 0, 0.0, 0));
        }
    }

    #[test]
    fn no_units_per_em_gives_nothing() {
        let g = rasterize(polygon(0, &RECT), 16.0, 5);
        assert_eq!((g.width, g.height, g.advance, g.coverage.len()), (0, 0, 0.0, 0));
    }

    #[test]
    fn an_outline_that_takes_too_long_draws_nothing() {
        // Each stroke crosses an em, so this is the most and one more.
        let zigzag = |strokes: usize| {
            let mut o = Outline::new(16);
            for i in 1..=strokes {
                o.line_to(if i % 2 == 1 { 15.0 } else { 0.0 }, (i % 2) as f32);
            }
            rasterize(o, 13.0, 16)
        };
        assert!(zigzag(2048).width > 0);
        let g = zigzag(2049);
        assert_eq!((g.width, g.height, g.advance, g.coverage.len()), (0, 0, 13.0, 0));

        let square = |side: f32| {
            let o = polygon(16, &[(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)]);
            rasterize(o, 1.0, 16).width
        };
        assert_eq!((square(90.0 * 16.0), square(91.0 * 16.0)), (90, 0));
    }

    #[test]
    fn absurd_sizes_and_points_draw_nothing() {
        for px in [1e9, f32::MAX, f32::INFINITY, f32::NAN] {
            assert_eq!(rasterize(polygon(16, &RECT), px, 5).coverage.len(), 0);
        }
        for v in [1e30, f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
            let g = rasterize(polygon(16, &[(0.0, 0.0), (v, 1.0), (1.0, v)]), 16.0, 5);
            assert_eq!(g.width * g.height, g.coverage.len());
        }
    }

    #[test]
    fn an_outline_with_too_many_lines_draws_nothing() {
        let comb = |teeth: usize| {
            let mut o = Outline::new(16);
            for i in 0..teeth {
                o.line_to(if i % 2 == 0 { 0.125 } else { 0.0 }, i as f32 / 8192.0);
            }
            o.close();
            rasterize(o, 13.0, 16)
        };
        // As many as a valid glyph can have.
        assert!(comb(65535).width > 0);
        let g = comb(MAX_LINES + 1);
        assert_eq!((g.width, g.height, g.advance, g.coverage.len()), (0, 0, 13.0, 0));

        // Few curves, each of which flattens to a thousand lines.
        let mut o = Outline::new(16);
        for i in 0..1024 {
            let side = if i % 2 == 0 { 32767.0 } else { -32767.0 };
            o.quad_to(side, side, side, -side);
        }
        assert_eq!(o.lines.len(), MAX_LINES + 1);
        assert_eq!(rasterize(o, 13.0, 16).width, 0);
    }

    fn triangle() -> Outline {
        polygon(2048, &[(100.0, 0.0), (900.0, 300.0), (350.0, 1100.0)])
    }

    /// Two contours of curves, both off the pixel grid.
    fn ring() -> Outline {
        let mut o = Outline::new(2048);
        o.move_to(1000.0, 500.0);
        o.quad_to(1000.0, 900.0, 600.0, 900.0);
        o.quad_to(100.0, 900.0, 100.0, 500.0);
        o.quad_to(100.0, -120.0, 600.0, -120.0);
        o.quad_to(1000.0, -120.0, 1000.0, 500.0);
        o.close();
        o.move_to(800.0, 500.0);
        o.quad_to(800.0, 100.0, 600.0, 100.0);
        o.quad_to(300.0, 100.0, 300.0, 500.0);
        o.quad_to(300.0, 700.0, 600.0, 700.0);
        o.quad_to(800.0, 700.0, 800.0, 500.0);
        o.close();
        o
    }

    /// Starts left of and below the origin; a vertical line, a horizontal one and a curve.
    fn stem() -> Outline {
        let mut o = Outline::new(2048);
        o.move_to(-57.0, -211.0);
        o.line_to(-57.0, 1311.0);
        o.line_to(130.0, 1311.0);
        o.quad_to(130.0, 400.0, 411.0, -211.0);
        o.close();
        o
    }

    /// FNV-1a over the fields of a bitmap.
    fn hash(g: &GlyphBitmap) -> u64 {
        let numbers = [g.width as u32, g.height as u32, g.left as u32, g.top as u32, g.advance.to_bits()];
        let mut h = 0xcbf29ce484222325u64;
        for b in numbers.iter().flat_map(|n| n.to_be_bytes()).chain(g.coverage.iter().copied()) {
            h = (h ^ b as u64).wrapping_mul(0x100000001b3);
        }
        h
    }

    /// The masks and hashes are what starfish-rs's own `glyph.rs` gives for these outlines.
    #[test]
    fn the_masks_are_those_of_starfish_rs() {
        assert_eq!(
            rasterize(ring(), 13.0, 1229).coverage,
            [
                0, 37, 141, 177, 162, 60, 0, 21, 238, 211, 148, 190, 247, 26, 84, 244, 8, 0, 4, 245, 81, 83, 244,
                0, 0, 0, 245, 80, 40, 255, 70, 0, 43, 255, 46, 0, 186, 245, 174, 223, 213, 1, 0, 13, 131, 187,
                164, 34, 0
            ]
        );
        let sizes = [13.0, 16.0, 28.0, 32.0];
        let hashes = |outline: fn() -> Outline| sizes.map(|px| hash(&rasterize(outline(), px, 1229)));
        assert_eq!(hashes(triangle), [0x628ff782d99526b8, 0x6cfe7d85ddd91b54, 0x1d2b30db691805a8, 0x359dd36f5c6fed8f]);
        assert_eq!(hashes(ring), [0xef3704ec888653ba, 0x8fe6f15f98b5827, 0x276397f7141a560, 0xfcc769927dace22b]);
        assert_eq!(hashes(stem), [0x7441d2a014d4d952, 0xe89bf3ac188113b7, 0x35cf5580abf6bad0, 0xa130dbe901d1766]);
    }
}
