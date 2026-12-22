// Ported from starfish-rs crates/paint/src/{raster,gradient}.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
// The colors are mixed premultiplied, as CSS says; that file has tiny-skia do it in steps.

use super::{Mask, Pixmap};

/// A point of a gradient: `at` is its place on the line, where 0 is the start and 1 the end, and is
/// not less than that of the one before. The color is straight RGBA.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stop {
    pub at: f32,
    pub color: [u8; 4],
}

impl Pixmap {
    /// Paints the linear gradient along the line `from`..`to` src-over through `mask`. A pixel has the
    /// color at its center. Where two stops meet it is the later one's, and so is all of the
    /// gradient if the line has no length.
    /// Nothing is painted without stops, if a value is not finite, or if `mask` does not have its size.
    pub fn fill_gradient(&mut self, mask: &Mask, from: (f32, f32), to: (f32, f32), stops: &[Stop]) {
        let mut places = [from.0, from.1, to.0, to.1].into_iter().chain(stops.iter().map(|s| s.at));
        let Some(area) = mask.area().filter(|_| !stops.is_empty() && places.all(|v| v.is_finite())) else {
            return;
        };
        let stops: Vec<(f64, [f32; 4])> = stops.iter().map(|s| (s.at as f64, premultiplied(s.color))).collect();
        let from = (from.0 as f64, from.1 as f64);
        let along = (to.0 as f64 - from.0, to.1 as f64 - from.1);
        let square = along.0 * along.0 + along.1 * along.1;
        self.paint_area(area, |x, y, pixel| {
            let cov = mask.at(x, y);
            if cov == 0 {
                return;
            }
            let (dx, dy) = (x as f64 + 0.5 - from.0, y as f64 + 0.5 - from.1);
            let t = if square > 0.0 { (dx * along.0 + dy * along.1) / square } else { f64::INFINITY };
            let color = color_at(&stops, t);
            let cov = cov as f32 / 255.0;
            let left = 1.0 - color[3] * cov / 255.0;
            for (d, c) in pixel.iter_mut().zip(color) {
                *d = (c * cov + *d as f32 * left + 0.5) as u8;
            }
        });
    }
}

/// In 0..=255.
fn premultiplied([r, g, b, a]: [u8; 4]) -> [f32; 4] {
    let scale = |c: u8| c as f32 * a as f32 / 255.0;
    [scale(r), scale(g), scale(b), a as f32]
}

fn color_at(stops: &[(f64, [f32; 4])], t: f64) -> [f32; 4] {
    let next = stops.partition_point(|s| s.0 <= t);
    let Some(&(end, b)) = stops.get(next) else {
        return stops[stops.len() - 1].1;
    };
    if next == 0 {
        return b;
    }
    let (start, a) = stops[next - 1];
    let way = ((t - start) / (end - start)) as f32;
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * way)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 100, 255, 255];

    /// A gradient over all of a white `width` x `height` page.
    fn paint(width: u32, height: u32, from: (f32, f32), to: (f32, f32), stops: &[Stop]) -> Pixmap {
        let mut pm = Pixmap::new(width, height).unwrap();
        pm.fill([255; 4]);
        let (width, height) = (width as usize, height as usize);
        let mask = Mask { x: 0, y: 0, width, height, coverage: vec![255; width * height] };
        pm.fill_gradient(&mask, from, to, stops);
        pm
    }

    /// Compares the red, green and blue of all pixels.
    fn assert_colors(pm: &Pixmap, want: &[[u8; 3]]) {
        let got: Vec<&[u8]> = pm.data().chunks_exact(4).map(|p| &p[..3]).collect();
        assert_eq!(got, want);
    }

    #[test]
    fn opaque_gradients_are_those_of_tiny_skia() {
        // From `LinearGradient` of tiny-skia 0.11.4.
        let ramp = [Stop { at: 0.0, color: RED }, Stop { at: 1.0, color: BLUE }];
        let want = [[234, 8, 21], [191, 25, 64], [149, 42, 106], [106, 58, 149], [64, 75, 191], [21, 92, 234]];
        assert_colors(&paint(6, 1, (0.0, 0.0), (6.0, 0.0), &ramp), &want);

        // Aslant, with a hard stop in the middle, and one color before the first and after the last.
        let stops = [
            Stop { at: 0.25, color: RED },
            Stop { at: 0.5, color: BLUE },
            Stop { at: 0.5, color: [9, 9, 9, 255] },
            Stop { at: 0.75, color: [80, 90, 100, 255] },
        ];
        let want = [
            [[255, 0, 0], [245, 4, 10], [122, 52, 133], [9, 9, 9]],
            [[204, 20, 51], [82, 68, 173], [20, 22, 24], [54, 61, 67]],
            [[41, 84, 214], [32, 35, 38], [66, 74, 82], [80, 90, 100]],
        ];
        assert_colors(&paint(4, 3, (0.0, 0.0), (3.0, 4.0), &stops), want.as_flattened());
    }

    #[test]
    fn colors_are_mixed_premultiplied() {
        // Red to transparent black: half way it is a half red, not a half dark red.
        let stops = [Stop { at: 0.0, color: RED }, Stop { at: 1.0, color: [0; 4] }];
        assert_colors(&paint(1, 1, (0.0, 0.0), (1.0, 0.0), &stops), &[[255, 128, 128]]);
        // Three quarters green of alpha 40 and a quarter red: r 63.75, g 30, a 93.75.
        let stops = [Stop { at: 0.0, color: RED }, Stop { at: 1.0, color: [0, 255, 0, 40] }];
        let mut pm = Pixmap::new(1, 1).unwrap();
        let mut mask = Mask { x: 0, y: 0, width: 1, height: 1, coverage: vec![255] };
        pm.fill_gradient(&mask, (-1.0, 0.0), (1.0, 0.0), &stops);
        assert_eq!(pm.data(), [64, 30, 0, 94]);
        // At 51 of 255 a fifth of that: 12.75, 6, 18.75.
        mask.coverage = vec![51];
        let mut pm = Pixmap::new(1, 1).unwrap();
        pm.fill_gradient(&mask, (-1.0, 0.0), (1.0, 0.0), &stops);
        assert_eq!(pm.data(), [13, 6, 0, 19]);
        // On white, 1 - 18.75 / 255 of which is left.
        pm.fill([255; 4]);
        pm.fill_gradient(&mask, (-1.0, 0.0), (1.0, 0.0), &stops);
        assert_eq!(pm.data(), [249, 242, 236, 255]);
    }

    #[test]
    fn places_may_be_outside_the_line() {
        // At 1 / 6 and 5 / 6 of the way from -1 to 2: 7 / 18 and 11 / 18.
        let stops = [Stop { at: -1.0, color: [0, 0, 0, 255] }, Stop { at: 2.0, color: [180, 180, 180, 255] }];
        let pm = paint(3, 1, (0.0, 0.0), (3.0, 0.0), &stops);
        assert_colors(&pm, &[[70; 3], [90; 3], [110; 3]]);
        assert_colors(&paint(1, 1, (0.0, 0.0), (1.0, 0.0), &stops[1..]), &[[180; 3]]);
    }

    #[test]
    fn a_line_without_length_has_the_last_color() {
        let stops = [Stop { at: 0.0, color: RED }, Stop { at: 1.0, color: [7, 8, 9, 255] }];
        assert_colors(&paint(2, 1, (1.0, 1.0), (1.0, 1.0), &stops), &[[7, 8, 9]; 2]);
    }

    #[test]
    fn bad_gradients_paint_nothing() {
        let white = [[255; 3]];
        let stops = [Stop { at: 0.0, color: RED }, Stop { at: 1.0, color: BLUE }];
        assert_colors(&paint(1, 1, (0.0, 0.0), (1.0, 0.0), &[]), &white);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_colors(&paint(1, 1, (bad, 0.0), (1.0, 0.0), &stops), &white);
            assert_colors(&paint(1, 1, (0.0, 0.0), (1.0, bad), &stops), &white);
            let stops = [stops[0], Stop { at: bad, color: BLUE }];
            assert_colors(&paint(1, 1, (0.0, 0.0), (1.0, 0.0), &stops), &white);
        }
        // The largest there are.
        let far = paint(1, 1, (-3e38, -3e38), (3e38, 3e38), &stops);
        assert_colors(&far, &[[128, 50, 128]]);
    }
}
