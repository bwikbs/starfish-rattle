// Ported from starfish-rs crates/paint/src/font.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The faces of a document: shaping, line metrics and glyph masks. Layout measures and paint
//! draws with the same shaped runs, so that both agree.

mod page;

use std::borrow::Cow;

use starfish_css::MAX_NAME;
use starfish_glyph::Outline;
use starfish_otl::{GlyphInfo, GlyphPosition};
use starfish_ttf::Face;

use page::PageFaces;

pub use starfish_glyph::GlyphBitmap;
pub use page::{Families, MAX_PAGE_FACES, PageFace};
pub use starfish_css::FontFace;
pub use starfish_ttf::{FaceError, PathSeg};

/// The default regular face, the file that starfish-rs embeds (md5 `6d5eb3d5b2ed190cab2be8a39e8877a5`).
pub const DEFAULT_REGULAR_PATH: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";
pub const DEFAULT_BOLD_PATH: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf";
pub const DEFAULT_MONO_PATH: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf";
pub const DEFAULT_MONO_BOLD_PATH: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf";

/// Upper bound on the font size, to bound what rasterising costs. A larger one gives glyphs of this size.
pub const MAX_FONT_PX: f32 = 4096.0;

/// How many names of a `font-family` are looked at.
// shortcut: the page repeats a long list for each word; raise it if a page has a known name after more.
const MAX_FAMILIES: usize = 32;

/// What picks a face, its size and how it is written.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontSpec {
    pub families: Families,
    pub weight: u16,
    pub italic: bool,
    pub size: f32,
    /// In px, after each character.
    pub letter_spacing: f32,
}

/// The names of a `font-family` that are looked at, without those that are too long for any font.
fn known_part(list: &[String]) -> Cow<'_, [String]> {
    let list = &list[..list.len().min(MAX_FAMILIES)];
    if list.iter().all(|name| name.len() <= MAX_NAME) {
        return Cow::Borrowed(list);
    }
    Cow::Owned(list.iter().filter(|name| name.len() <= MAX_NAME).cloned().collect())
}

/// Whether the name is one of a font that is here, and if so whether that is a monospace one.
fn system_family(name: &str) -> Option<bool> {
    const MONO: [&str; 8] =
        ["monospace", "ui-monospace", "Courier", "Courier New", "Consolas", "Menlo", "Monaco", "DejaVu Sans Mono"];
    const OTHER: [&str; 13] = [
        "sans-serif", "serif", "system-ui", "ui-sans-serif", "ui-serif", "cursive", "fantasy", "DejaVu Sans",
        "DejaVu Serif", "Arial", "Helvetica", "Times", "Times New Roman",
    ];
    let is_in = |known: &[&str]| known.iter().any(|k| k.eq_ignore_ascii_case(name));
    if is_in(&MONO) { Some(true) } else { is_in(&OTHER).then_some(false) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FaceId {
    Regular,
    Bold,
    Mono,
    MonoBold,
    Fallback,
    /// By its place among the `@font-face`s of the page.
    Page(u8),
}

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

/// A regular face and perhaps others. The regular one does for each that is not there.
pub struct FontDb {
    regular: Face,
    bold: Option<Face>,
    mono: Option<Face>,
    mono_bold: Option<Face>,
    fallback: Option<Face>,
    page: PageFaces,
}

/// A character, where it is in the text, and its glyph, which is 0 if no face has it.
type Letter = (u32, char, u16);

impl FontDb {
    /// The caller reads the files.
    pub fn from_bytes(regular: Vec<u8>, bold: Option<Vec<u8>>) -> Result<FontDb, FaceError> {
        let regular = Face::parse(regular)?;
        Ok(FontDb { regular, bold: parse(bold)?, mono: None, mono_bold: None, fallback: None, page: PageFaces::default() })
    }

    pub fn with_mono(self, regular: Vec<u8>, bold: Option<Vec<u8>>) -> Result<FontDb, FaceError> {
        Ok(FontDb { mono: Some(Face::parse(regular)?), mono_bold: parse(bold)?, ..self })
    }

    /// Adds a face for the characters that all others lack.
    pub fn with_fallback(self, data: Vec<u8>) -> Result<FontDb, FaceError> {
        Ok(FontDb { fallback: Some(Face::parse(data)?), ..self })
    }

    /// What a `font-family` is in a `FontSpec` of this weight and style.
    pub fn families(&self, list: &[String], weight: u16, italic: bool) -> Families {
        Families::new(&self.page, &known_part(list), weight, italic)
    }

    /// The face that gives the lines their height.
    pub fn face_for(&self, font: &FontSpec) -> FaceId {
        let mut groups = font.families.groups().0.iter();
        groups.find_map(|&group| self.page.line(group)).map_or_else(|| self.system_face(font), FaceId::Page)
    }

    /// The bold face from weight 600 on. Without a monospace face it is as if it were not named, and
    /// without a bold one as if the weight were less.
    fn system_face(&self, font: &FontSpec) -> FaceId {
        let is_bold = font.weight >= 600;
        match (font.families.mono && self.mono.is_some(), is_bold) {
            (true, true) if self.mono_bold.is_some() => FaceId::MonoBold,
            (true, _) => FaceId::Mono,
            (false, true) if self.bold.is_some() => FaceId::Bold,
            (false, _) => FaceId::Regular,
        }
    }

    fn face(&self, id: FaceId) -> &Face {
        let face = match id {
            FaceId::Regular => None,
            FaceId::Bold => self.bold.as_ref(),
            FaceId::Mono => self.mono.as_ref(),
            FaceId::MonoBold => self.mono_bold.as_ref(),
            FaceId::Fallback => self.fallback.as_ref(),
            FaceId::Page(rule) => self.page.face(rule),
        };
        face.unwrap_or(&self.regular)
    }

    /// The first face that has the character, and its glyph: that of `font`, with the faces of the page before and after it,
    /// the same for text that is not monospace, the regular one, and the fallback. Without any, glyph 0 of that of the line.
    fn find(&self, c: char, font: &FontSpec) -> (FaceId, u16) {
        let (before, after) = font.families.groups();
        let of_page = |groups: &[u8]| self.page.find(c, groups).map(|(rule, glyph)| (FaceId::Page(rule), glyph));
        let of_system = |id: FaceId| self.face(id).glyph_index(c).map(|glyph| (id, glyph));
        let others = || {
            let sans = self.system_face(&FontSpec { families: Families::SANS, ..*font });
            [sans, FaceId::Regular, FaceId::Fallback].into_iter().find_map(of_system)
        };
        let found = of_page(before).or_else(|| of_system(self.system_face(font))).or_else(|| of_page(after)).or_else(others);
        found.unwrap_or_else(|| (self.face_for(font), 0))
    }

    /// Shape `text` from left to right, each part whose characters have the same face for itself. A
    /// character that no face has becomes glyph 0.
    ///
    /// Default ignorable characters, such as the soft hyphen, are the glyph of the space without
    /// an advance, or are left out if the face has none. They keep their own cluster.
    /// So are private use characters that no face has: they are icons of a font that is not here, for
    /// which nothing is better than a box. And combining marks that no face has, which would hide a letter.
    ///
    /// Jamo become the syllable that they spell, if a face has it.
    ///
    /// `letter_spacing` is part of `x_advance`, also of the last glyph. As in Chrome, it is cut to
    /// 1/65536 px, keeps letters from becoming a ligature but not kerning, and is not added to what has no
    /// width: ignorable characters and combining marks.
    ///
    /// shortcut: a combining mark is a glyph of its own beside its letter (`e` + U+0301 is not `é`), or where
    /// the cell of the letter is, if it is as wide as that; port the normalisation and `mark` positioning of
    /// rustybuzz when such text has to look right.
    pub fn shape(&self, text: &str, font: &FontSpec) -> Vec<ShapedGlyph> {
        let mut out: Vec<ShapedGlyph> = Vec::new();
        let mut part: Vec<Letter> = Vec::new();
        let mut now = self.face_for(font);
        let mut has_marks = false;
        self.for_letters(text, font, |id, letter| {
            if id != now {
                self.shape_in(now, &part, font, &mut out);
                part.clear();
                now = id;
            }
            has_marks |= is_mark(letter.1);
            part.push(letter);
        });
        self.shape_in(now, &part, font, &mut out);
        if has_marks {
            // Some fonts, as those of monospace text, have marks with a width, but these take no place.
            let mut before = 0.0;
            for g in out.iter_mut().filter(|g| g.x_advance != 0.0) {
                let is_mark = text.get(g.cluster..).and_then(|t| t.chars().next()).is_some_and(is_mark);
                if is_mark && before != 0.0 {
                    g.x_offset -= before;
                    g.x_advance = 0.0;
                } else {
                    before = g.x_advance;
                }
            }
        }
        out
    }

    /// Calls `f` with each letter and its face. One that is not drawn has that of the letter before it.
    fn for_letters(&self, text: &str, font: &FontSpec, mut f: impl FnMut(FaceId, Letter)) {
        let mut now = self.face_for(font);
        let mut chars = text.char_indices().peekable();
        while let Some((at, mut c)) = chars.next() {
            while let Some(&(_, next)) = chars.peek() {
                let joined = join_jamo(c, next).filter(|&syllable| self.find(syllable, font).1 != 0);
                let Some(syllable) = joined else { break };
                c = syllable;
                chars.next();
            }
            let (id, glyph_id) = if is_default_ignorable(c) { (now, 0) } else { self.find(c, font) };
            if !is_hidden(c, glyph_id) {
                now = id;
            }
            f(now, (at as u32, c, glyph_id));
        }
    }

    /// Shape `letters`, which are all of the face `id`.
    fn shape_in(&self, id: FaceId, letters: &[Letter], font: &FontSpec, out: &mut Vec<ShapedGlyph>) {
        // Before text in another face.
        if letters.is_empty() {
            return;
        }
        let face = self.face(id);
        let is_long = matches!(id, FaceId::Page(rule) if self.page.is_long(rule));
        let spacing = (font.letter_spacing * 65536.0).trunc() / 65536.0;
        let gsub = if spacing == 0.0 { face.table(*b"GSUB").unwrap_or_default() } else { &[] };
        let mut glyphs: Vec<GlyphInfo> = Vec::new();
        let mut ignorables: Vec<u32> = Vec::new();
        // The glyphs since the last character that keeps ligatures apart.
        let mut part: Vec<GlyphInfo> = Vec::new();
        for &(at, c, glyph_id) in letters {
            if is_hidden(c, glyph_id) {
                ignorables.push(at);
                if splits_ligatures(c) && !part.is_empty() {
                    starfish_otl::substitute(gsub, &mut part, is_long);
                    glyphs.append(&mut part);
                }
            } else {
                part.push(GlyphInfo { glyph_id, cluster: at });
            }
        }
        starfish_otl::substitute(gsub, &mut part, is_long);
        glyphs.append(&mut part);
        let mut positions: Vec<GlyphPosition> = glyphs
            .iter()
            .map(|g| GlyphPosition {
                x_advance: face.glyph_hor_advance(g.glyph_id).unwrap_or(0) as i32,
                x_offset: 0,
                y_offset: 0,
            })
            .collect();
        if let Some(gpos) = face.table(*b"GPOS") {
            starfish_otl::position(gpos, &glyphs, &mut positions, is_long);
        }
        let scale = advance_scale(sane_size(font.size), face.units_per_em());
        let space_after = |glyph_id: u16| {
            let has_width = spacing != 0.0 && face.glyph_hor_advance(glyph_id).unwrap_or(0) != 0;
            if has_width { spacing } else { 0.0 }
        };
        let shaped = glyphs.iter().zip(&positions).map(|(g, p)| ShapedGlyph {
            face: id,
            glyph_id: g.glyph_id,
            x_advance: p.x_advance as f32 * scale + space_after(g.glyph_id),
            x_offset: p.x_offset as f32 * scale,
            y_offset: p.y_offset as f32 * scale,
            cluster: g.cluster as usize,
        });
        let Some(space) = face.glyph_index(' ') else { return out.extend(shaped) };
        let mut ignorables = ignorables.iter().map(|&at| at as usize).peekable();
        let hidden =
            |cluster| ShapedGlyph { face: id, glyph_id: space, x_advance: 0.0, x_offset: 0.0, y_offset: 0.0, cluster };
        for g in shaped {
            while let Some(at) = ignorables.next_if(|&at| at < g.cluster) {
                out.push(hidden(at));
            }
            out.push(g);
        }
        out.extend(ignorables.map(hidden));
    }

    /// The sum of the shaped advances, so that it is where the painter's pen ends.
    pub fn advance_width(&self, text: &str, font: &FontSpec) -> f32 {
        let mut width = 0.0;
        for g in self.shape(text, font) {
            width += g.x_advance;
        }
        width
    }

    pub fn line_metrics(&self, font: &FontSpec) -> FontMetrics {
        self.metrics_of(self.face_for(font), font.size)
    }

    /// How high the fallback face and those of the page are that draw any character of `text`, without that of the line. For
    /// lines of a face of the page also those of the system. The gap is in the others, half of it on each side.
    pub fn fallback_metrics(&self, text: &str, font: &FontSpec) -> Option<FontMetrics> {
        if self.fallback.is_none() && self.page.is_empty() {
            return None;
        }
        let own = self.face_for(font);
        let (mut last, mut all) = (own, None);
        self.for_letters(text, font, |id, _| {
            let counts = id == FaceId::Fallback || matches!(own, FaceId::Page(_)) || matches!(id, FaceId::Page(_));
            if id != last && id != own && counts {
                let m = self.metrics_of(id, font.size);
                let above = (m.line_gap / 2.0).floor();
                let m = FontMetrics { ascent: m.ascent + above, descent: m.descent + m.line_gap - above, line_gap: 0.0 };
                let max = |o: FontMetrics| FontMetrics { ascent: o.ascent.max(m.ascent), descent: o.descent.max(m.descent), ..m };
                all = Some(all.map_or(m, max));
            }
            last = id;
        });
        all
    }

    fn metrics_of(&self, id: FaceId, size: f32) -> FontMetrics {
        let face = self.face(id);
        let scale = sane_size(size) / face.units_per_em() as f32;
        FontMetrics {
            ascent: (face.ascender() as f32 * scale).round(),
            descent: (-(face.descender() as f32) * scale).round(),
            line_gap: (face.line_gap() as f32 * scale).round(),
        }
    }

    /// The height of an `x` in px, or 0 if the face has none.
    pub fn x_height(&self, font: &FontSpec) -> f32 {
        let face = self.face(self.face_for(font));
        face.x_height() * (sane_size(font.size) / face.units_per_em() as f32)
    }

    /// The left, bottom, right and top of a box around the outline, in px from the pen with y up.
    /// The control points of curves are in it too. `None` for a glyph without an outline.
    pub fn glyph_box(&self, face: FaceId, italic: bool, glyph_id: u16, size: f32) -> Option<[f32; 4]> {
        if let FaceId::Page(rule) = face {
            // The outline of such a glyph can take long to read, and the text can have it a million times.
            let [left, bottom, right, top] = self.page.extent(rule, glyph_id)?.area;
            let lean = if italic && !self.page.is_italic(rule) { 0.25 } else { 0.0 };
            let scale = sane_size(size) / self.face(face).units_per_em() as f32;
            return Some([left + bottom * lean, bottom, right + top * lean, top].map(|v| v * scale));
        }
        let (outline, scale) = self.glyph_outline(face, italic, glyph_id, size)?;
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut add = |x: f32, y: f32| {
            let (x, y) = (x * scale, y * scale);
            b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        };
        for segment in outline {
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

    /// The outline in font units with y up, and the px per unit. `None` for a glyph without an outline.
    /// `italic` slants it, as browsers do for a font without an italic face, but not a face that is italic itself.
    pub fn glyph_outline(
        &self,
        face: FaceId,
        italic: bool,
        glyph_id: u16,
        size: f32,
    ) -> Option<(Vec<PathSeg>, f32)> {
        let is_slanted = italic && !matches!(face, FaceId::Page(rule) if self.page.is_italic(rule));
        let face = self.face(face);
        let mut outline = face.outline_glyph(glyph_id)?;
        if is_slanted {
            for segment in &mut outline {
                match segment {
                    PathSeg::MoveTo { x, y } | PathSeg::LineTo { x, y } => *x += *y / 4.0,
                    PathSeg::QuadTo { x1, y1, x, y } => {
                        *x1 += *y1 / 4.0;
                        *x += *y / 4.0;
                    }
                    PathSeg::Close => {}
                }
            }
        }
        Some((outline, sane_size(size) / face.units_per_em() as f32))
    }

    pub fn rasterize_indexed_glyph(&self, face: FaceId, italic: bool, glyph_id: u16, size: f32) -> GlyphBitmap {
        self.rasterize_and_count(face, italic, glyph_id, size).0
    }

    /// Also what that took: how many points were read, which only a face of the page knows, how many lines were made of
    /// them, and how many pixels these cross.
    pub fn rasterize_and_count(&self, face: FaceId, italic: bool, glyph_id: u16, size: f32) -> (GlyphBitmap, [usize; 3]) {
        let points = match face {
            FaceId::Page(rule) => self.page.extent(rule, glyph_id).map_or(0, |e| e.points as usize),
            _ => 0,
        };
        let segments = self.glyph_outline(face, italic, glyph_id, size).map(|(segments, _)| segments);
        let face = self.face(face);
        let mut outline = Outline::new(face.units_per_em());
        for segment in segments.unwrap_or_default() {
            match segment {
                PathSeg::MoveTo { x, y } => outline.move_to(x, y),
                PathSeg::LineTo { x, y } => outline.line_to(x, y),
                PathSeg::QuadTo { x1, y1, x, y } => outline.quad_to(x1, y1, x, y),
                PathSeg::Close => outline.close(),
            }
        }
        let (lines, crossed) = outline.work(sane_size(size));
        let mask = starfish_glyph::rasterize(outline, sane_size(size), face.glyph_hor_advance(glyph_id).unwrap_or(0));
        (mask, [points, lines, crossed])
    }
}

fn parse(data: Option<Vec<u8>>) -> Result<Option<Face>, FaceError> {
    match data {
        Some(data) => Ok(Some(Face::parse(data)?)),
        None => Ok(None),
    }
}

/// The syllable of a leading consonant and a vowel, or of one without a final consonant and that (Unicode 3.12).
fn join_jamo(first: char, second: char) -> Option<char> {
    let (a, b) = (first as u32, second as u32);
    match (a, b) {
        (0x1100..=0x1112, 0x1161..=0x1175) => char::from_u32(0xac00 + ((a - 0x1100) * 21 + b - 0x1161) * 28),
        (0xac00..=0xd7a3, 0x11a8..=0x11c2) if (a - 0xac00) % 28 == 0 => char::from_u32(a + b - 0x11a7),
        _ => None,
    }
}

/// Whether nothing is drawn for the character, which has no width then.
fn is_hidden(c: char, glyph_id: u16) -> bool {
    is_default_ignorable(c) || (glyph_id == 0 && (is_private(c) || is_mark(c)))
}

fn is_private(c: char) -> bool {
    matches!(c, '\u{e000}'..='\u{f8ff}')
}

/// The blocks of combining marks, and the marks of kana.
// shortcut: not those of single scripts; add them with their positioning.
fn is_mark(c: char) -> bool {
    matches!(c,
        '\u{300}'..='\u{36f}' | '\u{1ab0}'..='\u{1aff}' | '\u{1dc0}'..='\u{1dff}' | '\u{20d0}'..='\u{20ff}'
        | '\u{3099}'..='\u{309a}' | '\u{fe20}'..='\u{fe2f}')
}

/// Characters that are not drawn. Follows rustybuzz 0.20.1 src/hb/unicode.rs (MIT, Copyright (c)
/// HarfBuzz developers): Unicode's `Default_Ignorable_Code_Point` without the Hangul fillers.
fn is_default_ignorable(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{17b4}'..='\u{17b5}' | '\u{180b}'..='\u{180e}'
        | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}'
        | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{fff0}'..='\u{fff8}'
        | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}')
}

/// The default ignorables that keep the letters around them from becoming a ligature: the zero
/// width non-joiner, the Mongolian variation selectors and the tags.
fn splits_ligatures(c: char) -> bool {
    matches!(c, '\u{180b}'..='\u{180d}' | '\u{200c}' | '\u{e0020}'..='\u{e007f}')
}

/// The px per unit of advances, which Chrome (by FreeType) rounds to 1/65536 of 1/64 px. By that ten Hangul
/// of 1 em each are wider than a box of 10 em, if a unit is 1/1000 em. The scales of the other fonts are exact.
fn advance_scale(size: f32, units_per_em: u16) -> f32 {
    const PARTS: f32 = 65536.0 * 64.0;
    let scale = size / units_per_em as f32;
    if units_per_em.is_power_of_two() { scale } else { (scale * PARTS).round() / PARTS }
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

    /// With the monospace faces.
    fn all() -> FontDb {
        let read = |path: &str| std::fs::read(path).expect("the DejaVu fonts are installed");
        db().with_mono(read(DEFAULT_MONO_PATH), Some(read(DEFAULT_MONO_BOLD_PATH))).expect("two sound faces")
    }

    fn mono(weight: u16) -> FontSpec {
        FontSpec { families: Families::MONO, ..font(weight, 16.0) }
    }

    fn font(weight: u16, size: f32) -> FontSpec {
        FontSpec { families: Families::SANS, weight, italic: false, size, letter_spacing: 0.0 }
    }

    fn glyph(f: &FontDb, c: char) -> u16 {
        f.shape(c.encode_utf8(&mut [0; 4]), &font(400, 16.0))[0].glyph_id
    }

    #[test]
    fn advance_monotonic_and_empty_zero() {
        let f = db();
        assert_eq!(f.advance_width("", &font(400, 16.0)), 0.0);
        let short = f.advance_width("Hi", &font(400, 16.0));
        let long = f.advance_width("Hello world", &font(400, 16.0));
        assert!(long > short);
        assert!(short > 0.0);
    }

    #[test]
    fn advance_scales_with_size() {
        let f = db();
        assert!(f.advance_width("Mmm", &font(400, 20.0)) > f.advance_width("Mmm", &font(400, 10.0)));
    }

    #[test]
    fn bold_differs_from_regular() {
        let f = db();
        let bold = f.advance_width("Mmm", &font(700, 16.0));
        assert!(bold > 0.0);
        assert_ne!(f.advance_width("Mmm", &font(400, 16.0)), bold);
    }

    #[test]
    fn face_selection_boundary() {
        let f = db();
        assert_eq!((f.face_for(&font(599, 16.0)), f.face_for(&font(600, 16.0))), (FaceId::Regular, FaceId::Bold));
        assert_eq!(f.advance_width("g", &font(600, 16.0)), f.advance_width("g", &font(700, 16.0)));
        assert_eq!(f.advance_width("g", &font(599, 16.0)), f.advance_width("g", &font(400, 16.0)));
    }

    #[test]
    fn without_a_bold_face_every_weight_is_regular() {
        let f = FontDb::from_bytes(std::fs::read(DEFAULT_REGULAR_PATH).unwrap(), None).unwrap();
        assert_eq!(f.face_for(&font(700, 16.0)), FaceId::Regular);
        assert_eq!(f.shape("To", &font(700, 16.0)), f.shape("To", &font(400, 16.0)));
        let g = glyph(&f, 'x');
        let mask = |face| f.rasterize_indexed_glyph(face, false, g, 16.0);
        assert_eq!(mask(FaceId::Bold), mask(FaceId::Regular));
    }

    #[test]
    fn four_faces_and_their_metrics() {
        let f = all();
        for (font, face) in [
            (font(400, 16.0), FaceId::Regular),
            (font(700, 16.0), FaceId::Bold),
            (mono(599), FaceId::Mono),
            (mono(600), FaceId::MonoBold),
        ] {
            assert_eq!(f.face_for(&font), face);
            assert_eq!(f.line_metrics(&font), FontMetrics { ascent: 15.0, descent: 4.0, line_gap: 0.0 }, "{face:?}");
            assert_eq!(f.x_height(&font), 8.75, "{face:?}");
        }
        // As wide in both weights, and slanted.
        for font in [mono(400), mono(700), FontSpec { italic: true, ..mono(400) }] {
            assert_eq!(f.advance_width("office AV", &font), 9.0 * 1233.0 / 128.0);
        }
    }

    /// Layout asks for each inline box, and the `x` of a page's font can have many points.
    #[test]
    fn x_height_does_not_read_the_outline_each_time() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/m5/fonts/points.ttf");
        let f = FontDb::from_bytes(std::fs::read(file).unwrap(), None).unwrap();
        let start = std::time::Instant::now();
        for i in 0..100_000 {
            assert_eq!(f.x_height(&font(400, 10.0 * (1 + i % 2) as f32)), 7.0 * (1 + i % 2) as f32);
        }
        assert!(start.elapsed().as_secs() < 2, "{:?}", start.elapsed());
    }

    #[test]
    fn a_missing_monospace_face_is_replaced() {
        let (f, read) = (db(), |path: &str| std::fs::read(path).unwrap());
        assert_eq!([400, 700].map(|w| f.face_for(&mono(w))), [FaceId::Regular, FaceId::Bold]);
        assert_eq!(f.shape("To", &mono(400)), f.shape("To", &font(400, 16.0)));
        let without_bold = f.with_mono(read(DEFAULT_MONO_PATH), None).unwrap();
        assert_eq!(without_bold.face_for(&mono(700)), FaceId::Mono);
        assert!(without_bold.with_mono(vec![0; 9], None).is_err());
    }

    #[test]
    fn the_first_known_family_counts() {
        let f = db();
        let is_mono = |names: &str| f.families(&names.split(',').map(str::to_string).collect::<Vec<_>>(), 400, false).mono;
        for names in ["monospace", "MonoSpace", "Foo,Consolas,sans-serif", "SFMono-Regular,Menlo", "Courier New"] {
            assert!(is_mono(names), "{names}");
        }
        for names in ["", "Foo", "DejaVu Sans,monospace", "Foo,serif,monospace", "Arial,Courier", "monospaced"] {
            assert!(!is_mono(names), "{names}");
        }
        assert!(!is_mono(&format!("{}monospace", "x,".repeat(100_000))));
    }

    #[test]
    fn letter_spacing_is_after_each_letter() {
        let f = all();
        let spaced = |text: &str, letter_spacing: f32| {
            f.advance_width(text, &FontSpec { letter_spacing, ..font(400, 16.0) })
        };
        // In font units: no ligature, but kerning.
        assert_eq!(spaced("fi", 3.0), (721.0 + 569.0) / 128.0 + 6.0);
        assert_eq!(spaced("ffi", 0.0), f.advance_width("\u{fb03}", &font(400, 16.0)));
        assert_eq!(spaced("To", -2.0), (903.0 + 1253.0) / 128.0 - 4.0);
        assert_eq!(spaced("a b", 1.0), spaced("a b", 0.0) + 3.0);
        // What has no width has no space either.
        assert_eq!(spaced("a\u{ad}\u{200b}b", 3.0), spaced("ab", 3.0));
        assert_eq!(spaced("e\u{301}", 3.0), spaced("e", 3.0));
        assert_eq!(spaced("\u{200d}", 3.0), 0.0);
        // As measured in Chrome: just above 6083/64, from which this would be with all of 0.3.
        assert_eq!((spaced("aaaaaaaaaa", -0.3) * 64.0).ceil(), 6084.0);
        assert!(spaced(&"a".repeat(1000), 1e9).is_finite());
    }

    /// A font for text in which the monospace one lacks Hebrew, and that of the fallback has it.
    fn with_hebrew() -> FontDb {
        let read = |path: &str| std::fs::read(path).unwrap();
        let mono = FontDb::from_bytes(read(DEFAULT_MONO_PATH), None).unwrap();
        mono.with_fallback(read(DEFAULT_REGULAR_PATH)).unwrap()
    }

    #[test]
    fn each_character_has_the_first_face_that_knows_it() {
        let f = with_hebrew();
        let sans = font(400, 2048.0);
        let shaped = |f: &FontDb, text: &str, font: &FontSpec| -> Vec<(FaceId, f32, usize)> {
            f.shape(text, font).iter().map(|g| (g.face, g.x_advance, g.cluster)).collect()
        };
        let (own, other) = (FaceId::Regular, FaceId::Fallback);
        let want = [(own, 1233.0, 0), (other, 1369.0, 1), (other, 1184.0, 3), (own, 1233.0, 5), (other, 1369.0, 6)];
        assert_eq!(shaped(&f, "a\u{5d0}\u{5d1}b\u{5d0}", &sans), want);
        // What is not drawn stays with what is before it, and what no face has is the box of the own one.
        let want = [(other, 1369.0, 0), (other, 0.0, 2), (own, 1233.0, 5)];
        assert_eq!(shaped(&f, "\u{5d0}\u{200b}\u{4e00}", &sans), want);
        assert_eq!(f.shape("\u{4e00}", &sans)[0].glyph_id, 0);
        assert_eq!(shaped(&f, "\u{200b}\u{5d0}", &sans), [(own, 0.0, 0), (other, 1369.0, 3)]);
        // The fallback is asked before a private character is left out.
        assert_eq!(shaped(&f, "\u{f015}", &sans), [(own, 0.0, 0)]);
        assert!(matches!(shaped(&f, "\u{f400}", &sans)[..], [(FaceId::Fallback, width, 0)] if width > 0.0));
        // Letters that are not of the same face make no ligature, and all have their spacing.
        let spaced = FontSpec { letter_spacing: 9.0, ..sans };
        assert_eq!(f.advance_width("a\u{5d0}", &spaced), 1233.0 + 1369.0 + 18.0);

        // Monospace text asks the other faces of the page first, the one of its weight before the regular one,
        // which alone has the last of these.
        let f = all().with_fallback(std::fs::read(DEFAULT_REGULAR_PATH).unwrap()).unwrap();
        let faces = |weight: u16| {
            f.shape("a\u{5d0}\u{1d5a0}", &mono(weight)).iter().map(|g| g.face).collect::<Vec<FaceId>>()
        };
        assert_eq!(faces(400), [FaceId::Mono, FaceId::Regular, FaceId::Regular]);
        assert_eq!(faces(700), [FaceId::MonoBold, FaceId::Bold, FaceId::Regular]);
    }

    #[test]
    fn the_fallback_has_metrics_only_where_it_draws() {
        let f = with_hebrew();
        let metrics = |text: &str| f.fallback_metrics(text, &font(400, 28.0));
        // The font of the text has no zero width space, but nothing is drawn for one.
        assert_eq!([metrics("a\u{ad}\u{4e00}"), metrics(""), metrics("\u{200b}a\u{200b}")], [None; 3]);
        assert_eq!(metrics("a\u{5d0}"), Some(FontMetrics { ascent: 26.0, descent: 7.0, line_gap: 0.0 }));
        assert_eq!(all().fallback_metrics("\u{4e00}", &mono(400)), None);
        assert!(all().with_fallback(vec![0; 9]).is_err());
    }

    #[test]
    fn marks_that_no_face_has_are_nothing() {
        let f = all();
        for text in ["1\u{fe0f}\u{20e3}", "1\u{20dd}", "1\u{3099}"] {
            for font in [font(400, 16.0), mono(400)] {
                assert_eq!(f.advance_width(text, &font), f.advance_width("1", &font), "{text}");
                let marks = &f.shape(text, &font)[1..];
                assert!(marks.iter().all(|g| f.glyph_outline(g.face, false, g.glyph_id, 16.0).is_none()), "{text}");
            }
        }
    }

    /// DejaVu Sans with another `cmap`: ASCII, the jamo of the syllables from U+AC00 on, and these up to U+AC1C.
    fn with_syllables() -> FontDb {
        let mut data = std::fs::read(DEFAULT_REGULAR_PATH).unwrap();
        let record = (12..).step_by(16).find(|&at| data[at..at + 4] == *b"cmap").unwrap();
        let cmap = u32::from_be_bytes(data[record + 8..record + 12].try_into().unwrap()) as usize;
        let jamo = [[0x1100, 0x1101, 100], [0x1161, 0x1162, 110], [0x11a8, 0x11c2, 120]];
        let groups = [&[[0x20, 0x7e, 3]], &jamo[..], &[[0xac00, 0xac1c, 200]]].concat();
        let mut table = vec![0u8, 0, 0, 1, 0, 3, 0, 10, 0, 0, 0, 12, 0, 12, 0, 0];
        let numbers = [16 + 12 * groups.len() as u32, 0, groups.len() as u32];
        for number in numbers.iter().chain(groups.iter().flatten()) {
            table.extend(number.to_be_bytes());
        }
        data[cmap..cmap + table.len()].copy_from_slice(&table);
        FontDb::from_bytes(std::fs::read(DEFAULT_MONO_PATH).unwrap(), None).unwrap().with_fallback(data).unwrap()
    }

    #[test]
    fn jamo_become_syllables() {
        let f = with_syllables();
        let shaped = |text: &str| -> Vec<(u16, usize)> {
            f.shape(text, &font(400, 16.0)).iter().map(|g| (g.glyph_id, g.cluster)).collect()
        };
        assert_eq!(shaped("\u{1100}\u{1161}"), [(200, 0)]);
        assert_eq!(shaped("\u{1100}\u{1161}\u{11a8}\u{1100}\u{1161}\u{11c2}"), [(201, 0), (227, 9)]);
        assert_eq!(shaped("\u{ac00}\u{11a8}"), [(201, 0)]);
        // The first has a final consonant. The font has the second only without one.
        assert_eq!(shaped("\u{ac01}\u{11a8}"), [(201, 0), (120, 3)]);
        assert_eq!(shaped("\u{1100}\u{1162}\u{11a8}"), [(228, 0), (120, 6)]);
        // No syllable of the font, and none at all.
        assert_eq!(shaped("\u{1101}\u{1161}"), [(101, 0), (110, 3)]);
        assert_eq!(shaped("\u{1100}\u{11a8}\u{1161}"), [(100, 0), (120, 3), (110, 6)]);
        assert!(f.fallback_metrics("a\u{1100}\u{1161}", &font(400, 16.0)).is_some());
        // The first and the last of all.
        assert_eq!(join_jamo('\u{1112}', '\u{1175}').and_then(|lv| join_jamo(lv, '\u{11c2}')), Some('\u{d7a3}'));
        // Old ones, and no final consonant.
        for (a, b) in [('\u{1113}', '\u{1161}'), ('\u{1100}', '\u{1176}'), ('\u{ac00}', '\u{11c3}'), ('\u{ac00}', '\u{11a7}')] {
            assert_eq!(join_jamo(a, b), None);
        }
    }

    #[test]
    fn marks_of_a_monospace_font_take_no_place() {
        let f = all();
        let spaced = FontSpec { letter_spacing: 3.0, ..mono(400) };
        for (text, letters) in [("cafe\u{301}s", 5.0), ("e\u{301}\u{323}e\u{301}", 2.0), ("\u{301}", 1.0)] {
            assert_eq!(f.advance_width(text, &mono(400)), letters * 1233.0 / 128.0, "{text}");
            assert_eq!(f.advance_width(text, &spaced), letters * (1233.0 / 128.0 + 3.0), "{text}");
        }
        // Over the cell of its letter.
        let g = f.shape("ae\u{301}\u{323}", &spaced);
        assert_eq!([g[2].x_offset, g[3].x_offset], [-g[1].x_advance; 2]);
    }

    /// A face that is cut off or changed anywhere is an error or draws something, without a panic.
    #[test]
    fn damaged_fallback_faces_do_not_panic() {
        let sound = std::fs::read(DEFAULT_REGULAR_PATH).unwrap();
        let mut seed = 1u32;
        for round in 0..60 {
            let mut data = sound.clone();
            if round < 10 {
                data.truncate(sound.len() / 10 * round);
            }
            for _ in 0..200.min(data.len()) {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                // The tables are at the front, and all others are found by them.
                let end = if round % 2 == 0 { data.len() } else { 4000.min(data.len()) };
                data[seed as usize % end] = (seed >> 24) as u8;
            }
            if round % 2 == 0 && !data.is_empty() {
                let front = 400.min(data.len());
                data[..front].copy_from_slice(&sound[..front]);
            }
            let Ok(f) = with_hebrew().with_fallback(data) else { continue };
            let font = FontSpec { letter_spacing: 1.0, ..font(400, 16.0) };
            for g in f.shape("a\u{5d0}\u{5d1}\u{3b1}\u{301}\u{fb01}", &font) {
                let mask = f.rasterize_indexed_glyph(g.face, true, g.glyph_id, 16.0);
                assert_eq!(mask.coverage.len(), mask.width * mask.height);
                assert!(g.x_advance.is_finite());
            }
            f.fallback_metrics("\u{5d0}", &font);
        }
    }

    /// As measured in Chrome with D2Coding, in which a syllable is 1000 units of 1000 wide.
    #[test]
    fn advances_are_scaled_as_in_freetype() {
        let widths = [16.0, 13.0, 20.0].map(|size| (advance_scale(size, 1000) * 1000.0 * 64.0).ceil());
        assert_eq!(widths, [1025.0, 833.0, 1280.0]);
        assert_eq!(advance_scale(18.725, 2048), 18.725 / 2048.0);
    }

    #[test]
    fn unknown_private_characters_are_nothing() {
        let f = db();
        let width = |text: &str| f.advance_width(text, &font(400, 16.0));
        assert_eq!((width("\u{e000}\u{f015}"), width("a\u{f015}b")), (0.0, width("ab")));
        let g = f.shape("\u{f015}", &font(400, 16.0))[0];
        assert_eq!(f.glyph_outline(g.face, false, g.glyph_id, 16.0), None);
        // This one is in the font. The next is not private.
        assert!(width("\u{f6c5}") > 0.0 && width("\u{f900}") > 0.0);
    }

    #[test]
    fn italic_outlines_lean_to_the_right() {
        let f = all();
        let l = glyph(&f, 'l');
        for face in [FaceId::Regular, FaceId::Bold, FaceId::Mono, FaceId::MonoBold] {
            let [left, bottom, right, top] = f.glyph_box(face, false, l, 32.0).unwrap();
            // The foot stays where it is.
            if bottom == 0.0 {
                let slanted = f.glyph_box(face, true, l, 32.0).unwrap();
                assert!(slanted[2] > right && slanted[2] <= right + top / 4.0, "{face:?}: {slanted:?}");
                assert_eq!([slanted[1], slanted[3]], [bottom, top]);
                assert!(slanted[0] >= left);
            }
        }
        let [left, _, right, top] = f.glyph_box(FaceId::Regular, false, l, 32.0).unwrap();
        assert_eq!(f.glyph_box(FaceId::Regular, true, l, 32.0), Some([left, 0.0, right + top / 4.0, top]));
        // The curves are slanted, too.
        let g = glyph(&f, 'g');
        let upright = f.rasterize_indexed_glyph(FaceId::Regular, false, g, 32.0);
        let slanted = f.rasterize_indexed_glyph(FaceId::Regular, true, g, 32.0);
        assert!(slanted.width > upright.width + 2, "{} {}", slanted.width, upright.width);
        assert_eq!((slanted.top, slanted.height, slanted.advance), (upright.top, upright.height, upright.advance));
    }

    #[test]
    fn outlines_are_those_of_the_glyph_box() {
        let f = db();
        let g = glyph(&f, 'l');
        for face in [FaceId::Regular, FaceId::Bold] {
            let (outline, scale) = f.glyph_outline(face, false, g, 32.0).unwrap();
            let Some(PathSeg::MoveTo { x, .. }) = outline.first() else { panic!("{outline:?}") };
            // The stem is a box.
            let [left, _, right, _] = f.glyph_box(face, false, g, 32.0).unwrap();
            assert_eq!(scale, 32.0 / 2048.0);
            assert!([left, right].contains(&(x * scale)), "{x}");
        }
        assert_eq!(f.glyph_outline(FaceId::Regular, false, glyph(&f, ' '), 32.0), None);
        assert_eq!(f.glyph_outline(FaceId::Regular, false, g, f32::NAN).unwrap().1, 0.0);
    }

    #[test]
    fn line_metrics_are_whole_pixels() {
        let f = db();
        for weight in [400, 700] {
            assert_eq!(f.line_metrics(&font(weight, 16.0)), FontMetrics { ascent: 15.0, descent: 4.0, line_gap: 0.0 });
            assert_eq!(f.line_metrics(&font(weight, 28.0)), FontMetrics { ascent: 26.0, descent: 7.0, line_gap: 0.0 });
        }
    }

    #[test]
    fn rasterize_glyph_has_coverage() {
        let f = db();
        let g = f.rasterize_indexed_glyph(FaceId::Regular, false, glyph(&f, 'x'), 24.0);
        assert!(g.width > 0 && g.height > 0);
        assert!(g.coverage.iter().any(|&c| c > 0));
        assert_eq!(g.advance, f.advance_width("x", &font(400, 24.0)));
    }

    #[test]
    fn every_mask_is_within_its_glyph_box() {
        let f = db();
        let all = (0..f.regular.number_of_glyphs()).map(|id| (id, 16.0));
        // The curves of this one leave the box of the points on them by several px.
        let all = all.chain([(glyph(&f, '\u{2d1e}'), 400.0)]);
        for (id, size, italic) in all.flat_map(|(id, size)| [(id, size, false), (id, size, true)]) {
            let g = f.rasterize_indexed_glyph(FaceId::Regular, italic, id, size);
            let Some([left, bottom, right, top]) = f.glyph_box(FaceId::Regular, italic, id, size) else {
                assert_eq!(g.width, 0, "glyph {id}");
                continue;
            };
            let end = (g.left + g.width as i32, g.top - g.height as i32);
            assert!(left.floor() <= g.left as f32 && end.0 as f32 <= right.floor() + 1.0, "glyph {id}");
            assert!(bottom.floor() <= end.1 as f32 && g.top as f32 <= top.floor() + 1.0, "glyph {id}");
        }
        assert_eq!(f.glyph_box(FaceId::Regular, false, glyph(&f, ' '), 16.0), None);
        assert_eq!(f.glyph_box(FaceId::Regular, false, glyph(&f, 'l'), 0.0), Some([0.0; 4]));
    }

    #[test]
    fn rasterize_space_is_empty_but_advances() {
        let f = db();
        let g = f.rasterize_indexed_glyph(FaceId::Regular, false, glyph(&f, ' '), 24.0);
        assert_eq!(g.width, 0);
        assert!(g.advance > 0.0);
    }

    #[test]
    fn shape_sum_equals_advance_width() {
        let f = db();
        for size in [10.0, 16.0, 32.0] {
            for text in ["", " ", "Hi", "AVA Wave", "a b c", "Hello, world!"] {
                let sum: f32 = f.shape(text, &font(400, size)).iter().map(|g| g.x_advance).sum();
                assert_eq!(f.advance_width(text, &font(400, size)), sum, "{text:?} at {size}");
            }
        }
    }

    #[test]
    fn kerning_narrows() {
        let f = db();
        for text in ["AVAW", "To", "Wave", "Vo"] {
            let naive: f32 = text.chars().map(|c| f.advance_width(c.encode_utf8(&mut [0; 4]), &font(400, 32.0))).sum();
            assert!(f.advance_width(text, &font(400, 32.0)) < naive - 1e-3, "{text:?}");
        }
        // Font units as rustybuzz 0.20 gives them.
        let advances: Vec<f32> = f.shape("To", &font(400, 32.0)).iter().map(|g| g.x_advance).collect();
        assert_eq!(advances, [903.0 * (32.0 / 2048.0), 1253.0 * (32.0 / 2048.0)]);
    }

    #[test]
    fn a_ligature_keeps_the_cluster_of_its_first_letter() {
        let f = db();
        let clusters = |text: &str| f.shape(text, &font(400, 16.0)).iter().map(|g| g.cluster).collect::<Vec<_>>();
        assert_eq!(clusters("\u{e9}fin"), [0, 2, 4]);
        assert_eq!(clusters("\u{e9}tin"), [0, 2, 3, 4]);
    }

    /// Font units and glyphs as rustybuzz 0.20 gives them.
    #[test]
    fn default_ignorables_are_spaces_without_an_advance() {
        let f = db();
        let shape = |text: &str| -> Vec<(u16, f32)> {
            f.shape(text, &font(400, 2048.0)).iter().map(|g| (g.glyph_id, g.x_advance)).collect()
        };
        let (space, fi) = (glyph(&f, ' '), glyph(&f, '\u{fb01}'));
        for c in ['\u{ad}', '\u{34f}', '\u{61c}', '\u{180e}', '\u{200b}', '\u{200d}', '\u{fe0f}', '\u{feff}', '\u{e0100}'] {
            assert_eq!(shape(&format!("{c}")), [(space, 0.0)], "{c:?}");
            // They hinder neither kerning nor ligatures.
            assert_eq!(shape(&format!("T{c}o")), [(55, 903.0), (space, 0.0), (82, 1253.0)], "{c:?}");
            assert_eq!(shape(&format!("f{c}i")), [(fi, 1290.0), (space, 0.0)], "{c:?}");
        }
        for c in ['\u{180b}', '\u{200c}', '\u{e0041}'] {
            assert_eq!(shape(&format!("f{c}i")), [(73, 721.0), (space, 0.0), (76, 569.0)], "{c:?}");
        }
        // The Hangul fillers are drawn.
        assert_ne!(shape("\u{3164}"), [(space, 0.0)]);
        let font = font(400, 16.0);
        assert_eq!(f.advance_width("soft\u{ad}hyphen", &font), f.advance_width("softhyphen", &font));
        let clusters: Vec<usize> = f.shape("\u{ad}a\u{ad}\u{200c}b\u{ad}", &font).iter().map(|g| g.cluster).collect();
        assert_eq!(clusters, [0, 2, 3, 5, 8, 9]);
    }

    #[test]
    fn a_missing_character_is_glyph_0() {
        let shaped = db().shape("a\u{4e00}", &font(400, 16.0));
        assert_ne!(shaped[0].glyph_id, 0);
        assert_eq!(shaped[1].glyph_id, 0);
    }

    #[test]
    fn pathological_sizes_do_not_panic() {
        let f = db();
        let x = glyph(&f, 'x');
        for size in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN, -1.0, 0.0, 1e9] {
            let advance = f.advance_width("Hello", &font(400, size));
            assert!(advance.is_finite() && advance >= 0.0, "{size}");
            let m = f.line_metrics(&font(400, size));
            assert!(m.ascent.is_finite() && m.ascent >= 0.0, "{size}");
            assert!(m.descent.is_finite() && m.descent >= 0.0, "{size}");
            let g = f.rasterize_indexed_glyph(FaceId::Regular, false, x, size);
            assert_eq!(g.width * g.height, g.coverage.len(), "{size}");
        }
        assert_eq!(f.advance_width("Hello", &font(400, 1e9)), f.advance_width("Hello", &font(400, MAX_FONT_PX)));
    }

    /// The FNV-1a hash of every glyph of the regular and bold faces, from starfish-rs's own `glyph.rs` fed by
    /// ttf-parser 0.25.1. Those of the others and of slanted ones are ours, so that both compilers give the same.
    #[test]
    fn every_mask_is_that_of_starfish_rs() {
        let f = all();
        let hash_of = |face: FaceId, italic: bool, size: f32| {
            let mut h = 0xcbf29ce484222325u64;
            for id in 0..f.face(face).number_of_glyphs() {
                let g = f.rasterize_indexed_glyph(face, italic, id, size);
                let numbers = [g.width as u32, g.height as u32, g.left as u32, g.top as u32, g.advance.to_bits()];
                for b in numbers.iter().flat_map(|n| n.to_be_bytes()).chain(g.coverage.iter().copied()) {
                    h = (h ^ b as u64).wrapping_mul(0x100000001b3);
                }
            }
            h
        };
        let hash = |face: FaceId, size: f32| hash_of(face, false, size);
        assert_eq!(hash(FaceId::Regular, 13.0), 0x0f0943dcff8999bd);
        assert_eq!(hash(FaceId::Regular, 16.0), 0xd8a78561ae6aea95);
        assert_eq!(hash(FaceId::Regular, 28.0), 0x323f3397018d519f);
        assert_eq!(hash(FaceId::Regular, 32.0), 0x24cc770641e66c89);
        assert_eq!(hash(FaceId::Bold, 16.0), 0x116382a1ac28b7e4);
        assert_eq!(hash(FaceId::Bold, 28.0), 0x8541cd077a78703d);
        assert_eq!([hash(FaceId::Mono, 16.0), hash(FaceId::MonoBold, 16.0)], [0x963dd86702ce016a, 0x1934c24dacd95aff]);
        assert_eq!(hash_of(FaceId::Regular, true, 16.0), 0x0e32701a1dc95bf5);
        assert_eq!(hash_of(FaceId::MonoBold, true, 16.0), 0xead9ba9b82716bf1);
    }
}
