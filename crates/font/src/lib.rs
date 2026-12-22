// Ported from starfish-rs crates/paint/src/font.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The two faces of a document: shaping, line metrics and glyph masks. Layout measures and paint
//! draws with the same shaped runs, so that both agree.

use starfish_glyph::Outline;
use starfish_otl::{GlyphInfo, GlyphPosition};
use starfish_ttf::{Face, PathSeg};

pub use starfish_glyph::GlyphBitmap;
pub use starfish_ttf::FaceError;

/// The default regular face, the file that starfish-rs embeds (md5 `6d5eb3d5b2ed190cab2be8a39e8877a5`).
pub const DEFAULT_REGULAR_PATH: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";
pub const DEFAULT_BOLD_PATH: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf";

/// Upper bound on the font size, to bound what rasterising costs.
const MAX_FONT_PX: f32 = 4096.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceId { Regular, Bold }

/// In px. Kerning is part of `x_advance`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapedGlyph {
    pub face: FaceId,
    pub glyph_id: u16,
    pub x_advance: f32,
    pub x_offset: f32,
    pub y_offset: f32,
    /// Byte offset in the text at which the glyph's characters start.
    pub cluster: usize,
}

/// Line metrics in whole px, as browsers have them. None is negative.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics { pub ascent: f32, pub descent: f32, pub line_gap: f32 }

/// A regular face and perhaps a bold one.
pub struct FontDb { regular: Face, bold: Option<Face> }

impl FontDb {
    /// The caller reads the files.
    pub fn from_bytes(regular: Vec<u8>, bold: Option<Vec<u8>>) -> Result<FontDb, FaceError> {
        let regular = Face::parse(regular)?;
        let bold = match bold {
            Some(data) => Some(Face::parse(data)?),
            None => None,
        };
        Ok(FontDb { regular, bold })
    }

    /// `Bold` from weight 600 on, if there is a bold face.
    pub fn face_for(&self, weight: u16) -> FaceId {
        if weight >= 600 && self.bold.is_some() { FaceId::Bold } else { FaceId::Regular }
    }

    fn face(&self, id: FaceId) -> &Face {
        match (id, &self.bold) {
            (FaceId::Bold, Some(bold)) => bold,
            _ => &self.regular,
        }
    }

    /// Shape `text` as one left-to-right run. A character that the face lacks becomes glyph 0.
    pub fn shape(&self, text: &str, weight: u16, size: f32) -> Vec<ShapedGlyph> {
        let id = self.face_for(weight);
        let face = self.face(id);
        let mut glyphs: Vec<GlyphInfo> = text
            .char_indices()
            .map(|(at, c)| GlyphInfo { glyph_id: face.glyph_index(c).unwrap_or(0), cluster: at as u32 })
            .collect();
        if let Some(gsub) = face.table(*b"GSUB") {
            starfish_otl::substitute(gsub, &mut glyphs);
        }
        let mut positions: Vec<GlyphPosition> = glyphs
            .iter()
            .map(|g| GlyphPosition {
                x_advance: face.glyph_hor_advance(g.glyph_id).unwrap_or(0) as i32,
                x_offset: 0,
                y_offset: 0,
            })
            .collect();
        if let Some(gpos) = face.table(*b"GPOS") {
            starfish_otl::position(gpos, &glyphs, &mut positions);
        }
        let scale = sane_size(size) / face.units_per_em() as f32;
        glyphs
            .iter()
            .zip(&positions)
            .map(|(g, p)| ShapedGlyph {
                face: id,
                glyph_id: g.glyph_id,
                x_advance: p.x_advance as f32 * scale,
                x_offset: p.x_offset as f32 * scale,
                y_offset: p.y_offset as f32 * scale,
                cluster: g.cluster as usize,
            })
            .collect()
    }

    /// The sum of the shaped advances, so that it is where the painter's pen ends.
    pub fn advance_width(&self, text: &str, weight: u16, size: f32) -> f32 {
        let mut width = 0.0;
        for g in self.shape(text, weight, size) {
            width += g.x_advance;
        }
        width
    }

    pub fn line_metrics(&self, weight: u16, size: f32) -> FontMetrics {
        let face = self.face(self.face_for(weight));
        let scale = sane_size(size) / face.units_per_em() as f32;
        FontMetrics {
            ascent: (face.ascender() as f32 * scale).round(),
            descent: (-(face.descender() as f32) * scale).round(),
            line_gap: (face.line_gap() as f32 * scale).round().max(0.0),
        }
    }

    /// The left, bottom, right and top of a box around the outline, in px from the pen with y up.
    /// The control points of curves are in it too. `None` for a glyph without an outline.
    pub fn glyph_box(&self, face: FaceId, glyph_id: u16, size: f32) -> Option<[f32; 4]> {
        let face = self.face(face);
        let scale = sane_size(size) / face.units_per_em() as f32;
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut add = |x: f32, y: f32| {
            let (x, y) = (x * scale, y * scale);
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        };
        for segment in face.outline_glyph(glyph_id)? {
            match segment {
                PathSeg::MoveTo { x, y } | PathSeg::LineTo { x, y } => add(x, y),
                PathSeg::QuadTo { x1, y1, x, y } => {
                    add(x1, y1);
                    add(x, y);
                }
                PathSeg::Close => {}
            }
        }
        Some(b)
    }

    pub fn rasterize_indexed_glyph(&self, face: FaceId, glyph_id: u16, size: f32) -> GlyphBitmap {
        let face = self.face(face);
        let mut outline = Outline::new(face.units_per_em());
        for segment in face.outline_glyph(glyph_id).unwrap_or_default() {
            match segment {
                PathSeg::MoveTo { x, y } => outline.move_to(x, y),
                PathSeg::LineTo { x, y } => outline.line_to(x, y),
                PathSeg::QuadTo { x1, y1, x, y } => outline.quad_to(x1, y1, x, y),
                PathSeg::Close => outline.close(),
            }
        }
        starfish_glyph::rasterize(outline, sane_size(size), face.glyph_hor_advance(glyph_id).unwrap_or(0))
    }
}

/// A size that is not a number, not finite or not positive becomes 0: an empty mask.
fn sane_size(px: f32) -> f32 {
    if px.is_finite() && px > 0.0 { px.min(MAX_FONT_PX) } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> FontDb {
        let read = |path: &str| std::fs::read(path).expect("the DejaVu fonts are installed");
        FontDb::from_bytes(read(DEFAULT_REGULAR_PATH), Some(read(DEFAULT_BOLD_PATH))).expect("two sound faces")
    }

    fn glyph(f: &FontDb, c: char) -> u16 {
        f.shape(c.encode_utf8(&mut [0; 4]), 400, 16.0)[0].glyph_id
    }

    #[test]
    fn advance_monotonic_and_empty_zero() {
        let f = db();
        assert_eq!(f.advance_width("", 400, 16.0), 0.0);
        let short = f.advance_width("Hi", 400, 16.0);
        let long = f.advance_width("Hello world", 400, 16.0);
        assert!(long > short);
        assert!(short > 0.0);
    }

    #[test]
    fn advance_scales_with_size() {
        let f = db();
        assert!(f.advance_width("Mmm", 400, 20.0) > f.advance_width("Mmm", 400, 10.0));
    }

    #[test]
    fn bold_differs_from_regular() {
        let f = db();
        let bold = f.advance_width("Mmm", 700, 16.0);
        assert!(bold > 0.0);
        assert_ne!(f.advance_width("Mmm", 400, 16.0), bold);
    }

    #[test]
    fn face_selection_boundary() {
        let f = db();
        assert_eq!((f.face_for(599), f.face_for(600)), (FaceId::Regular, FaceId::Bold));
        assert_eq!(f.advance_width("g", 600, 16.0), f.advance_width("g", 700, 16.0));
        assert_eq!(f.advance_width("g", 599, 16.0), f.advance_width("g", 400, 16.0));
    }

    #[test]
    fn without_a_bold_face_every_weight_is_regular() {
        let f = FontDb::from_bytes(std::fs::read(DEFAULT_REGULAR_PATH).unwrap(), None).unwrap();
        assert_eq!(f.face_for(700), FaceId::Regular);
        assert_eq!(f.shape("To", 700, 16.0), f.shape("To", 400, 16.0));
        let g = glyph(&f, 'x');
        assert_eq!(f.rasterize_indexed_glyph(FaceId::Bold, g, 16.0), f.rasterize_indexed_glyph(FaceId::Regular, g, 16.0));
    }

    #[test]
    fn line_metrics_are_whole_pixels() {
        let f = db();
        for weight in [400, 700] {
            assert_eq!(f.line_metrics(weight, 16.0), FontMetrics { ascent: 15.0, descent: 4.0, line_gap: 0.0 });
            assert_eq!(f.line_metrics(weight, 28.0), FontMetrics { ascent: 26.0, descent: 7.0, line_gap: 0.0 });
        }
    }

    #[test]
    fn rasterize_glyph_has_coverage() {
        let f = db();
        let g = f.rasterize_indexed_glyph(FaceId::Regular, glyph(&f, 'x'), 24.0);
        assert!(g.width > 0 && g.height > 0);
        assert!(g.coverage.iter().any(|&c| c > 0));
        assert_eq!(g.advance, f.advance_width("x", 400, 24.0));
    }

    #[test]
    fn every_mask_is_within_its_glyph_box() {
        let f = db();
        let all = (0..f.regular.number_of_glyphs()).map(|id| (id, 16.0));
        // The curves of this one leave the box of the points on them by several px.
        for (id, size) in all.chain([(glyph(&f, '\u{2d1e}'), 400.0)]) {
            let g = f.rasterize_indexed_glyph(FaceId::Regular, id, size);
            let Some([left, bottom, right, top]) = f.glyph_box(FaceId::Regular, id, size) else {
                assert_eq!(g.width, 0, "glyph {id}");
                continue;
            };
            let end = (g.left + g.width as i32, g.top - g.height as i32);
            assert!(left.floor() <= g.left as f32 && end.0 as f32 <= right.floor() + 1.0, "glyph {id}");
            assert!(bottom.floor() <= end.1 as f32 && g.top as f32 <= top.floor() + 1.0, "glyph {id}");
        }
        assert_eq!(f.glyph_box(FaceId::Regular, glyph(&f, ' '), 16.0), None);
        assert_eq!(f.glyph_box(FaceId::Regular, glyph(&f, 'l'), 0.0), Some([0.0; 4]));
    }

    #[test]
    fn rasterize_space_is_empty_but_advances() {
        let f = db();
        let g = f.rasterize_indexed_glyph(FaceId::Regular, glyph(&f, ' '), 24.0);
        assert_eq!(g.width, 0);
        assert!(g.advance > 0.0);
    }

    #[test]
    fn shape_sum_equals_advance_width() {
        let f = db();
        for size in [10.0, 16.0, 32.0] {
            for text in ["", " ", "Hi", "AVA Wave", "a b c", "Hello, world!"] {
                let sum: f32 = f.shape(text, 400, size).iter().map(|g| g.x_advance).sum();
                assert_eq!(f.advance_width(text, 400, size), sum, "{text:?} at {size}");
            }
        }
    }

    #[test]
    fn kerning_narrows() {
        let f = db();
        for text in ["AVAW", "To", "Wave", "Vo"] {
            let naive: f32 = text.chars().map(|c| f.advance_width(c.encode_utf8(&mut [0; 4]), 400, 32.0)).sum();
            assert!(f.advance_width(text, 400, 32.0) < naive - 1e-3, "{text:?}");
        }
        // Font units as rustybuzz 0.20 gives them.
        let advances: Vec<f32> = f.shape("To", 400, 32.0).iter().map(|g| g.x_advance).collect();
        assert_eq!(advances, [903.0 * (32.0 / 2048.0), 1253.0 * (32.0 / 2048.0)]);
    }

    #[test]
    fn a_ligature_keeps_the_cluster_of_its_first_letter() {
        let f = db();
        let clusters = |text: &str| f.shape(text, 400, 16.0).iter().map(|g| g.cluster).collect::<Vec<_>>();
        assert_eq!(clusters("\u{e9}fin"), [0, 2, 4]);
        assert_eq!(clusters("\u{e9}tin"), [0, 2, 3, 4]);
    }

    #[test]
    fn a_missing_character_is_glyph_0() {
        let shaped = db().shape("a\u{4e00}", 400, 16.0);
        assert_ne!(shaped[0].glyph_id, 0);
        assert_eq!(shaped[1].glyph_id, 0);
    }

    #[test]
    fn pathological_sizes_do_not_panic() {
        let f = db();
        let x = glyph(&f, 'x');
        for size in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN, -1.0, 0.0, 1e9] {
            let advance = f.advance_width("Hello", 400, size);
            assert!(advance.is_finite() && advance >= 0.0, "{size}");
            let m = f.line_metrics(400, size);
            assert!(m.ascent.is_finite() && m.ascent >= 0.0, "{size}");
            assert!(m.descent.is_finite() && m.descent >= 0.0, "{size}");
            let g = f.rasterize_indexed_glyph(FaceId::Regular, x, size);
            assert_eq!(g.width * g.height, g.coverage.len(), "{size}");
        }
        assert_eq!(f.advance_width("Hello", 400, 1e9), f.advance_width("Hello", 400, MAX_FONT_PX));
    }

    /// The FNV-1a hash of every glyph of both faces, from starfish-rs's own `glyph.rs` fed by ttf-parser 0.25.1.
    #[test]
    fn every_mask_is_that_of_starfish_rs() {
        let f = db();
        let hash = |face: FaceId, size: f32| {
            let mut h = 0xcbf29ce484222325u64;
            for id in 0..f.face(face).number_of_glyphs() {
                let g = f.rasterize_indexed_glyph(face, id, size);
                let numbers = [g.width as u32, g.height as u32, g.left as u32, g.top as u32, g.advance.to_bits()];
                for b in numbers.iter().flat_map(|n| n.to_be_bytes()).chain(g.coverage.iter().copied()) {
                    h = (h ^ b as u64).wrapping_mul(0x100000001b3);
                }
            }
            h
        };
        assert_eq!(hash(FaceId::Regular, 13.0), 0x0f0943dcff8999bd);
        assert_eq!(hash(FaceId::Regular, 16.0), 0xd8a78561ae6aea95);
        assert_eq!(hash(FaceId::Regular, 28.0), 0x323f3397018d519f);
        assert_eq!(hash(FaceId::Regular, 32.0), 0x24cc770641e66c89);
        assert_eq!(hash(FaceId::Bold, 16.0), 0x116382a1ac28b7e4);
        assert_eq!(hash(FaceId::Bold, 28.0), 0x8541cd077a78703d);
    }
}
