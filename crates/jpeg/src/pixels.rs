//! From the samples of the components to RGBA. T.81 does not say how. The filters are triangles, whose centers are
//! those of the pixels, and the colors are those of JFIF. How both are rounded, which sampling ratios get a filter and
//! how the kind of color is guessed follow libjpeg-turbo's jdsample.c, jdmainct.c, jdcolor.c and jdapimin.c, rewritten
//! and changed.

use crate::{Component, Frame, Tables};

#[derive(Clone, Copy)]
pub enum Color {
    Gray,
    Rgb,
    YCbCr,
    /// Both with 0 for full ink.
    Cmyk,
    Ycck,
}

impl Color {
    /// Follows libjpeg's jdapimin.c.
    pub fn of(frame: &Frame, tables: &Tables) -> Color {
        let ids: Vec<u8> = frame.components.iter().map(|c| c.id).collect();
        match (ids.len(), tables.adobe) {
            (1, _) => Color::Gray,
            (3, _) if tables.jfif => Color::YCbCr,
            (3, Some(0)) => Color::Rgb,
            (3, None) if ids == *b"RGB" => Color::Rgb,
            (3, _) => Color::YCbCr,
            (_, None | Some(0)) => Color::Cmyk,
            _ => Color::Ycck,
        }
    }
}

/// Only the first `shown` rows, and the others stay transparent.
pub fn draw(frame: &Frame, shown: usize, color: Color) -> Vec<u8> {
    let mut rgba = vec![0; frame.width * frame.height * 4];
    // The rows of the components in the size of the image. A few samples more can come out of the last one.
    let mut rows: Vec<Vec<u8>> =
        frame.components.iter().map(|c| vec![0; c.width * (frame.max_h / c.h)]).collect();
    let mut sums = vec![0; frame.width];
    for (y, out) in rgba.chunks_exact_mut(frame.width * 4).take(shown).enumerate() {
        for (component, row) in frame.components.iter().zip(&mut rows) {
            upsample(component, frame.max_h / component.h, frame.max_v / component.v, y, &mut sums, row);
        }
        convert(color, &rows, out);
    }
    rgba
}

/// Whether `upsample` with the same `h` and `v` takes samples from two rows.
pub fn is_filtered_down(component: &Component, h: usize, v: usize) -> bool {
    v == 2 && (h == 1 || h == 2 && component.width > 2)
}

/// Row `y` of the image from a component that has one sample for `h` columns and `v` rows.
/// Follows libjpeg-turbo's jdsample.c, and jdmainct.c for the rows at the border.
fn upsample(component: &Component, h: usize, v: usize, y: usize, sums: &mut [u16], out: &mut [u8]) {
    let row = |y: usize| &component.plane[y * component.stride..][..component.width];
    let near = row(y / v);
    // The filters take 3/4 of the nearest sample and 1/4 of the next one, which is the same one at the border.
    // Every second result is rounded up less, so that they are not too bright on the whole.
    let upper = y % 2 == 0;
    let far = if upper { (y / v).saturating_sub(1) } else { (y / v + 1).min(component.height - 1) };
    let sums = &mut sums[..component.width];
    match (h, v) {
        (1, 1) => out.copy_from_slice(near),
        (1, 2) => {
            let half = if upper { 1 } else { 2 };
            for ((out, &a), &b) in out.iter_mut().zip(near).zip(row(far)) {
                *out = ((a as u16 * 3 + b as u16 + half) >> 2) as u8;
            }
        }
        (2, 1) if component.width > 2 => {
            for (sum, &a) in sums.iter_mut().zip(near) {
                *sum = a as u16;
            }
            widen(sums, 2, [1, 2], out);
        }
        (2, 2) if component.width > 2 => {
            for ((sum, &a), &b) in sums.iter_mut().zip(near).zip(row(far)) {
                *sum = a as u16 * 3 + b as u16;
            }
            widen(sums, 4, [8, 7], out);
        }
        _ => {
            for (out, &a) in out.chunks_exact_mut(h).zip(near) {
                out.fill(a);
            }
        }
    }
}

/// Two samples from each of `from`, divided by `2^shift` after `halves` are added to the left and the right one.
/// Follows libjpeg's jdsample.c.
fn widen(from: &[u16], shift: u32, halves: [u16; 2], out: &mut [u8]) {
    let mut left = from[0];
    let nexts = from[1..].iter().chain(from.last());
    for ((out, &this), &right) in out.chunks_exact_mut(2).zip(from).zip(nexts) {
        out[0] = ((this * 3 + left + halves[0]) >> shift) as u8;
        out[1] = ((this * 3 + right + halves[1]) >> shift) as u8;
        left = this;
    }
}

fn convert(color: Color, rows: &[Vec<u8>], out: &mut [u8]) {
    let out = out.chunks_exact_mut(4);
    if let Color::Gray = color {
        for (out, &gray) in out.zip(&rows[0]) {
            out.copy_from_slice(&[gray, gray, gray, 255]);
        }
        return;
    }
    let pixels = out.zip(&rows[0]).zip(&rows[1]).zip(&rows[2]);
    match color {
        Color::YCbCr => {
            for (((out, &y), &cb), &cr) in pixels {
                let [r, g, b] = rgb(y, cb, cr);
                out.copy_from_slice(&[r, g, b, 255]);
            }
        }
        Color::Cmyk => {
            for ((((out, &c), &m), &y), &k) in pixels.zip(&rows[3]) {
                out.copy_from_slice(&[ink(c, k), ink(m, k), ink(y, k), 255]);
            }
        }
        Color::Ycck => {
            for ((((out, &y), &cb), &cr), &k) in pixels.zip(&rows[3]) {
                let [r, g, b] = rgb(y, cb, cr).map(|v| ink(255 - v, k));
                out.copy_from_slice(&[r, g, b, 255]);
            }
        }
        _ => {
            for (((out, &r), &g), &b) in pixels {
                out.copy_from_slice(&[r, g, b, 255]);
            }
        }
    }
}

/// The light that is left by an ink and black, rounded down as Chrome does.
fn ink(value: u8, black: u8) -> u8 {
    (value as u32 * black as u32 / 255) as u8
}

/// JFIF 1.02: 1.402, 0.34414, 0.71414 and 1.772, times 2^16. Follows libjpeg's jdcolor.c.
#[inline(always)]
fn rgb(y: u8, cb: u8, cr: u8) -> [u8; 3] {
    let (y, cb, cr) = (y as i32, cb as i32 - 128, cr as i32 - 128);
    [
        (y + ((91_881 * cr + 32_768) >> 16)).clamp(0, 255) as u8,
        (y + ((-22_554 * cb - 46_802 * cr + 32_768) >> 16)).clamp(0, 255) as u8,
        (y + ((116_130 * cb + 32_768) >> 16)).clamp(0, 255) as u8,
    ]
}
