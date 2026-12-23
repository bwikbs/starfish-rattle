// Ported from starfish-rs crates/paint/src/raster.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
// The layers, and the edge rule of `fill_rect` but for its narrow rects, are from the same file @ 8866dd1.

mod gradient;
mod image;
mod mask;

pub use gradient::Stop;
pub use image::Image;
pub use mask::{Mask, RoundRect};

/// A buffer of premultiplied RGBA8 pixels, row by row: `data.len() == width * height * 4`.
/// What paints takes places on the page, and leaves what is outside `clip()` as it is.
/// `pixel` and `data` count from the buffer's own corner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixmap {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    data: Vec<u8>,
    /// What `set_clip` leaves of the buffer: left, top, right, bottom on the page.
    shown: [i32; 4],
    /// The round corners of the clip, each only as large as itself.
    corners: Vec<Mask>,
}

impl Pixmap {
    /// A transparent black buffer at the page's top left.
    /// `None` if a side is 0 or `width * height * 4` overflows `usize`.
    pub fn new(width: u32, height: u32) -> Option<Pixmap> {
        Pixmap::new_at(0, 0, width, height)
    }

    /// As `new`, with its top left at `(x, y)` on the page.
    pub fn new_at(x: i32, y: i32, width: u32, height: u32) -> Option<Pixmap> {
        if width == 0 || height == 0 {
            return None;
        }
        let len = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
        let mut pixmap =
            Pixmap { x, y, width, height, data: vec![0; len], shown: [0; 4], corners: Vec::new() };
        pixmap.shown = pixmap.bounds();
        Some(pixmap)
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// What can be painted, on the page: left, top, right, bottom. That is all of the buffer, or
    /// what `set_clip` leaves of it.
    pub fn clip(&self) -> [i32; 4] {
        self.shown
    }

    /// From now on, only what is in `clip` (left, top, right, bottom on the page, `None` for all) and
    /// in all of `round` is painted. A pixel on the edge of a round corner takes a part of what is
    /// painted. The sides of `round` do not cut: `clip` has to be in them.
    pub fn set_clip(&mut self, clip: Option<[i32; 4]>, round: Vec<RoundRect>) {
        let [left, top, right, bottom] = self.bounds();
        let c = clip.unwrap_or([left, top, right, bottom]);
        self.shown = [c[0].max(left), c[1].max(top), c[2].min(right), c[3].min(bottom)];
        if self.shown[0] >= self.shown[2] || self.shown[1] >= self.shown[3] {
            self.shown = [left, top, left, top];
        }
        self.corners = round.iter().flat_map(|shape| shape.corner_masks(self.shown)).collect();
    }

    /// The whole buffer, on the page.
    fn bounds(&self) -> [i32; 4] {
        let (right, bottom) = (self.x.saturating_add_unsigned(self.width), self.y.saturating_add_unsigned(self.height));
        [self.x, self.y, right, bottom]
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// The premultiplied `[r, g, b, a]` at `(x, y)`, or `None` outside the buffer.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        Some([self.data[i], self.data[i + 1], self.data[i + 2], self.data[i + 3]])
    }

    /// Overwrites every pixel with `color`, a straight `[r, g, b, a]`.
    pub fn fill(&mut self, color: [u8; 4]) {
        let pixel = premultiply(color);
        for p in self.data.chunks_exact_mut(4) {
            p.copy_from_slice(&pixel);
        }
    }

    /// Calls `paint` with the page x and y of each pixel of `area` that is in `clip()`, and its bytes.
    fn paint_area(&mut self, area: [i64; 4], mut paint: impl FnMut(i64, i64, &mut [u8])) {
        let left = area[0].max(self.clip()[0] as i64);
        self.paint_rows(area, |y, row| {
            for (x, pixel) in (left..).zip(row.chunks_exact_mut(4)) {
                paint(x, y, pixel);
            }
        });
    }

    /// Calls `paint` with the page y of each row of `area` (left, top, right, bottom), and the bytes of
    /// its pixels that are in `clip()`. All that paints goes through here, so that the round corners of
    /// the clip are taken off what `paint` does in one place.
    pub fn paint_rows(&mut self, area: [i64; 4], mut paint: impl FnMut(i64, &mut [u8])) {
        let seen = overlap(area, self.clip().map(i64::from));
        let [left, top, right, bottom] = seen;
        if left >= right || top >= bottom {
            return;
        }
        let corners = self.corners.iter().filter_map(|mask| {
            let at = overlap(seen, mask.area()?);
            (at[0] < at[2] && at[1] < at[3]).then_some((mask, at))
        });
        let corners: Vec<(&Mask, [i64; 4])> = corners.collect();
        let mut before = Vec::new();
        let (x0, y0, stride) = (self.x as i64, self.y as i64, self.width as i64);
        for y in top..bottom {
            let row = (y - y0) * stride - x0;
            let row = &mut self.data[(row + left) as usize * 4..(row + right) as usize * 4];
            let is_round = corners.iter().any(|(_, at)| (at[1]..at[3]).contains(&y));
            if is_round {
                before.clear();
                before.extend_from_slice(row);
            }
            paint(y, row);
            for (mask, at) in corners.iter().filter(|(_, at)| is_round && (at[1]..at[3]).contains(&y)) {
                let bytes = (at[0] - left) as usize * 4..(at[2] - left) as usize * 4;
                let pixels = row[bytes.clone()].chunks_exact_mut(4).zip(before[bytes].chunks_exact(4));
                for (x, (pixel, before)) in (at[0]..).zip(pixels) {
                    let cov = mask.at(x, y) as u32;
                    if cov < 255 {
                        for (p, b) in pixel.iter_mut().zip(before) {
                            *p = ((*p as u32 * cov + *b as u32 * (255 - cov) + 127) / 255) as u8;
                        }
                    }
                }
            }
        }
    }

    /// Paints a rect src-over, without anti-aliasing. Each edge goes to the pixel it is nearest to,
    /// at least one apart. Nothing is painted if `w <= 0`, `h <= 0`, the rect ends before the page
    /// starts, or an argument is NaN or infinite.
    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [u8; 4]) {
        let (Some((left, right)), Some((top, bottom))) = (snap(x, w), snap(y, h)) else {
            return;
        };
        let src = premultiply(color);
        let area = [left as i64, top as i64, right as i64, bottom as i64];
        self.paint_area(area, |_, _, pixel| src_over_whole(pixel, src));
    }

    /// Paints `color` src-over, weighted by an 8-bit coverage mask of `cov_width * cov_height`
    /// (row by row) whose top left is at `(gx, gy)`.
    /// Nothing is painted if `coverage` is shorter than that.
    pub fn blit_coverage(
        &mut self,
        coverage: &[u8],
        cov_width: usize,
        cov_height: usize,
        gx: i32,
        gy: i32,
        color: [u8; 4],
    ) {
        match cov_width.checked_mul(cov_height) {
            Some(len) if len > 0 && len <= coverage.len() => {}
            _ => return,
        }
        // `i64`, since `gx + cov_width` may not fit in an `i32`.
        let (left, top) = (gx as i64, gy as i64);
        let area = [left, top, left + cov_width as i64, top + cov_height as i64];
        self.paint_area(area, |x, y, pixel| {
            src_over_covered(pixel, color, coverage[(y - top) as usize * cov_width + (x - left) as usize]);
        });
    }

    /// Paints `color` src-over through `mask`: as `fill_rect` where it is 255, as `blit_coverage` elsewhere.
    /// Nothing is painted if the mask's `coverage` does not have its size.
    pub fn fill_mask(&mut self, mask: &Mask, color: [u8; 4]) {
        let Some(area) = mask.area() else {
            return;
        };
        let src = premultiply(color);
        self.paint_area(area, |x, y, pixel| match mask.at(x, y) {
            255 => src_over_whole(pixel, src),
            cov => src_over_covered(pixel, color, cov),
        });
    }

    /// Paints `layer` src-over at its place on the page, its alpha scaled by `opacity` (0 to 1).
    pub fn composite(&mut self, layer: &Pixmap, opacity: f32) {
        if opacity.is_nan() || opacity <= 0.0 {
            return;
        }
        let opacity = opacity.min(1.0);
        let (x0, y0, stride) = (layer.x as i64, layer.y as i64, layer.width as i64);
        self.paint_area(layer.bounds().map(i64::from), |x, y, pixel| {
            let at = ((y - y0) * stride + x - x0) as usize * 4;
            let src = &layer.data[at..at + 4];
            if src[3] == 0 {
                return;
            }
            let left = 1.0 - src[3] as f32 * opacity / 255.0;
            for (d, s) in pixel.iter_mut().zip(src) {
                *d = (*s as f32 * opacity + *d as f32 * left + 0.5) as u8;
            }
        });
    }

    /// A straight RGBA8 copy, for PNG. Pixels whose alpha is 255 or 0 stay as they are.
    pub fn to_straight_rgba(&self) -> Vec<u8> {
        let mut out = self.data.clone();
        for p in out.chunks_exact_mut(4) {
            if p[3] == 255 || p[3] == 0 {
                continue;
            }
            // The formula of tiny-skia's `demultiply`, which starfish-rs encodes its PNGs with.
            let a = p[3] as f64 / 255.0;
            for c in &mut p[..3] {
                *c = (*c as f64 / a + 0.5) as u8;
            }
        }
        out
    }
}

/// What is in both. It is empty if the left is not below the right, or the top not below the bottom.
fn overlap(a: [i64; 4], b: [i64; 4]) -> [i64; 4] {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]
}

/// The first pixel of a box along one axis and the one after its last, which are whole numbers.
/// `None` for a box that is empty, not finite or before the page.
/// Half a pixel goes up below 0 too, as in Chrome: `round` would lose a box at -0.5 that is 0.9 wide.
fn snap(start: f32, size: f32) -> Option<(f32, f32)> {
    let end = start + size;
    if !(start.is_finite() && size.is_finite()) || size <= 0.0 || end <= 0.0 {
        return None;
    }
    let first = (start + 0.5).floor();
    let end = (end + 0.5).floor().max(first + 1.0);
    // Past 2^24 one more can be the same number.
    (first < end).then_some((first, end))
}

/// Rounds to nearest, as tiny-skia does.
fn premultiply(color: [u8; 4]) -> [u8; 4] {
    let a = color[3] as u32;
    let scale = |c: u8| ((c as u32 * a + 127) / 255) as u8;
    [scale(color[0]), scale(color[1]), scale(color[2]), color[3]]
}

/// Composites the premultiplied `src` over `pixel`.
/// Not `src_over_pixel`: starfish-rs paints rects with tiny-skia, which rounds this way.
fn src_over_whole(pixel: &mut [u8], src: [u8; 4]) {
    let inv = 255 - src[3] as u32;
    for (d, s) in pixel.iter_mut().zip(src) {
        *d = (s as u32 + (*d as u32 * inv + 255) / 256) as u8;
    }
}

/// Composites the straight `color` over `pixel`, its alpha scaled by the coverage `cov`.
fn src_over_covered(pixel: &mut [u8], color: [u8; 4], cov: u8) {
    let a = (cov as u32 * color[3] as u32 / 255) as u8;
    if a != 0 {
        src_over_pixel(pixel, 0, color, a);
    }
}

/// Composites a straight color, premultiplied by `a`, over the premultiplied pixel at `idx`:
/// `dst = src*a + dst*(1-a)`. Each product is truncated, which the golden images depend on.
fn src_over_pixel(buf: &mut [u8], idx: usize, color: [u8; 4], a: u8) {
    let inv = 255 - a as u32;
    let sr = color[0] as u32 * a as u32 / 255;
    let sg = color[1] as u32 * a as u32 / 255;
    let sb = color[2] as u32 * a as u32 / 255;
    buf[idx] = (sr + buf[idx] as u32 * inv / 255) as u8;
    buf[idx + 1] = (sg + buf[idx + 1] as u32 * inv / 255) as u8;
    buf[idx + 2] = (sb + buf[idx + 2] as u32 * inv / 255) as u8;
    buf[idx + 3] = (a as u32 + buf[idx + 3] as u32 * inv / 255) as u8;
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: [u8; 4] = [255, 255, 255, 255];
    const RED: [u8; 4] = [255, 0, 0, 255];

    /// The pixels that `paint` changes on a transparent 6x6 buffer, as (left, top, right, bottom).
    /// They must fill that whole rect.
    fn painted(paint: impl Fn(&mut Pixmap)) -> Option<(u32, u32, u32, u32)> {
        let mut pm = Pixmap::new(6, 6).unwrap();
        paint(&mut pm);
        let (mut l, mut t, mut r, mut b, mut count) = (6, 6, 0, 0, 0);
        for y in 0..6 {
            for x in 0..6 {
                if pm.pixel(x, y).unwrap() != [0; 4] {
                    (l, t, r, b) = (x.min(l), y.min(t), (x + 1).max(r), (y + 1).max(b));
                    count += 1;
                }
            }
        }
        if count == 0 {
            return None;
        }
        assert_eq!(count, (r - l) * (b - t));
        Some((l, t, r, b))
    }

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Option<(u32, u32, u32, u32)> {
        painted(|pm| pm.fill_rect(x, y, w, h, RED))
    }

    #[test]
    fn blend_black_over_white() {
        let mut buf = vec![255u8, 255, 255, 255];
        src_over_pixel(&mut buf, 0, [0, 0, 0, 255], 255);
        assert_eq!(buf, vec![0, 0, 0, 255]);
    }

    #[test]
    fn blend_half_coverage() {
        // half coverage of red over white → ~ (255,128,128) premultiplied.
        let mut buf = vec![255u8, 255, 255, 255];
        src_over_pixel(&mut buf, 0, RED, 128);
        assert_eq!(buf[0], 255); // red stays full
        assert!(buf[1] > 120 && buf[1] < 135);
        assert!(buf[2] > 120 && buf[2] < 135);
        assert_eq!(buf[3], 255);
    }

    #[test]
    fn fill_rect_paints_red() {
        let mut pm = Pixmap::new(4, 4).unwrap();
        pm.fill(WHITE);
        pm.fill_rect(0.0, 0.0, 4.0, 4.0, RED);
        assert_eq!(pm.pixel(1, 1), Some(RED));
    }

    #[test]
    fn blend_truncates_each_product() {
        // 200*100/255 = 78.4, 10*155/255 = 6.07; 99*100/255 = 38.8, 20*155/255 = 12.2;
        // 7*100/255 = 2.7, 30*155/255 = 18.2; 40*155/255 = 24.3.
        let mut buf = vec![9, 10, 20, 30, 40, 9];
        src_over_pixel(&mut buf, 1, [200, 99, 7, 255], 100);
        assert_eq!(buf, vec![9, 78 + 6, 38 + 12, 2 + 18, 100 + 24, 9]);
    }

    #[test]
    fn new_rejects_empty_and_overflowing_sizes() {
        assert_eq!(Pixmap::new(0, 1), None);
        assert_eq!(Pixmap::new(1, 0), None);
        assert_eq!(Pixmap::new(u32::MAX, u32::MAX), None);
        let pm = Pixmap::new(3, 2).unwrap();
        assert_eq!((pm.width(), pm.height()), (3, 2));
        assert_eq!(pm.data(), [0; 24]);
    }

    #[test]
    fn pixel_is_row_major_and_bounded() {
        let mut pm = Pixmap::new(3, 2).unwrap();
        pm.data_mut()[20..].copy_from_slice(&[1, 2, 3, 4]);
        assert_eq!(pm.pixel(2, 1), Some([1, 2, 3, 4]));
        assert_eq!(pm.pixel(3, 0), None);
        assert_eq!(pm.pixel(0, 2), None);
    }

    #[test]
    fn fill_overwrites_with_the_premultiplied_color() {
        let mut pm = Pixmap::new(2, 1).unwrap();
        pm.fill(WHITE);
        // 200*128/255 = 100.4, 100*128/255 = 50.2, 3*128/255 = 1.51.
        pm.fill([200, 100, 3, 128]);
        assert_eq!(pm.data(), [100, 50, 2, 128, 100, 50, 2, 128]);
    }

    #[test]
    fn translucent_rect_blends_like_tiny_skia() {
        // (premultiplied pixel, straight color, result), from `fill_rect` of tiny-skia 0.11.4.
        let cases = [
            ([255, 255, 255, 255], [255, 0, 0, 128], [255, 127, 127, 255]),
            ([10, 200, 90, 255], [200, 99, 7, 100], [85, 161, 58, 255]),
            ([40, 20, 60, 77], [250, 3, 129, 201], [206, 7, 115, 218]),
            ([0, 0, 0, 0], [200, 100, 3, 128], [100, 50, 2, 128]),
            ([10, 20, 30, 40], [255, 255, 255, 0], [10, 20, 30, 40]),
        ];
        for (before, color, after) in cases {
            let mut pm = Pixmap::new(1, 1).unwrap();
            pm.data_mut().copy_from_slice(&before);
            pm.fill_rect(0.0, 0.0, 1.0, 1.0, color);
            assert_eq!(pm.data(), after);
        }
    }

    #[test]
    fn rect_edges_go_to_the_nearest_pixel() {
        let mut pm = Pixmap::new(80, 1).unwrap();
        pm.fill_rect(0.0, 0.0, 70.52, 1.0, RED);
        assert_eq!(pm.pixel(70, 0), Some(RED));
        assert_eq!(pm.pixel(71, 0), Some([0; 4]));

        assert_eq!(rect(0.5, 1.5, 2.0, 2.0), Some((1, 2, 3, 4)));
        assert_eq!(rect(0.49, 1.49, 2.0, 2.0), Some((0, 1, 2, 3)));
        // The right edge is round(x + w), not round(x) + round(w).
        assert_eq!(rect(0.4, 0.4, 1.4, 1.4), Some((0, 0, 2, 2)));
    }

    #[test]
    fn rect_is_at_least_one_pixel() {
        assert_eq!(rect(2.0, 3.0, 0.1, 0.1), Some((2, 3, 3, 4)));
        assert_eq!(rect(2.6, 2.6, 0.1, 2.0), Some((3, 3, 4, 5)));
    }

    #[test]
    fn rect_is_cut_to_the_buffer() {
        assert_eq!(rect(-2.0, -1.0, 4.0, 4.0), Some((0, 0, 2, 3)));
        assert_eq!(rect(4.0, 5.0, 100.0, 100.0), Some((4, 5, 6, 6)));
        assert_eq!(rect(-1e30, -1e30, 2e30, 2e30), Some((0, 0, 6, 6)));
        assert_eq!(rect(-5.0, 0.0, 5.0, 5.0), None);
        // It rounds to -1 and is one pixel wide, so it ends at 0.
        assert_eq!(rect(-1.0, 0.0, 0.2, 5.0), None);
        assert_eq!(rect(6.0, 0.0, 5.0, 5.0), None);
        assert_eq!(rect(1e30, 1e30, 5.0, 5.0), None);
        assert_eq!(rect(-3e38, -3e38, f32::MAX, f32::MAX), Some((0, 0, 6, 6)));
        assert_eq!(rect(3e38, 0.0, f32::MAX, 5.0), None);
    }

    #[test]
    fn empty_and_non_finite_rects_paint_nothing() {
        assert_eq!(rect(1.0, 1.0, 0.0, 2.0), None);
        assert_eq!(rect(1.0, 1.0, 2.0, -1.0), None);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(rect(bad, 1.0, 2.0, 2.0), None);
            assert_eq!(rect(1.0, bad, 2.0, 2.0), None);
            assert_eq!(rect(1.0, 1.0, bad, 2.0), None);
            assert_eq!(rect(1.0, 1.0, 2.0, bad), None);
        }
    }

    #[test]
    fn narrow_rects_are_those_of_chrome() {
        // The pixels Chrome 159 paints of a box from `x` on that is 0.1, 0.3, 0.9 and 1.6 wide, and
        // the same down a page. `round` gives another one for -0.4 and 0.3 and for -0.5 and 0.9.
        let none = (0, 0);
        let table = [
            (-1.5, [none, none, none, none]),
            (-1.0, [none, none, none, (0, 1)]),
            (-0.75, [none, none, none, (0, 1)]),
            (-0.5, [none, none, (0, 1), (0, 1)]),
            (-0.4, [none, none, (0, 1), (0, 1)]),
            (-0.25, [none, (0, 1), (0, 1), (0, 1)]),
            (0.0, [(0, 1), (0, 1), (0, 1), (0, 2)]),
            (0.3, [(0, 1), (0, 1), (0, 1), (0, 2)]),
            (0.5, [(1, 2), (1, 2), (1, 2), (1, 2)]),
            (0.6, [(1, 2), (1, 2), (1, 2), (1, 2)]),
            (1.5, [(2, 3), (2, 3), (2, 3), (2, 3)]),
        ];
        for (start, ends) in table {
            for (size, (first, end)) in [0.1, 0.3, 0.9, 1.6].into_iter().zip(ends) {
                let (across, down) = match (first, end) {
                    (0, 0) => (None, None),
                    _ => (Some((first, 0, end, 6)), Some((0, first, 6, end))),
                };
                assert_eq!(rect(start, 0.0, size, 6.0), across, "x {start} {size}");
                assert_eq!(rect(0.0, start, 6.0, size), down, "y {start} {size}");
            }
        }
    }

    #[test]
    fn coverage_scales_the_color_alpha() {
        let mut pm = Pixmap::new(3, 1).unwrap();
        pm.fill(WHITE);
        pm.blit_coverage(&[0, 128, 255], 3, 1, 0, 0, [0, 0, 0, 200]);
        // 128*200/255 = 100.4, so 255*155/255 = 155 is left; then 255*55/255 = 55.
        assert_eq!(pm.data(), [255, 255, 255, 255, 155, 155, 155, 255, 55, 55, 55, 255]);
    }

    #[test]
    fn coverage_is_cut_to_the_buffer() {
        let blit = |gx: i32, gy: i32| painted(|pm| pm.blit_coverage(&[255; 12], 4, 3, gx, gy, RED));
        assert_eq!(blit(1, 2), Some((1, 2, 5, 5)));
        assert_eq!(blit(-3, -1), Some((0, 0, 1, 2)));
        assert_eq!(blit(4, 5), Some((4, 5, 6, 6)));
        assert_eq!(blit(-4, 0), None);
        assert_eq!(blit(i32::MAX, i32::MAX), None);
        assert_eq!(blit(i32::MIN, i32::MIN), None);

        // What is cut off does not shift the rest of the mask.
        let mut pm = Pixmap::new(2, 1).unwrap();
        pm.blit_coverage(&[1, 2, 3, 4, 5, 6], 3, 2, -1, -1, WHITE);
        assert_eq!(pm.data(), [5, 5, 5, 5, 6, 6, 6, 6]);
    }

    #[test]
    fn empty_or_short_masks_paint_nothing() {
        assert_eq!(painted(|pm| pm.blit_coverage(&[], 0, 0, 1, 1, RED)), None);
        assert_eq!(painted(|pm| pm.blit_coverage(&[], 0, usize::MAX, 1, 1, RED)), None);
        assert_eq!(painted(|pm| pm.blit_coverage(&[255; 3], 2, 2, 1, 1, RED)), None);
        assert_eq!(painted(|pm| pm.blit_coverage(&[255; 3], usize::MAX, 2, 1, 1, RED)), None);
    }

    #[test]
    fn clip_is_the_buffer_on_the_page() {
        assert_eq!(Pixmap::new(3, 2).unwrap().clip(), [0, 0, 3, 2]);
        assert_eq!(Pixmap::new_at(-7, 9, 3, 2).unwrap().clip(), [-7, 9, -4, 11]);
        let far = Pixmap::new_at(i32::MAX - 1, i32::MIN, 3, 2).unwrap();
        assert_eq!(far.clip(), [i32::MAX - 1, i32::MIN, i32::MAX, i32::MIN + 2]);
        assert_eq!(Pixmap::new_at(1, 1, 0, 2), None);
    }

    /// Something of every method that paints, over the edges of all tiles below.
    fn paint_scene(pm: &mut Pixmap) {
        pm.fill_rect(2.4, 1.5, 30.0, 25.0, [200, 99, 7, 100]);
        let coverage: Vec<u8> = (0..180).collect();
        pm.blit_coverage(&coverage, 15, 12, 5, 6, [10, 20, 200, 220]);
        let round = RoundRect { x: 3.5, y: 2.25, width: 28.0, height: 22.0, rx: [9.0; 4], ry: [7.0; 4] };
        let border_box = RoundRect { x: 8.0, width: 9.0, ..round };
        pm.fill_mask(&Mask::shadow(&round, 9.0, &border_box, pm.clip()).unwrap(), [0, 120, 40, 180]);
        let stops = [Stop { at: 0.0, color: [255, 0, 0, 90] }, Stop { at: 1.0, color: [0, 0, 255, 255] }];
        pm.fill_gradient(&Mask::new(&round, None, pm.clip()).unwrap(), (4.0, 3.0), (30.0, 20.0), &stops);
        let image = Image::new(5, 4, (0..80).map(|v| v * 3).collect()).unwrap();
        pm.draw_image(&image, (9.0, 7.0, 21.0, 17.0));
        pm.draw_image(&image, (18.0, 13.0, 5.0, 4.0));
        let mut layer = Pixmap::new_at(11, 9, 14, 13).unwrap();
        layer.fill([90, 200, 30, 140]);
        pm.composite(&layer, 0.6);
    }

    #[test]
    fn tiles_together_are_the_page() {
        let mut page = Pixmap::new(40, 30).unwrap();
        page.fill(WHITE);
        paint_scene(&mut page);
        let tiles = [(0, 0, 17, 12), (17, 0, 23, 12), (0, 12, 17, 18), (17, 12, 23, 18), (-3, -2, 46, 40)];
        for (x0, y0, width, height) in tiles {
            let mut tile = Pixmap::new_at(x0, y0, width, height).unwrap();
            tile.fill(WHITE);
            paint_scene(&mut tile);
            for y in 0..height {
                for x in 0..width {
                    let (px, py) = (x0 + x as i32, y0 + y as i32);
                    // The last tile is larger than the page.
                    if px >= 0 && py >= 0 && px < 40 && py < 30 {
                        assert_eq!(tile.pixel(x, y), page.pixel(px as u32, py as u32), "{px} {py}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_clip_cuts_all_that_paints() {
        let scene = |clip: Option<[i32; 4]>, round: Vec<RoundRect>, paint: fn(&mut Pixmap)| {
            let mut pm = Pixmap::new(40, 30).unwrap();
            pm.fill(WHITE);
            pm.set_clip(clip, round);
            paint(&mut pm);
            pm
        };
        // The second box has its only corner inside the first one.
        let shape = RoundRect { x: 8.0, y: 5.0, width: 24.0, height: 20.0, rx: [0.0, 10.0, 10.0, 0.0], ry: [10.0; 4] };
        let other = RoundRect { x: 4.0, y: -30.0, width: 26.0, height: 40.0, rx: [0.0, 0.0, 24.0, 0.0], ry: [9.0; 4] };
        let clip = [8, 5, 30, 10];
        let masks = [shape, other].map(|s| Mask::inside(&s, [0, 0, 40, 30]).unwrap());
        for (paint, is_one) in [(paint_scene as fn(&mut Pixmap), false), (|pm| pm.fill_rect(0.0, 0.0, 40.0, 30.0, RED), true)] {
            let (all, cut) = (scene(None, Vec::new(), paint), scene(Some(clip), vec![shape, other], paint));
            assert_eq!((all.clip(), cut.clip()), ([0, 0, 40, 30], clip));
            let mut parts = 0;
            for (x, y) in (0..30).flat_map(|y| (0..40).map(move |x| (x, y))) {
                let is_in = (8..30).contains(&x) && (5..10).contains(&y);
                let share = |m: &Mask| if is_in { m.at(x, y) as f32 / 255.0 } else { 0.0 };
                let (a, b) = (share(&masks[0]), share(&masks[1]));
                parts += (a > 0.0 && a < 1.0 && b > 0.0 && b < 1.0) as u32;
                let (full, got) = (all.pixel(x as u32, y as u32).unwrap(), cut.pixel(x as u32, y as u32).unwrap());
                if is_one || a * b == 0.0 || a * b == 1.0 {
                    let want = full.map(|v| 255.0 + (v as f32 - 255.0) * a * b);
                    assert!(got.into_iter().zip(want).all(|(g, w)| (g as f32 - w).abs() <= 1.0), "{x} {y}: {got:?}, not {want:?}");
                }
            }
            assert!(parts > 2, "{parts}");
        }
    }

    #[test]
    fn a_round_clip_has_the_pixels_of_a_round_fill() {
        // Corners that meet and that overlap, on whole and on half pixels, and one that is cut off.
        for (width, rx, ry) in [
            (20.0, [10.0; 4], [10.0; 4]),
            (21.0, [10.5; 4], [10.5; 4]),
            (20.0, [20.0, 0.0, 20.0, 0.0], [20.0, 0.0, 20.0, 0.0]),
            (20.0, [3.0, 12.0, 0.0, 6.5], [14.0, 4.0, 9.0, 6.0]),
        ] {
            for clip in [[2, 3, 2 + width as i32, 23], [5, 3, 19, 12]] {
                let shape = RoundRect { x: 2.0, y: 3.0, width, height: 20.0, rx, ry };
                let mut round = Pixmap::new_at(-1, 1, 30, 30).unwrap();
                round.fill(WHITE);
                let mut cut = round.clone();
                round.fill_mask(&Mask::inside(&shape, clip).unwrap(), RED);
                cut.set_clip(Some(clip), vec![shape]);
                cut.fill_rect(-50.0, -50.0, 200.0, 200.0, RED);
                let off = round.data().iter().zip(cut.data()).map(|(a, b)| a.abs_diff(*b)).max();
                assert!(off <= Some(1), "{shape:?}: {off:?}");
            }
        }
    }

    #[test]
    fn a_clip_can_be_empty_and_go_away() {
        let mut pm = Pixmap::new_at(5, 5, 6, 6).unwrap();
        for clip in [[0, 0, 5, 9], [11, 5, 20, 9], [8, 8, 8, 9], [9, 8, 7, 9], [i32::MAX, 0, i32::MIN, 9]] {
            pm.set_clip(Some(clip), Vec::new());
            assert_eq!(pm.clip(), [5, 5, 5, 5]);
            pm.fill_rect(0.0, 0.0, 50.0, 50.0, RED);
            assert!(pm.data().iter().all(|v| *v == 0), "{clip:?}");
        }
        pm.set_clip(None, Vec::new());
        pm.fill_rect(0.0, 0.0, 50.0, 50.0, RED);
        assert!(pm.data().chunks_exact(4).all(|p| p == RED));
        // A layer is not cut by its own clip when it is put onto the page.
        pm.set_clip(Some([0; 4]), Vec::new());
        let mut page = Pixmap::new(20, 20).unwrap();
        page.composite(&pm, 1.0);
        assert_eq!(page.pixel(10, 10), Some(RED));
    }

    #[test]
    fn mask_paints_as_a_rect_where_it_is_full_and_as_a_glyph_elsewhere() {
        let color = [200, 99, 7, 100];
        let mut pm = Pixmap::new_at(4, 5, 4, 1).unwrap();
        pm.fill([10, 200, 90, 255]);
        let mut other = pm.clone();
        pm.fill_mask(&Mask { x: 4, y: 5, width: 4, height: 1, coverage: vec![0, 90, 254, 255] }, color);
        other.blit_coverage(&[0, 90, 254], 3, 1, 4, 5, color);
        other.fill_rect(7.0, 5.0, 1.0, 1.0, color);
        assert_eq!(pm, other);
        assert_eq!(pm.pixel(0, 0), Some([10, 200, 90, 255]));
        assert_eq!(pm.pixel(3, 0), Some([85, 161, 58, 255]));
    }

    #[test]
    fn layers_composite_like_tiny_skia() {
        // (pixel, layer's pixel, opacity, result), from `draw_pixmap` of tiny-skia 0.11.4.
        let cases = [
            ([255, 255, 255, 255], [128, 0, 0, 128], 1.0, [255, 127, 127, 255]),
            ([255, 255, 255, 255], [255, 0, 0, 255], 0.5, [255, 128, 128, 255]),
            ([10, 200, 90, 255], [60, 30, 10, 77], 0.3, [27, 191, 85, 255]),
            ([40, 20, 60, 77], [100, 3, 79, 201], 0.7, [88, 11, 82, 175]),
            ([0, 0, 0, 0], [100, 50, 3, 128], 0.25, [25, 13, 1, 32]),
            ([10, 20, 30, 40], [0, 0, 0, 0], 0.9, [10, 20, 30, 40]),
            // Opacity is cut to 0..=1, and NaN is 0.
            ([10, 20, 30, 40], [200, 100, 50, 255], 7.0, [200, 100, 50, 255]),
            ([10, 20, 30, 40], [200, 100, 50, 255], 0.0, [10, 20, 30, 40]),
            ([10, 20, 30, 40], [200, 100, 50, 255], -1.0, [10, 20, 30, 40]),
            ([10, 20, 30, 40], [200, 100, 50, 255], f32::NAN, [10, 20, 30, 40]),
        ];
        for (before, over, opacity, after) in cases {
            let mut pm = Pixmap::new_at(3, 4, 1, 1).unwrap();
            pm.data_mut().copy_from_slice(&before);
            let mut layer = Pixmap::new_at(2, 3, 2, 2).unwrap();
            layer.data_mut()[12..].copy_from_slice(&over);
            pm.composite(&layer, opacity);
            assert_eq!(pm.data(), after, "{over:?} at {opacity}");
        }
        let mut pm = Pixmap::new(2, 2).unwrap();
        pm.composite(&Pixmap::new_at(i32::MIN, i32::MAX, 5, 5).unwrap(), 1.0);
        assert_eq!(pm.data(), [0; 16]);
    }

    #[test]
    fn straight_copy_divides_by_alpha() {
        let mut pm = Pixmap::new(4, 1).unwrap();
        // 50*255/100 = 127.5 and 33*255/100 = 84.15; a color above its alpha saturates.
        let pixels = [9, 8, 7, 255, 0, 0, 0, 0, 50, 33, 100, 100, 200, 0, 0, 100];
        pm.data_mut().copy_from_slice(&pixels);
        let straight = [9, 8, 7, 255, 0, 0, 0, 0, 128, 84, 255, 100, 255, 0, 0, 100];
        assert_eq!(pm.to_straight_rgba(), straight);
    }
}
