// Ported from starfish-rs crates/paint/src/{raster,image_store}.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).

use super::{snap, src_over_pixel, Pixmap};

/// A decoded image, straight RGBA8, and its halves down to 1 x 1: drawing it much smaller from a
/// few of its pixels would be jagged.
#[derive(Debug, Clone)]
pub struct Image {
    levels: Vec<(u32, u32, Vec<u8>)>,
}

impl Image {
    /// `None` if a side is 0 or `rgba.len() != width * height * 4`.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Option<Image> {
        let len = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
        if len == 0 || rgba.len() != len {
            return None;
        }
        let mut levels = vec![(width, height, rgba)];
        while let Some((width, height, rgba)) = levels.last().filter(|l| (l.0, l.1) != (1, 1)) {
            let half = half(*width as usize, *height as usize, rgba);
            levels.push(half);
        }
        Some(Image { levels })
    }

    pub fn width(&self) -> u32 {
        self.levels[0].0
    }

    pub fn height(&self) -> u32 {
        self.levels[0].1
    }
}

/// The image at half its size: each pixel is the mean of those it stands for, by their alpha.
fn half(width: usize, height: usize, rgba: &[u8]) -> (u32, u32, Vec<u8>) {
    let (w, h) = ((width / 2).max(1), (height / 2).max(1));
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (mut sum, mut count) = ([0u32; 4], 0);
            for row in y * height / h..(y + 1) * height / h {
                for column in x * width / w..(x + 1) * width / w {
                    let at = (row * width + column) * 4;
                    let p = &rgba[at..at + 4];
                    let a = p[3] as u32;
                    sum = [sum[0] + p[0] as u32 * a, sum[1] + p[1] as u32 * a, sum[2] + p[2] as u32 * a, sum[3] + a];
                    count += 1;
                }
            }
            let a = sum[3].max(1);
            out.extend([sum[0] / a, sum[1] / a, sum[2] / a, sum[3] / count].map(|v| v as u8));
        }
    }
    (w as u32, h as u32, out)
}

impl Pixmap {
    /// Paints `image` src-over, stretched to `dest` (x, y, width, height), whose edges go to the pixels
    /// those of `fill_rect` go to: as it is if it has that size, else bilinear.
    pub fn draw_image(&mut self, image: &Image, dest: (f32, f32, f32, f32)) {
        let (Some((left, right)), Some((top, bottom))) = (snap(dest.0, dest.2), snap(dest.1, dest.3)) else {
            return;
        };
        let (width, height) = (right - left, bottom - top);
        let same_size = (width, height) == (image.width() as f32, image.height() as f32);
        // From the smallest half that still has a pixel for each one drawn. A side of 1 is not halved.
        let halves = image.levels.iter().take_while(|l| l.0 as f32 >= 2.0 * width && l.1 as f32 >= 2.0 * height);
        let (w, h, rgba) = &image.levels[halves.count()];
        let (w, h) = (*w as usize, *h as usize);
        let area = [left as i64, top as i64, right as i64, bottom as i64];
        self.paint_area(area, |x, y, pixel| {
            // Of the pixel's center, where those of the image are whole numbers.
            let fx = (x as f32 - left + 0.5) / width * w as f32 - 0.5;
            let fy = (y as f32 - top + 0.5) / height * h as f32 - 0.5;
            let [r, g, b, a] = match same_size {
                true => texel(rgba, w, h, x as f32 - left, y as f32 - top),
                false => bilinear(rgba, w, h, fx, fy),
            };
            if a != 0 {
                src_over_pixel(pixel, 0, [r, g, b, a], a);
            }
        });
    }
}

/// The pixel of a `w` x `h` image that is nearest to `(x, y)`, which are whole numbers.
fn texel(rgba: &[u8], w: usize, h: usize, x: f32, y: f32) -> [u8; 4] {
    // The casts take what is below 0 to 0.
    let at = ((y as usize).min(h - 1) * w + (x as usize).min(w - 1)) * 4;
    [rgba[at], rgba[at + 1], rgba[at + 2], rgba[at + 3]]
}

/// The mean of the four pixels around `(x, y)`, by how near they are and by their alpha.
fn bilinear(rgba: &[u8], w: usize, h: usize, x: f32, y: f32) -> [u8; 4] {
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (x - x0, y - y0);
    let mut sum = [0.0f32; 4];
    for (x, y, weight) in [
        (x0, y0, (1.0 - tx) * (1.0 - ty)),
        (x0 + 1.0, y0, tx * (1.0 - ty)),
        (x0, y0 + 1.0, (1.0 - tx) * ty),
        (x0 + 1.0, y0 + 1.0, tx * ty),
    ] {
        let p = texel(rgba, w, h, x, y);
        let a = weight * p[3] as f32;
        for i in 0..3 {
            sum[i] += a * p[i] as f32;
        }
        sum[3] += a;
    }
    let of = |v: f32| (v / sum[3].max(1e-3)).round() as u8;
    [of(sum[0]), of(sum[1]), of(sum[2]), sum[3].round() as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    fn image(width: u32, height: u32, pixels: &[[u8; 4]]) -> Image {
        Image::new(width, height, pixels.concat()).unwrap()
    }

    /// `image` stretched over all of a white `width` x `height` page: its red, green and blue.
    fn stretched(image: &Image, width: u32, height: u32) -> Vec<[u8; 3]> {
        let mut pm = Pixmap::new(width, height).unwrap();
        pm.fill([255; 4]);
        pm.draw_image(image, (0.0, 0.0, width as f32, height as f32));
        pm.data().chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect()
    }

    /// The pixels `image` changes on a transparent 4 x 4 page at (10, 20) when drawn to `dest`.
    fn drawn(image: &Image, dest: (f32, f32, f32, f32)) -> Vec<(u32, u32)> {
        let mut pm = Pixmap::new_at(10, 20, 4, 4).unwrap();
        pm.draw_image(image, dest);
        (0..16).map(|i| (i % 4, i / 4)).filter(|&(x, y)| pm.pixel(x, y) != Some([0; 4])).collect()
    }

    #[test]
    fn new_rejects_empty_and_wrong_sizes() {
        for (width, height, len) in [(0, 1, 0), (1, 0, 0), (2, 2, 15), (2, 2, 17), (u32::MAX, u32::MAX, 4)] {
            assert!(Image::new(width, height, vec![0; len]).is_none());
        }
        let image = Image::new(5, 3, vec![0; 60]).unwrap();
        assert_eq!((image.width(), image.height()), (5, 3));
        let sizes: Vec<(u32, u32)> = image.levels.iter().map(|l| (l.0, l.1)).collect();
        assert_eq!(sizes, [(5, 3), (2, 1), (1, 1)]);
    }

    #[test]
    fn blit_downscale_samples_correct_color() {
        // A 4x4 source (left half red, right half blue) scaled down to 2x2.
        let image = image(4, 4, &[RED, RED, BLUE, BLUE].repeat(4));
        assert_eq!(stretched(&image, 2, 2), [[255, 0, 0], [0, 0, 255]].repeat(2));
    }

    #[test]
    fn stretching_is_that_of_starfish_rs() {
        // From `blit_image` @ 8866dd1. The last pixel is transparent, so its color does not count.
        let image = image(2, 2, &[RED, BLUE, [0, 255, 0, 128], [9, 9, 9, 0]]);
        let up = [
            [[255, 0, 0], [191, 0, 64], [64, 0, 191], [0, 0, 255]],
            [[191, 127, 63], [174, 127, 110], [143, 126, 207], [127, 127, 255]],
            [[127, 255, 127], [159, 255, 159], [223, 255, 223], [255, 255, 255]],
        ];
        assert_eq!(stretched(&image, 4, 3), up.as_flattened());
        assert_eq!(stretched(&image, 2, 2), [[255, 0, 0], [0, 0, 255], [127, 255, 127], [255, 255, 255]]);
        assert_eq!(stretched(&image, 1, 1), [[158, 127, 158]]);
    }

    #[test]
    fn halves_weigh_colors_by_alpha() {
        // 3 wide: the half is the mean of all three. (200 * 255 + 100 * 51) / 306 = 183.3.
        let (w, h, half) = half(3, 1, &[200, 0, 0, 255, 100, 0, 0, 51, 0, 77, 0, 0]);
        assert_eq!((w, h, half), (1, 1, vec![183, 0, 0, 102]));
        // 3 and 5 high: the last row takes what is left over.
        let gray = |v: u8| [v, v, v, 255];
        assert_eq!(super::half(1, 3, &[gray(0), gray(30), gray(90)].concat()).2, gray(40));
        let five = [gray(0), gray(10), gray(20), gray(60), gray(100)].concat();
        assert_eq!(super::half(1, 5, &five).2, [gray(5), gray(60)].concat());
    }

    #[test]
    fn a_half_has_to_be_large_enough_both_ways() {
        let stripes = image(8, 8, &[RED, BLUE].repeat(32));
        assert_eq!(stretched(&stripes, 4, 4), [[127, 0, 127]; 16]);
        // Enough across but not down, and the other way round: from the image itself.
        assert_eq!(stretched(&stripes, 2, 5), [[128, 0, 128]; 10]);
        let rows: Vec<[u8; 4]> = (0..64).map(|i| if i / 8 % 2 == 0 { RED } else { BLUE }).collect();
        assert_eq!(stretched(&image(8, 8, &rows), 5, 2), [[128, 0, 128]; 10]);
    }

    #[test]
    fn edges_go_where_those_of_fill_rect_go() {
        let red = image(1, 1, &[RED]);
        let huge = (-1e30, -1e30, 2e30, 2e30);
        for dest in [(11.5, 20.4, 1.2, 1.2), (10.0, 20.0, 0.1, 0.1), huge, (13.0, 5.0, 99.0, 16.0)] {
            let mut pm = Pixmap::new_at(10, 20, 4, 4).unwrap();
            pm.fill_rect(dest.0, dest.1, dest.2, dest.3, RED);
            let mut other = Pixmap::new_at(10, 20, 4, 4).unwrap();
            other.draw_image(&red, dest);
            assert_eq!(pm, other, "{dest:?}");
        }
        assert_eq!(drawn(&red, (11.5, 20.4, 1.2, 1.2)), [(2, 0), (2, 1)]);
    }

    #[test]
    fn what_is_cut_off_does_not_move_the_rest() {
        let colors: Vec<[u8; 4]> = (0..12).map(|i| [i * 20, 0, 0, 255]).collect();
        let mut pm = Pixmap::new_at(10, 20, 2, 2).unwrap();
        pm.draw_image(&image(4, 3, &colors), (8.0, 19.0, 4.0, 3.0));
        assert_eq!(pm.data(), [colors[6], colors[7], colors[10], colors[11]].concat());
    }

    #[test]
    fn bad_places_paint_nothing() {
        let red = image(1, 1, &[RED]);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 3e38, -3e38, 2147483648.0] {
            assert_eq!(drawn(&red, (bad, 20.0, 4.0, 4.0)), []);
            assert_eq!(drawn(&red, (10.0, bad, 4.0, 4.0)), []);
        }
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -3.0] {
            assert_eq!(drawn(&red, (10.0, 20.0, bad, 4.0)), []);
            assert_eq!(drawn(&red, (10.0, 20.0, 4.0, bad)), []);
        }
        assert_eq!(drawn(&red, (3e38, 20.0, 3e38, 4.0)), []);
        assert_eq!(drawn(&red, (10.0, 20.0, 3e38, 3e38)).len(), 16);
    }
}
