// Ported from starfish-rs crates/paint/src/raster.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
// The edge rule of `fill_rect` is from the same file @ 8866dd1.

/// A buffer of premultiplied RGBA8 pixels, row by row: `data.len() == width * height * 4`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixmap {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl Pixmap {
    /// A transparent black buffer. `None` if a side is 0 or `width * height * 4` overflows `usize`.
    pub fn new(width: u32, height: u32) -> Option<Pixmap> {
        if width == 0 || height == 0 {
            return None;
        }
        let len = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
        Some(Pixmap { width, height, data: vec![0; len] })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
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

    /// Paints a rect src-over, without anti-aliasing. Each edge goes to the pixel it is nearest to,
    /// at least one apart, and is then cut to the buffer.
    /// Nothing is painted if `w <= 0`, `h <= 0` or an argument is NaN or infinite.
    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [u8; 4]) {
        if !(x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite()) || w <= 0.0 || h <= 0.0 {
            return;
        }
        let (left, top) = (x.round(), y.round());
        let right = (x + w).round().max(left + 1.0);
        let bottom = (y + h).round().max(top + 1.0);
        // The casts take what is below 0 to 0.
        let (left, right) = (left as usize, (right as usize).min(self.width as usize));
        let (top, bottom) = (top as usize, (bottom as usize).min(self.height as usize));
        let src = premultiply(color);
        let inv = 255 - color[3] as u32;
        for py in top..bottom {
            for px in left..right {
                let idx = (py * self.width as usize + px) * 4;
                // Not `src_over_pixel`: starfish-rs paints rects with tiny-skia, which rounds this way.
                for i in 0..4 {
                    let dst = self.data[idx + i] as u32;
                    self.data[idx + i] = (src[i] as u32 + (dst * inv + 255) / 256) as u8;
                }
            }
        }
    }

    /// Paints `color` src-over, weighted by an 8-bit coverage mask of `cov_width * cov_height`
    /// (row by row) whose top left is at `(gx, gy)`, cut to the buffer.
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
        // `i64`, since `gx + col` may not fit in an `i32`.
        let (pw, ph) = (self.width as i64, self.height as i64);
        for row in 0..cov_height {
            let py = gy as i64 + row as i64;
            if py < 0 || py >= ph {
                continue;
            }
            for col in 0..cov_width {
                let px = gx as i64 + col as i64;
                if px < 0 || px >= pw {
                    continue;
                }
                let cov = coverage[row * cov_width + col];
                let a = (cov as u32 * color[3] as u32 / 255) as u8;
                if a == 0 {
                    continue;
                }
                let idx = ((py * pw + px) as usize) * 4;
                src_over_pixel(&mut self.data, idx, color, a);
            }
        }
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

/// Rounds to nearest, as tiny-skia does.
fn premultiply(color: [u8; 4]) -> [u8; 4] {
    let a = color[3] as u32;
    let scale = |c: u8| ((c as u32 * a + 127) / 255) as u8;
    [scale(color[0]), scale(color[1]), scale(color[2]), color[3]]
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
    fn straight_copy_divides_by_alpha() {
        let mut pm = Pixmap::new(4, 1).unwrap();
        // 50*255/100 = 127.5 and 33*255/100 = 84.15; a color above its alpha saturates.
        let pixels = [9, 8, 7, 255, 0, 0, 0, 0, 50, 33, 100, 100, 200, 0, 0, 100];
        pm.data_mut().copy_from_slice(&pixels);
        let straight = [9, 8, 7, 255, 0, 0, 0, 0, 128, 84, 255, 100, 255, 0, 0, 100];
        assert_eq!(pm.to_straight_rgba(), straight);
    }
}
