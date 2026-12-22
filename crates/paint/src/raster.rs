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
                        let gx = (at.0 + bmp.left as f32).round() as i32;
                        let gy = (at.1 - bmp.top as f32).round() as i32;
                        pixmap.blit_coverage(&bmp.coverage, bmp.width, bmp.height, gx, gy, rgba8(*color));
                    }
                    pen_x += g.x_advance;
                }
            }
        }
    }
    pixmap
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
    fn runs_off_the_page_are_cut() {
        let cmds = [run("Hi", -5.0), run("Hi", 1e30), run("Hi", f32::NAN), run("Hi", f32::NEG_INFINITY)];
        assert_eq!(rasterize(&cmds, 8, 8, &fonts()).width(), 8);
    }
}
