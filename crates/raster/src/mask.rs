// Ported from starfish-rs crates/paint/src/raster.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
// The coverage is not: that file fills paths with tiny-skia, which samples 4x4 points of a pixel.
//! Coverage masks of rounded rects: fills, rings and shadows.

/// A rect with rounded corners. The radii are for TL, TR, BR, BL, `rx` across and `ry` down.
/// A corner is square if either is 0 or less. If two radii do not fit the side they share, all
/// four corners are scaled down alike (CSS Backgrounds 3, 5.5); as in Chrome, the radius that is
/// left of a square corner counts there. `Mask::new` does that; what is inside or around a box keeps
/// the radii it is given.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub rx: [f32; 4],
    pub ry: [f32; 4],
}

/// 8-bit coverage, row by row: `coverage.len() == width * height`. The top left is at `(x, y)` on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mask {
    pub x: i32,
    pub y: i32,
    pub width: usize,
    pub height: usize,
    pub coverage: Vec<u8>,
}

impl Mask {
    /// `shape` less `hole`: the covered part of each pixel, times 255 and rounded. The mask is the
    /// pixels of `shape`, cut to `clip` (left, top, right, bottom).
    /// `None` if that is empty, if `shape` is, or if a value is not finite. An empty `hole` is none.
    ///
    /// The radii of `hole` are what a border leaves of those of `shape`. One may be longer than the
    /// side of the hole if the other one there is 0; the arc then ends where it leaves the hole.
    pub fn new(shape: &RoundRect, hole: Option<&RoundRect>, clip: [i32; 4]) -> Option<Mask> {
        Mask::with_margin(shape, shape.fitted(), hole, 0, clip)
    }

    /// As `new` without a hole, but the radii are as those of a hole: what fills the inside of a border.
    pub fn inside(shape: &RoundRect, clip: [i32; 4]) -> Option<Mask> {
        Mask::with_margin(shape, shape.radii(), None, 0, clip)
    }

    /// The shadow of a box: `shape`, which is the box moved and grown by the spread, blurred by `blur`
    /// px as CSS counts them, less the pixels that `border_box` covers whole. `clip` is that of the
    /// pixmap; the mask goes past it as far as the blur looks. `None` as in `new`. The radii of `shape`
    /// are not scaled: what a spread below 0 leaves of a box is like a hole in it.
    pub fn shadow(shape: &RoundRect, blur: f32, border_box: &RoundRect, clip: [i32; 4]) -> Option<Mask> {
        // The cast takes NaN and what is below 0 to 0.
        let radius = ((blur / 2.0).round() as u32).min(MAX_BLUR);
        // How far three box blurs look.
        let reach = 3 * radius;
        let [left, top, right, bottom] = clip;
        let seen = [
            left.saturating_sub_unsigned(reach),
            top.saturating_sub_unsigned(reach),
            right.saturating_add_unsigned(reach),
            bottom.saturating_add_unsigned(reach),
        ];
        let mut mask = Mask::with_margin(shape, shape.radii(), None, reach, seen)?;
        mask.blur(radius as usize);
        mask.cut(border_box);
        Some(mask)
    }

    /// As `new`, with these radii (across, down) for `shape` and `margin` more pixels on each side of it.
    fn with_margin(
        shape: &RoundRect,
        radii: [(f64, f64); 4],
        hole: Option<&RoundRect>,
        margin: u32,
        clip: [i32; 4],
    ) -> Option<Mask> {
        if !shape.is_finite() || hole.is_some_and(|h| !h.is_finite()) || shape.is_empty() {
            return None;
        }
        // `f64`, as `f32` has no hundredths of a pixel left some 100,000 px down a page.
        let (right, bottom) = (shape.x as f64 + shape.width as f64, shape.y as f64 + shape.height as f64);
        let left = (shape.x.floor() as i32).saturating_sub_unsigned(margin).max(clip[0]);
        let top = (shape.y.floor() as i32).saturating_sub_unsigned(margin).max(clip[1]);
        let right = (right.ceil() as i32).saturating_add_unsigned(margin).min(clip[2]);
        let bottom = (bottom.ceil() as i32).saturating_add_unsigned(margin).min(clip[3]);
        if left >= right || top >= bottom {
            return None;
        }
        let (width, height) = (right.abs_diff(left) as usize, bottom.abs_diff(top) as usize);
        let mut coverage = vec![0; width.checked_mul(height)?];

        let (x, y) = (shape.x as f64 - left as f64, shape.y as f64 - top as f64);
        let mut edges = Edges {
            left: left as f64,
            top: top as f64,
            width: width as f64,
            height: height as f64,
            bounds: [x, y, x + shape.width as f64, y + shape.height as f64],
            lines: Vec::new(),
        };
        edges.add(shape, radii, 1.0);
        if let Some(hole) = hole.filter(|h| !h.is_empty()) {
            edges.add(hole, hole.radii(), -1.0);
        }
        let lines = &edges.lines;
        // Those that start further down, the next one last.
        let mut below: Vec<usize> = (0..lines.len()).collect();
        below.sort_by(|&a, &b| lines[b].from.1.total_cmp(&lines[a].from.1));
        // Those that cross the row. A tall box has thousands in all.
        let mut crossing: Vec<usize> = Vec::new();
        // By how much the coverage of each pixel differs from that of the one before it.
        let mut steps = vec![0.0; width + 1];
        for (y, row) in coverage.chunks_exact_mut(width).enumerate() {
            let y = y as f64;
            crossing.retain(|&i| lines[i].to.1 > y);
            while let Some(i) = below.pop_if(|i| lines[*i].from.1 < y + 1.0) {
                crossing.push(i);
            }
            // The sum of floats depends on their order, which is that of the outline.
            crossing.sort_unstable();
            steps.fill(0.0);
            for &i in &crossing {
                lines[i].cover(y, &mut steps);
            }
            let mut covered = 0.0;
            for (c, step) in row.iter_mut().zip(&steps) {
                covered += *step;
                // Below 0 where the hole is outside a round corner of the shape.
                *c = (covered.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
        Some(Mask { x: left, y: top, width, height, coverage })
    }

    /// Three box blurs of `radius` across and down, as if the pixels at the edge of the mask went on
    /// beyond it.
    fn blur(&mut self, radius: usize) {
        if radius == 0 {
            return;
        }
        let mut across = vec![0; self.coverage.len()];
        for _ in 0..3 {
            blur_rows(&self.coverage, &mut across, self.width, radius);
            blur_columns(&across, &mut self.coverage, self.width, radius);
        }
    }

    /// Clears the pixels that `shape` covers whole (coverage 255).
    fn cut(&mut self, shape: &RoundRect) {
        let right = self.x.saturating_add_unsigned(self.width as u32);
        let bottom = self.y.saturating_add_unsigned(self.height as u32);
        let Some(cut) = Mask::new(shape, None, [self.x, self.y, right, bottom]) else {
            return;
        };
        let (dx, dy) = (cut.x.abs_diff(self.x) as usize, cut.y.abs_diff(self.y) as usize);
        for (y, row) in cut.coverage.chunks_exact(cut.width).enumerate() {
            let at = (dy + y) * self.width + dx;
            for (c, cov) in self.coverage[at..at + cut.width].iter_mut().zip(row) {
                if *cov == 255 {
                    *c = 0;
                }
            }
        }
    }

    /// Fills the pixels that are also in `other`, so that the product of both is that of `other` there.
    fn leave_to(&mut self, other: &Mask) {
        let (Some(a), Some(b)) = (self.area(), other.area()) else { return };
        for y in a[1].max(b[1])..a[3].min(b[3]) {
            for x in a[0].max(b[0])..a[2].min(b[2]) {
                self.coverage[(y - a[1]) as usize * self.width + (x - a[0]) as usize] = 255;
            }
        }
    }

    /// The mask's left, top, right and bottom on the page. `None` if it is empty or `coverage` does
    /// not have its size, as anyone can write the fields.
    pub(crate) fn area(&self) -> Option<[i64; 4]> {
        let len = self.width.checked_mul(self.height)?;
        if len == 0 || len != self.coverage.len() {
            return None;
        }
        let (x, y) = (self.x as i64, self.y as i64);
        Some([x, y, x + self.width as i64, y + self.height as i64])
    }

    /// The coverage of the pixel at `(x, y)` on the page, which must be in `area()`.
    pub(crate) fn at(&self, x: i64, y: i64) -> u8 {
        self.coverage[(y - self.y as i64) as usize * self.width + (x - self.x as i64) as usize]
    }
}

/// The largest radius of a shadow's blur (px): in Chrome one of 256 px looks like all larger ones.
const MAX_BLUR: u32 = 128;

/// `sum * mean_of(radius) >> 32` is `sum / (2 * radius + 1)` for the sum of so many bytes, if
/// `radius` is at most `MAX_BLUR`. It takes less time.
fn mean_of(radius: usize) -> u64 {
    (1 << 32) / (2 * radius as u64 + 1) + 1
}

/// Blurs the rows of `src`, `width` long, into those of `dst`.
fn blur_rows(src: &[u8], dst: &mut [u8], width: usize, radius: usize) {
    let mean = mean_of(radius);
    for (row, blurred) in src.chunks_exact(width).zip(dst.chunks_exact_mut(width)) {
        let at = |x: usize| row[x.min(width - 1)] as u64;
        let mut sum: u64 = (0..=2 * radius).map(|x| at(x.saturating_sub(radius))).sum();
        for (x, b) in blurred.iter_mut().enumerate() {
            *b = (sum * mean >> 32) as u8;
            sum = sum + at(x + radius + 1) - at(x.saturating_sub(radius));
        }
    }
}

/// Blurs the columns of `src`, a row at a time.
fn blur_columns(src: &[u8], dst: &mut [u8], width: usize, radius: usize) {
    let mean = mean_of(radius);
    let last = src.len() / width - 1;
    let row = |y: usize| &src[y.min(last) * width..][..width];
    let mut sums = vec![0; width];
    for y in 0..=2 * radius {
        for (sum, c) in sums.iter_mut().zip(row(y.saturating_sub(radius))) {
            *sum += *c as u64;
        }
    }
    for (y, blurred) in dst.chunks_exact_mut(width).enumerate() {
        let (enter, leave) = (row(y + radius + 1), row(y.saturating_sub(radius)));
        for (((b, sum), enter), leave) in blurred.iter_mut().zip(&mut sums).zip(enter).zip(leave) {
            *b = (*sum * mean >> 32) as u8;
            *sum = *sum + *enter as u64 - *leave as u64;
        }
    }
}

impl RoundRect {
    /// The pixels of `clip` that each round corner is in: outside of them, `Mask::inside` has all of a
    /// pixel of a box on whole pixels. Two of them can share pixels.
    pub fn corners(&self, clip: [i32; 4]) -> Vec<[i32; 4]> {
        let (left, top) = (self.x as f64, self.y as f64);
        let (right, bottom) = (left + self.width as f64, top + self.height as f64);
        let corner = |((rx, ry), (is_left, is_top)): ((f64, f64), (bool, bool))| {
            let (from, to) = if is_left { (left, (left + rx).min(right)) } else { ((right - rx).max(left), right) };
            let (over, under) = if is_top { (top, (top + ry).min(bottom)) } else { ((bottom - ry).max(top), bottom) };
            // The casts keep what is far away in range.
            let area = [
                (from.floor() as i32).max(clip[0]),
                (over.floor() as i32).max(clip[1]),
                (to.ceil() as i32).min(clip[2]),
                (under.ceil() as i32).min(clip[3]),
            ];
            (rx > 0.0 && ry > 0.0 && area[0] < area[2] && area[1] < area[3]).then_some(area)
        };
        let places = [(true, true), (false, true), (false, false), (true, false)];
        self.radii().into_iter().zip(places).filter_map(corner).collect()
    }

    /// The coverage of `corners`.
    pub(crate) fn corner_masks(&self, clip: [i32; 4]) -> Vec<Mask> {
        let mut masks: Vec<Mask> = Vec::new();
        for corner in self.corners(clip) {
            let Some(mut mask) = Mask::inside(self, corner) else { continue };
            for other in &masks {
                mask.leave_to(other);
            }
            masks.push(mask);
        }
        masks
    }

    fn is_finite(&self) -> bool {
        let sides = [self.x, self.y, self.width, self.height];
        sides.iter().chain(&self.rx).chain(&self.ry).all(|v| v.is_finite())
    }

    fn is_empty(&self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }

    /// The radii (across, down) of each corner.
    fn radii(&self) -> [(f64, f64); 4] {
        // One radius of a square corner may be left: such an arc is a line along its side.
        std::array::from_fn(|i| (self.rx[i].max(0.0) as f64, self.ry[i].max(0.0) as f64))
    }

    /// `radii`, scaled down until they fit.
    fn fitted(&self) -> [(f64, f64); 4] {
        let radii = self.radii();
        let [tl, tr, br, bl] = radii;
        let fit = |side: f32, sum: f64| if sum > side as f64 { side as f64 / sum } else { 1.0 };
        let across = fit(self.width, tl.0 + tr.0).min(fit(self.width, bl.0 + br.0));
        let down = fit(self.height, tl.1 + bl.1).min(fit(self.height, tr.1 + br.1));
        let scale = across.min(down);
        radii.map(|(x, y)| (x * scale, y * scale))
    }
}

/// A part of an outline that goes down from `from` to `to`, `(x, y)` in the mask.
/// It covers what is to the right of it, times `sign`.
struct Line {
    from: (f64, f64),
    to: (f64, f64),
    sign: f64,
}

impl Line {
    /// Adds what the line covers in the row of pixels at `y`. `steps` is one longer than the row.
    fn cover(&self, y: f64, steps: &mut [f64]) {
        let ((x0, y0), (x1, y1)) = (self.from, self.to);
        let (top, bottom) = (y0.max(y), y1.min(y + 1.0));
        if top >= bottom {
            return;
        }
        let x_at = |v: f64| x0 + (v - y0) * (x1 - x0) / (y1 - y0);
        let (a, b) = (x_at(top), x_at(bottom));
        let (left, right) = (a.min(b), a.max(b));
        let covered = (bottom - top) * self.sign;
        // The casts take what is left of the mask to 0.
        let last = (right.ceil() as usize).min(steps.len() - 1);
        let mut before = 0.0;
        for x in left.floor() as usize..last {
            // How much of the line is left of this pixel, and in it. It covers all of the pixel
            // from the former, and from the latter what is right of its middle.
            let (from, to) = (left.max(x as f64), right.min(x as f64 + 1.0));
            let (past, here) = match right > left {
                true => ((from - left) / (right - left), (to - from) / (right - left)),
                false => (0.0, 1.0),
            };
            let share = covered * (past + here * (x as f64 + 1.0 - (from + to) / 2.0));
            steps[x] += share - before;
            before = share;
        }
        steps[last] += covered - before;
    }
}

/// How far (px) a line may be from the curve it stands for: it takes less than 1/255 off a pixel.
const FLATNESS: f64 = 1.0 / 1024.0;

/// The outlines of a mask's shapes, as lines.
struct Edges {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    /// The left, top, right and bottom of what is being added, in the mask. First that is the shape,
    /// and a hole takes nothing outside it.
    bounds: [f64; 4],
    lines: Vec<Line>,
}

impl Edges {
    /// Adds the outline of `r` with these radii, whose inside counts `sign` times.
    fn add(&mut self, r: &RoundRect, [tl, tr, br, bl]: [(f64, f64); 4], sign: f64) {
        let (left, top) = (r.x as f64 - self.left, r.y as f64 - self.top);
        let (right, bottom) = (left + r.width as f64, top + r.height as f64);
        let bounds = self.bounds;
        self.bounds =
            [bounds[0].max(left), bounds[1].max(top), bounds[2].min(right), bounds[3].min(bottom)];
        // The outline covers from its left side on, and no more from its right side on.
        self.corner((left, top), tl, (1.0, 1.0), sign);
        self.line((left, top + tl.1), (left, bottom - bl.1), sign);
        self.corner((left, bottom), bl, (1.0, -1.0), sign);
        self.corner((right, top), tr, (-1.0, 1.0), -sign);
        self.line((right, top + tr.1), (right, bottom - br.1), -sign);
        self.corner((right, bottom), br, (-1.0, -1.0), -sign);
    }

    /// Adds the arc of a corner at `at`, as the cubic curve starfish-rs draws, cut into lines.
    /// `inward` is where the rect is from its corner: 1 or -1 on each axis.
    fn corner(&mut self, at: (f64, f64), (rx, ry): (f64, f64), inward: (f64, f64), sign: f64) {
        const KAPPA: f64 = 0.5522848;
        // How far the curve is from the end of a radius at `t`: 0 at 0, 1 at 1.
        let along = |t: f64| t * t * (3.0 * (1.0 - t) * (1.0 - KAPPA) + t);
        let point = |t: f64| (at.0 + inward.0 * rx * along(1.0 - t), at.1 + inward.1 * ry * along(t));
        // A line over the whole arc is off by at most 0.345 of the radius, and each halving takes
        // three quarters of that away. 30 of them are enough for any arc that is not far off the page.
        let (mut halvings, mut off) = (0, 0.345 * rx.max(ry));
        while off > FLATNESS && halvings < 30 {
            halvings += 1;
            off /= 4.0;
        }
        let mut parts = vec![(0.0, 1.0, halvings)];
        while let Some((start, end, halvings)) = parts.pop() {
            let (a, b) = (point(start), point(end));
            // What a part outside the mask covers in it does not depend on how the part bends.
            let outside = a.0.max(b.0) <= 0.0
                || a.0.min(b.0) >= self.width
                || a.1.max(b.1) <= 0.0
                || a.1.min(b.1) >= self.height;
            if halvings == 0 || outside {
                self.line(a, b, sign);
            } else {
                let middle = (start + end) / 2.0;
                parts.push((start, middle, halvings - 1));
                parts.push((middle, end, halvings - 1));
            }
        }
    }

    /// Adds a line, cut at `bounds`: what is above or below them is left out, and what is beside them
    /// is moved onto their side.
    fn line(&mut self, a: (f64, f64), b: (f64, f64), sign: f64) {
        let [left, top, right, bottom] = self.bounds;
        let (from, to) = if a.1 <= b.1 { (a, b) } else { (b, a) };
        let (start, end) = (from.1.max(top), to.1.min(bottom));
        // The last is so for a hole that is all beside the shape.
        if start >= end || left > right {
            return;
        }
        if from.0.min(to.0) >= left && from.0.max(to.0) <= right && (start, end) == (from.1, to.1) {
            return self.part(from, to, sign);
        }
        let (across, down) = (to.0 - from.0, to.1 - from.1);
        let x_at = |y: f64| (from.0 + (y - from.1) * across / down).clamp(left, right);
        // Where it crosses the sides, from the top down.
        let y_at = |x: f64| if across == 0.0 { start } else { (from.1 + (x - from.0) * down / across).clamp(start, end) };
        let (p, q) = (y_at(left), y_at(right));
        for (y0, y1) in [(start, p.min(q)), (p.min(q), p.max(q)), (p.max(q), end)] {
            self.part((x_at(y0), y0), (x_at(y1), y1), sign);
        }
    }

    /// Adds a line that is in `bounds`, unless it covers nothing in the mask.
    fn part(&mut self, from: (f64, f64), to: (f64, f64), sign: f64) {
        if from.1 < to.1 && to.1 > 0.0 && from.1 < self.height && from.0.min(to.0) < self.width {
            self.lines.push(Line { from, to, sign });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Pixmap;

    const PAGE: [i32; 4] = [0, 0, 100, 100];

    fn rect(x: f32, y: f32, width: f32, height: f32) -> RoundRect {
        RoundRect { x, y, width, height, rx: [0.0; 4], ry: [0.0; 4] }
    }

    fn round(x: f32, y: f32, width: f32, height: f32, radius: f32) -> RoundRect {
        RoundRect { rx: [radius; 4], ry: [radius; 4], ..rect(x, y, width, height) }
    }

    fn mask(shape: &RoundRect) -> Mask {
        Mask::new(shape, None, PAGE).unwrap()
    }

    fn shadow_mask(shape: &RoundRect, margin: u32, clip: [i32; 4]) -> Option<Mask> {
        Mask::with_margin(shape, shape.radii(), None, margin, clip)
    }

    /// The covered area in px.
    fn area_of(mask: &Mask) -> f64 {
        mask.coverage.iter().map(|&c| c as f64).sum::<f64>() / 255.0
    }

    #[test]
    fn square_mask_on_whole_pixels_paints_as_fill_rect() {
        for color in [[255, 0, 0, 255], [200, 99, 7, 100]] {
            let (mut a, mut b) = (Pixmap::new(20, 20).unwrap(), Pixmap::new(20, 20).unwrap());
            a.fill([10, 200, 90, 255]);
            b.fill([10, 200, 90, 255]);
            a.fill_rect(3.0, 4.0, 9.0, 40.0, color);
            b.fill_mask(&Mask::new(&rect(3.0, 4.0, 9.0, 40.0), None, b.clip()).unwrap(), color);
            assert_eq!(a, b);
        }
    }

    #[test]
    fn a_pixel_has_the_part_of_it_that_is_covered() {
        // 0.75, 1, 0.5 across and 0.5, 0.25 down.
        let m = mask(&rect(1.25, 2.5, 2.25, 0.75));
        assert_eq!((m.x, m.y, m.width, m.height), (1, 2, 3, 2));
        assert_eq!(m.coverage, [96, 128, 64, 48, 64, 32]);
        // Both edges in one pixel, and the same rect far down a page.
        assert_eq!(mask(&rect(7.25, 7.0, 0.5, 1.0)).coverage, [128]);
        let far = Mask::new(&rect(1.25, 100000.5, 2.25, 0.75), None, [0, 0, 10, 200000]).unwrap();
        assert_eq!((far.y, far.coverage), (100000, m.coverage));
    }

    #[test]
    fn corners_cover_their_exact_area() {
        // Measured with 2000 rows a pixel and the curve solved for each. The bottom radii do not
        // fit, so all are scaled by 10 / 11, and the top right corner is square as its `rx` is 0.
        let shape = RoundRect { rx: [5.0, 0.0, 3.0, 8.0], ry: [5.0, 4.0, 3.0, 2.0], ..rect(0.0, 0.0, 10.0, 8.0) };
        let full = 255;
        let rows = [
            [0, 9, 128, 222, 253, full, full, full, full, full],
            [9, 197, full, full, full, full, full, full, full, full],
            [128, full, full, full, full, full, full, full, full, full],
            [222, full, full, full, full, full, full, full, full, full],
            [253, full, full, full, full, full, full, full, full, full],
            [full, full, full, full, full, full, full, full, full, 249],
            [202, full, full, full, full, full, full, full, full, 175],
            [3, 72, 140, 187, 220, 241, 252, 249, 175, 20],
        ];
        let m = mask(&shape);
        for (i, (got, exact)) in m.coverage.iter().zip(rows.as_flattened()).enumerate() {
            // One off where the area is all but half way: the lines are a bit inside of the curve.
            assert!(got.abs_diff(*exact) <= 1, "pixel {i}: {got}, not {exact}");
        }
    }

    #[test]
    fn rounded_rect_corner_is_transparent_through() {
        // A red rounded fill on white: the extreme corner stays white, the center is red.
        let mut pm = Pixmap::new(100, 100).unwrap();
        pm.fill([255; 4]);
        pm.fill_mask(&mask(&round(0.0, 0.0, 100.0, 100.0, 40.0)), [255, 0, 0, 255]);
        assert_eq!(pm.pixel(1, 1), Some([255; 4]));
        assert_eq!(pm.pixel(50, 50), Some([255, 0, 0, 255]));
    }

    #[test]
    fn radii_that_do_not_fit_are_scaled_down_alike() {
        // 80 + 80 on 40 px: all by a quarter, the corner that had room too.
        let big = RoundRect { rx: [80.0, 80.0, 80.0, 8.0], ry: [80.0, 80.0, 80.0, 8.0], ..rect(5.0, 5.0, 40.0, 90.0) };
        let fits = RoundRect { rx: [20.0, 20.0, 20.0, 2.0], ry: [20.0, 20.0, 20.0, 2.0], ..big };
        assert_eq!(mask(&big), mask(&fits));
        // Down the side as well: 60 + 60 on 40 px.
        assert_eq!(mask(&round(5.0, 5.0, 90.0, 40.0, 60.0)), mask(&round(5.0, 5.0, 90.0, 40.0, 20.0)));
        assert_eq!(mask(&round(5.0, 5.0, 9.0, 9.0, -3.0)), mask(&rect(5.0, 5.0, 9.0, 9.0)));
        // Each side on its own: top, right, bottom, left.
        for side in 0..4 {
            let on_side = |radius: f32| {
                let radii = std::array::from_fn(|i| if i == side || i == (side + 1) % 4 { radius } else { 0.0 });
                RoundRect { rx: radii, ry: radii, ..rect(5.0, 5.0, 40.0, 40.0) }
            };
            assert_eq!(mask(&on_side(60.0)), mask(&on_side(20.0)), "side {side}");
        }
    }

    #[test]
    fn a_square_corner_scales_the_others_by_the_radius_it_has() {
        // `border-radius: 100px 50px 0 0 / 0 50px 0 0`: 150 on 100 px, as in Chrome 159.
        let shape = |rx: [f32; 4], ry: [f32; 4]| mask(&RoundRect { rx, ry, ..rect(0.0, 0.0, 100.0, 60.0) });
        let third = 100.0 / 3.0;
        let want = shape([0.0, third, 0.0, 0.0], [0.0, third, 0.0, 0.0]);
        assert_eq!(shape([100.0, 50.0, 0.0, 0.0], [0.0, 50.0, 0.0, 0.0]), want);
        // One below 0 is 0.
        assert_eq!(shape([-100.0, third, 0.0, 0.0], [20.0, third, 0.0, -9.0]), want);
        // Down the left side, 120 on 60 px.
        let want = shape([0.0, 0.0, 0.0, 30.0], [0.0, 0.0, 0.0, 30.0]);
        assert_eq!(shape([0.0, 0.0, 0.0, 60.0], [60.0, 0.0, 0.0, 60.0]), want);
    }

    #[test]
    fn a_ring_is_the_shape_less_the_hole() {
        let (outer, inner) = (round(10.0, 10.0, 60.0, 40.0, 12.0), round(13.0, 12.5, 54.0, 35.0, 9.0));
        let ring = Mask::new(&outer, Some(&inner), PAGE).unwrap();
        let (whole, hole) = (area_of(&mask(&outer)), area_of(&mask(&inner)));
        assert!((area_of(&ring) - (whole - hole)).abs() < 0.2);
        // The four corners of a quarter circle take (1 - pi / 4) r^2 each.
        assert!((whole - (2400.0 - 0.8584 * 144.0)).abs() < 0.2, "{whole}");
        assert_eq!(ring.coverage[20 * 60 + 2], 255);
        assert_eq!(ring.coverage[20 * 60 + 3], 0);

        // An empty hole is none, and one that sticks out takes nothing from what is outside.
        assert_eq!(Mask::new(&outer, Some(&rect(20.0, 20.0, 0.0, 9.0)), PAGE), Some(mask(&outer)));
        let cut = |hole: &RoundRect| Mask::new(&rect(0.5, 0.0, 3.0, 1.5), Some(hole), PAGE).unwrap().coverage;
        assert_eq!(cut(&rect(2.0, -5.0, 9.0, 9.0)), [128, 255, 0, 0, 64, 128, 0, 0]);
        // Nor do two that only have pixels in common, on each side.
        let all = [128, 255, 255, 128, 64, 128, 128, 64];
        for (x, y) in [(3.5, -5.0), (-8.5, -5.0), (0.0, 1.5), (0.0, -9.0)] {
            assert_eq!(cut(&rect(x, y, 9.0, 9.0)), all, "{x} {y}");
            assert_eq!(cut(&round(x, y, 9.0, 9.0, 4.5)), all, "{x} {y}");
        }
        // These circles cross the side at (10.5, 20), and only what is left of it counts. The lines of
        // the large one are longer than a pixel.
        for (radius, down) in [(20.0f64, 17.3), (2000.0, 1414.2)] {
            let (cx, cy) = (10.5 - (radius * radius - down * down).sqrt(), 20.0 - down);
            let hole = round((cx - radius) as f32, (cy - radius) as f32, 2.0 * radius as f32, 2.0 * radius as f32, radius as f32);
            let m = Mask::new(&rect(0.0, 0.0, 10.5, 40.0), Some(&hole), PAGE).unwrap();
            for y in 14..26 {
                let rows = (0..1000).map(|i| y as f64 + (i as f64 + 0.5) / 1000.0 - cy);
                let left = rows.map(|y| 0.5 - (cx + (radius * radius - y * y).max(0.0).sqrt() - 10.0).clamp(0.0, 0.5));
                let left = left.sum::<f64>() * 0.255;
                assert!((m.at(10, y) as f64 - left).abs() < 2.0, "{radius} {y}: {}, not {left}", m.at(10, y));
            }
        }
    }

    #[test]
    fn the_radii_of_a_hole_are_not_scaled() {
        // `border-radius: 30px; border-width: 35px 1px 1px` on 100 x 60. The hole is 24 high, and its lower
        // radii 29.
        let outer = round(0.0, 0.0, 100.0, 60.0, 30.0);
        let radii = [0.0, 0.0, 29.0, 29.0];
        let hole = RoundRect { rx: radii, ry: radii, ..rect(1.0, 35.0, 98.0, 24.0) };
        let ring = Mask::new(&outer, Some(&hole), PAGE).unwrap();
        let whole = mask(&outer);
        // What a hole that goes on above the thick side leaves.
        let tall = Mask::new(&outer, Some(&round(1.0, 1.0, 98.0, 58.0, 29.0)), PAGE).unwrap();
        for y in 0..60 {
            let want = if y < 35 { &whole } else { &tall };
            for x in 0..100 {
                assert!(ring.at(x, y).abs_diff(want.at(x, y)) <= 1, "{x} {y}");
            }
        }
        // What fills the hole, and a shadow of that shape, are the rest.
        let inside = Mask::inside(&hole, PAGE).unwrap();
        assert_eq!(Mask::shadow(&hole, 0.0, &rect(0.0, 0.0, 0.0, 0.0), PAGE), Some(inside.clone()));
        for y in 35..59 {
            for x in 1..99 {
                let sum = inside.at(x, y) as i32 + ring.at(x, y) as i32;
                assert!((sum - whole.at(x, y) as i32).abs() <= 1, "{x} {y}");
            }
        }
        // The same turned: the arcs leave the hole at its side.
        let hole = RoundRect { rx: [29.0, 0.0, 0.0, 29.0], ry: [29.0, 0.0, 0.0, 29.0], ..rect(1.0, 1.0, 24.0, 98.0) };
        let turned = Mask::new(&round(0.0, 0.0, 60.0, 100.0, 30.0), Some(&hole), PAGE).unwrap();
        for y in 0..60 {
            for x in 0..100 {
                assert!(turned.at(59 - y, x).abs_diff(ring.at(x, y)) <= 1, "{x} {y}");
            }
        }
    }

    #[test]
    fn a_mask_is_no_larger_than_the_clip() {
        let m = Mask::new(&rect(-10.0, 20.0, 50.0, 500.0), None, [2, 3, 50, 40]).unwrap();
        assert_eq!((m.x, m.y, m.width, m.height), (2, 20, 38, 20));
        // What is cut off does not change the rest.
        let shape = round(-7.5, -9.25, 60.5, 70.0, 30.0);
        let (part, all) = (Mask::new(&shape, None, [20, 5, 60, 30]).unwrap(), mask(&shape));
        for y in 5..30 {
            for x in 20..53 {
                assert_eq!(part.at(x, y), all.at(x, y), "{x} {y}");
            }
        }
        assert_eq!(Mask::new(&rect(200.0, 0.0, 5.0, 5.0), None, PAGE), None);
        assert_eq!(Mask::new(&rect(-5.0, 0.0, 5.0, 5.0), None, PAGE), None);
        assert_eq!(Mask::new(&rect(0.0, 0.0, 5.0, 5.0), None, [3, 3, 3, 9]), None);
    }

    #[test]
    fn a_row_has_all_lines_that_cross_it() {
        // Arcs of many lines above and below, a hole that starts and ends later, and long straight sides.
        let (outer, inner) = (round(1.3, 2.6, 9.0, 300.0, 4.0), round(3.1, 40.2, 5.0, 200.5, 2.0));
        let tall = RoundRect { ry: [150.0, 20.0, 150.0, 20.0], ..outer };
        for shape in [outer, tall] {
            let all = Mask::new(&shape, Some(&inner), [0, 0, 20, 400]).unwrap();
            for y in 2..303 {
                let row = Mask::new(&shape, Some(&inner), [0, y, 20, y + 1]).unwrap();
                for x in 1..11 {
                    let (a, b) = (all.at(x, y as i64), row.at(x, y as i64));
                    assert!(a.abs_diff(b) <= 1, "{x} {y}: {a}, not {b}");
                }
            }
        }
    }

    #[test]
    fn huge_shapes_are_cut_to_the_page() {
        // The page is in the middle of a side, and the ends of the arcs are far off.
        for size in [1e9, 1e30, 3e38] {
            let m = mask(&round(50.25, -size / 2.0, size, size, size));
            assert_eq!((m.x, m.width, m.height), (50, 50, 100));
            for row in m.coverage.chunks_exact(50) {
                assert_eq!((row[0], row[1], row[49]), (191, 255, 255), "{size}");
            }
        }
        // 99.5 px along, the curve of a radius of 50,000 is 0.097 px off the side (a circle 0.099).
        let m = mask(&round(50.25, -50000.0, 1e5, 1e5, 1e5));
        assert_eq!((m.coverage[99 * 50], m.coverage[99 * 50 + 1]), (167, 255));
    }

    #[test]
    fn empty_and_non_finite_shapes_have_no_mask() {
        for (w, h) in [(0.0, 5.0), (5.0, 0.0), (-1.0, 5.0), (5.0, -1.0)] {
            assert_eq!(Mask::new(&rect(1.0, 1.0, w, h), None, PAGE), None);
        }
        let good = round(1.0, 1.0, 9.0, 9.0, 2.0);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut shapes = [good; 6];
            shapes[0].x = bad;
            shapes[1].y = bad;
            shapes[2].width = bad;
            shapes[3].height = bad;
            shapes[4].rx[3] = bad;
            shapes[5].ry[0] = bad;
            for shape in &shapes {
                assert_eq!(Mask::new(shape, None, PAGE), None);
                assert_eq!(Mask::new(&good, Some(shape), PAGE), None);
                let mut m = mask(&good);
                m.cut(shape);
                assert_eq!(m, mask(&good));
            }
        }
    }

    #[test]
    fn box_blur_spreads_alpha() {
        // A crisp 255-block in the middle, blurred: edge values become partial.
        let mut m = shadow_mask(&rect(8.0, 8.0, 4.0, 4.0), 8, PAGE).unwrap();
        m.blur(3);
        // A pixel just outside the original block is now non-zero (spread).
        assert!(m.at(6, 10) > 0, "blur should spread coverage outward");
    }

    #[test]
    fn blur_is_three_box_means_each_way() {
        let naive = |m: &Mask, radius: i64| {
            let (w, h) = (m.width as i64, m.height as i64);
            let mut data = m.coverage.clone();
            for step in 0..6 {
                let (dx, dy) = if step % 2 == 0 { (1, 0) } else { (0, 1) };
                let old = data.clone();
                let at = |x: i64, y: i64| old[(y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize] as i64;
                for (i, v) in data.iter_mut().enumerate() {
                    let (x, y) = (i as i64 % w, i as i64 / w);
                    let sum = (-radius..=radius).map(|d| at(x + d * dx, y + d * dy)).sum::<i64>();
                    *v = (sum / (2 * radius + 1)) as u8;
                }
            }
            data
        };
        // The edges of the clip cut it, and some radii are longer than its sides.
        let m = shadow_mask(&round(-3.0, 4.0, 12.0, 9.5, 4.0), 5, [0, 0, 11, 16]).unwrap();
        for radius in [0, 1, 2, 5, 10, 11, 40, MAX_BLUR as usize] {
            let mut blurred = m.clone();
            blurred.blur(radius);
            assert_eq!(blurred.coverage, naive(&m, radius as i64), "radius {radius}");
        }
    }

    #[test]
    fn the_mean_of_a_window_is_exact() {
        for radius in 0..=MAX_BLUR as usize {
            let window = 2 * radius as u64 + 1;
            for sum in 0..=255 * window {
                assert_eq!(sum * mean_of(radius) >> 32, sum / window);
            }
        }
    }

    /// Asserts that `mask` is `want` at each pixel of `clip`, where it is 0 if it is outside.
    fn assert_same(mask: &Mask, want: &Mask, clip: [i32; 4]) {
        let at = |m: &Mask, x: i64, y: i64| match m.area().unwrap() {
            [l, t, r, b] if x >= l && y >= t && x < r && y < b => m.at(x, y),
            _ => 0,
        };
        for y in clip[1] as i64..clip[3] as i64 {
            for x in clip[0] as i64..clip[2] as i64 {
                assert_eq!(at(mask, x, y), at(want, x, y), "{x} {y}");
            }
        }
    }

    #[test]
    fn a_shadow_does_not_depend_on_the_clip() {
        let nowhere = rect(-5000.0, 0.0, 1.0, 1.0);
        for blur in [0.0, 7.0, 30.0] {
            let corner = rect(0.0, 0.0, 60.0, 50.0);
            for shape in [corner, round(-30.0, 70.0, 45.0, 60.0, 9.0), rect(103.0, 20.0, 9.0, 9.0)] {
                let shadow = |clip: [i32; 4]| Mask::shadow(&shape, blur, &nowhere, clip);
                let Some(m) = shadow(PAGE) else {
                    assert!(blur == 0.0 && shape.x > 100.0);
                    continue;
                };
                assert_same(&m, &shadow([-900, -900, 900, 900]).unwrap(), PAGE);
                if let Some(part) = shadow([20, 30, 25, 90]) {
                    assert_same(&part, &m, [20, 30, 25, 90]);
                }
            }
        }
        // What Chrome 159 paints below the first with a blur of 30.
        let m = Mask::shadow(&rect(0.0, 0.0, 60.0, 50.0), 30.0, &nowhere, PAGE).unwrap();
        for (x, chrome) in [(0, 47), (10, 69), (30, 88), (60, 44)] {
            assert!(m.at(x, 55).abs_diff(chrome) <= 2, "{x}: {}, not {chrome}", m.at(x, 55));
        }
    }

    #[test]
    fn a_shadow_is_empty_under_the_box() {
        let shape = rect(20.0, 20.0, 30.0, 30.0);
        let m = Mask::shadow(&shape, 0.0, &rect(10.0, 10.0, 30.0, 30.0), PAGE).unwrap();
        assert_eq!((m.at(39, 39), m.at(40, 39), m.at(39, 40)), (0, 255, 255));
        assert_eq!((m.x, m.y, m.width, m.height), (20, 20, 30, 30));
    }

    #[test]
    fn a_huge_blur_has_a_small_mask() {
        let box_ = round(10.0, 10.0, 1e6, 1e6, 5.0);
        let largest = Mask::shadow(&box_, 256.0, &box_, PAGE).unwrap();
        assert_eq!((largest.width, largest.height), (100 + 2 * 384 - 10, 100 + 2 * 384 - 10));
        for blur in [257.0, 1e9, 3e38, f32::INFINITY] {
            assert_eq!(Mask::shadow(&box_, blur, &box_, PAGE), Some(largest.clone()));
        }
        let sharp = Mask::shadow(&box_, 0.0, &rect(0.0, 0.0, 9.0, 9.0), PAGE);
        assert_eq!(sharp, Some(mask(&box_)));
        for blur in [f32::NAN, -5.0, 0.4, f32::NEG_INFINITY] {
            assert_eq!(Mask::shadow(&box_, blur, &rect(0.0, 0.0, 9.0, 9.0), PAGE), sharp);
        }
        // Any place there is.
        for at in [i32::MIN, i32::MAX - 1] {
            let shape = rect(at as f32, at as f32, 50.0, 50.0);
            assert!(Mask::shadow(&shape, 90.0, &shape, [at, at, at + 1, at + 1]).is_some());
        }
    }

    #[test]
    fn cut_clears_the_pixels_that_are_covered_whole() {
        let full = Mask { x: 2, y: 3, width: 6, height: 5, coverage: vec![200; 30] };
        let mut m = full.clone();
        // It covers x 4.5 to 6 and y 1 to 5.
        m.cut(&rect(4.5, 1.0, 1.5, 4.0));
        for y in 3..8 {
            for x in 2..8 {
                assert_eq!(m.at(x, y), if x == 5 && y < 5 { 0 } else { 200 }, "{x} {y}");
            }
        }
        for (shape, left) in [(rect(20.0, 3.0, 5.0, 5.0), 30), (rect(-50.0, -50.0, 100.0, 100.0), 0)] {
            let mut m = full.clone();
            m.cut(&shape);
            assert_eq!(m.coverage.iter().filter(|&&c| c != 0).count(), left);
        }
        // The pixels at a round corner stay.
        let mut m = full.clone();
        m.cut(&round(2.0, 3.0, 6.0, 5.0, 2.0));
        assert_eq!((m.at(2, 3), m.at(3, 3), m.at(4, 3), m.at(3, 4)), (200, 200, 0, 0));
    }

    #[test]
    fn a_mask_without_its_coverage_does_nothing() {
        let mut pm = Pixmap::new(5, 5).unwrap();
        for (width, height, len) in [(3, 3, 8), (3, 3, 10), (0, 3, 0), (3, 0, 0), (usize::MAX, 2, 4)] {
            let m = Mask { x: 0, y: 0, width, height, coverage: vec![9; len] };
            pm.fill_mask(&m, [255; 4]);
        }
        assert_eq!(pm.data(), [0; 100]);
        // Its right edge is past the last `i32`.
        let m = Mask { x: i32::MAX, y: i32::MAX - 1, width: 2, height: 2, coverage: vec![9; 4] };
        pm.fill_mask(&m, [255; 4]);
        assert_eq!(pm.data(), [0; 100]);
    }
}
