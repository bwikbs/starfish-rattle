// Ported from starfish-rs crates/paint/src/raster.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
// The pen arithmetic of glyph runs is from the same file @ 8866dd1.
//! Draws a display list onto a white page.

use starfish_font::FontDb;
use starfish_raster::Pixmap;
use starfish_style::Rgba;

use crate::display::PaintCmd;

/// Draws `cmds` in order on a white image of `width × height`, or 1×1 if there can be none of that size.
pub fn rasterize(cmds: &[PaintCmd], width: u32, height: u32, fonts: &FontDb) -> Pixmap {
    let mut pixmap = Pixmap::new(width, height).or_else(|| Pixmap::new(1, 1)).expect("1x1 is a valid size");
    pixmap.fill([255; 4]);
    for cmd in cmds {
        match cmd {
            PaintCmd::FillRect { rect, color } => {
                pixmap.fill_rect(rect.x, rect.y, rect.width, rect.height, rgba8(*color));
            }
            PaintCmd::GlyphRun { origin, text, font_size, weight, color, ascent } => {
                let baseline = origin.1 + ascent;
                let mut pen_x = origin.0;
                for g in fonts.shape(text, weight.0, *font_size) {
                    // `y_offset` points up and the page's y points down.
                    let at = (pen_x + g.x_offset, baseline - g.y_offset);
                    let seen = fonts
                        .glyph_box(g.face, g.glyph_id, *font_size)
                        .is_some_and(|b| !is_off_page(b, at, width, height));
                    if seen {
                        let bmp = fonts.rasterize_indexed_glyph(g.face, g.glyph_id, *font_size);
                        let gx = round_half_up(at.0 + bmp.left as f32) as i32;
                        let gy = round_half_up(at.1 - bmp.top as f32) as i32;
                        pixmap.blit_coverage(&bmp.coverage, bmp.width, bmp.height, gx, gy, rgba8(*color));
                    }
                    pen_x += g.x_advance;
                }
            }
        }
    }
    pixmap
}

/// `v.round()`, but halves below 0 go up as those above 0 do. A box or a line of text then moves as
/// one when it is partly off the page. Chrome rounds this way; starfish-rs takes -0.5 to -1.
pub(crate) fn round_half_up(v: f32) -> f32 {
    let nearest = v.round();
    if nearest - v == -0.5 { nearest + 1.0 } else { nearest }
}

/// Whether a glyph with this `FontDb::glyph_box` cannot have a pixel on the page when its pen is at `at`.
/// Never true if `at` is not finite.
fn is_off_page([left, bottom, right, top]: [f32; 4], at: (f32, f32), width: u32, height: u32) -> bool {
    // Rounding to whole pixels moves a mask by less than 3, and `f32` is less exact far from 0.
    let slack = |at: f32, a: f32, b: f32| 3.0 + (at.abs() + a.abs() + b.abs()) * 1e-6;
    let (dx, dy) = (slack(at.0, left, right), slack(at.1, bottom, top));
    at.0 + right + dx < 0.0
        || at.0 + left - dx > width as f32
        || at.1 - bottom + dy < 0.0
        || at.1 - top - dy > height as f32
}

fn rgba8(c: Rgba) -> [u8; 4] {
    [c.r, c.g, c.b, c.a]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::fonts;
    use starfish_layout::Rect;
    use starfish_style::FontWeight;

    const RED: Rgba = Rgba { r: 255, g: 0, b: 0, a: 255 };
    const WHITE: Option<[u8; 4]> = Some([255; 4]);

    fn run(text: &str, x: f32) -> PaintCmd {
        PaintCmd::GlyphRun {
            origin: (x, 2.0),
            text: text.to_string(),
            font_size: 16.0,
            weight: FontWeight(400),
            color: RED,
            ascent: 15.0,
        }
    }

    #[test]
    fn fill_rect_paints_red() {
        let rect = Rect { x: 0.0, y: 0.0, width: 3.0, height: 4.0 };
        let pm = rasterize(&[PaintCmd::FillRect { rect, color: RED }], 4, 4, &fonts());
        assert_eq!(pm.pixel(1, 1), Some([255, 0, 0, 255]));
        assert_eq!(pm.pixel(3, 1), WHITE);
    }

    #[test]
    fn later_commands_paint_over_earlier_ones() {
        let rect = Rect { x: 0.0, y: 0.0, width: 2.0, height: 2.0 };
        let blue = Rgba { r: 0, g: 0, b: 255, a: 255 };
        let cmds = [PaintCmd::FillRect { rect, color: RED }, PaintCmd::FillRect { rect, color: blue }];
        assert_eq!(rasterize(&cmds, 2, 2, &fonts()).pixel(0, 0), Some([0, 0, 255, 255]));
    }

    #[test]
    fn empty_size_gives_one_white_pixel() {
        let pm = rasterize(&[], 0, 5, &fonts());
        assert_eq!((pm.width(), pm.height(), pm.pixel(0, 0)), (1, 1, WHITE));
    }

    #[test]
    fn glyphs_stand_where_the_pen_is() {
        let fonts = fonts();
        // The stem of "l" is the only ink, so its place is that of the second glyph's mask.
        let pm = rasterize(&[run(" l", 3.0)], 30, 24, &fonts);
        let glyphs = fonts.shape(" l", 400, 16.0);
        let l = fonts.rasterize_indexed_glyph(glyphs[1].face, glyphs[1].glyph_id, 16.0);
        let left = (3.0 + glyphs[0].x_advance + l.left as f32).round() as u32;
        let top = (17.0 - l.top as f32).round() as u32;
        for y in 0..24 {
            for x in 0..30 {
                let inside = (left..left + l.width as u32).contains(&x) && (top..top + l.height as u32).contains(&y);
                let cov = if inside { l.coverage[(y - top) as usize * l.width + (x - left) as usize] } else { 0 };
                assert_eq!(pm.pixel(x, y) != WHITE, cov != 0, "at {x},{y}");
            }
        }
    }

    #[test]
    fn only_glyphs_off_the_page_are_left_out() {
        let fonts = fonts();
        for (text, size) in [("g", 16.0), ("\u{c9}", 40.0), ("/", 7.3)] {
            let g = fonts.shape(text, 400, size)[0];
            let b = fonts.glyph_box(g.face, g.glyph_id, size).unwrap();
            let bmp = fonts.rasterize_indexed_glyph(g.face, g.glyph_id, size);
            for step in -300..400 {
                let at = step as f32 * 0.3;
                for pen in [(at, 20.0), (5.0, at)] {
                    let x = (pen.0 + bmp.left as f32).round() as i32;
                    let y = (pen.1 - bmp.top as f32).round() as i32;
                    // How far the mask is from a page of 30 by 24 px.
                    let far = (x - 30).max(-x - bmp.width as i32).max(y - 24).max(-y - bmp.height as i32);
                    let off = is_off_page(b, pen, 30, 24);
                    assert!(!off || far >= 0, "{text} at {pen:?} is on the page");
                    assert!(off || far < 6, "{text} at {pen:?} is off the page");
                }
            }
        }
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(!is_off_page([0.0, 0.0, 9.0, 9.0], (bad, 5.0), 30, 24));
        }
    }

    #[test]
    fn halves_go_up_and_all_else_to_the_nearest() {
        let cases = [(-1.5, -1.0), (-0.5, 0.0), (0.5, 1.0), (1.5, 2.0), (-0.75, -1.0), (-0.25, 0.0), (-2.0, -2.0)];
        for (v, want) in cases {
            assert_eq!(round_half_up(v), want, "{v}");
        }
        // Where `(v + 0.5).floor()` is wrong.
        for v in [0.49999997, -0.50000006, 8388609.0, -8388609.0, f32::MAX, f32::NEG_INFINITY] {
            assert_eq!(round_half_up(v), v.round(), "{v}");
        }
        assert!(round_half_up(f32::NAN).is_nan());
    }

    #[test]
    fn text_cut_by_an_edge_stays_in_line() {
        // The last column and row with ink.
        let end = |text: &str, at: (f32, f32)| {
            let mut cmd = run(text, 0.0);
            if let PaintCmd::GlyphRun { origin, .. } = &mut cmd {
                *origin = at;
            }
            let pm = rasterize(&[cmd], 24, 24, &fonts());
            let ink = |x: u32, y: u32| pm.pixel(x, y) != WHITE;
            let column = (0..24).rev().find(|&x| (0..24).any(|y| ink(x, y)));
            (column.unwrap(), (0..24).rev().find(|&y| (0..24).any(|x| ink(x, y))).unwrap())
        };
        // The baseline is at 11.5: the top of "x" is at 2.5, but that of "l" at -0.5.
        assert_eq!((end("x", (0.0, -3.5)).1, end("l", (0.0, -3.5)).1), (11, 11));
        // The left of "l" is at 1.5, then at -1.5.
        assert_eq!(end("l", (0.5, 0.0)).0, end("l", (-2.5, 0.0)).0 + 3);
    }

    #[test]
    fn a_run_that_starts_off_the_page_reaches_into_it() {
        let pm = rasterize(&[run(&"l".repeat(80), -100.0)], 200, 24, &fonts());
        let inked = |from: u32| (from..from + 20).any(|x| (0..24).any(|y| pm.pixel(x, y) != WHITE));
        assert!((0..200).step_by(20).all(inked));
    }

    #[test]
    fn runs_off_the_page_are_cut() {
        let cmds = [run("Hi", -5.0), run("Hi", 1e30), run("Hi", f32::NAN), run("Hi", f32::NEG_INFINITY)];
        assert_eq!(rasterize(&cmds, 8, 8, &fonts()).width(), 8);
    }
}
