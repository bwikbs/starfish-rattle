mod cmap;
mod glyf;
mod read;
#[cfg(test)]
mod tests;

use read::{i16_at, u16_at, u32_at};

/// The most tables of a file. Real ones have some 20, and each look for one goes through the list.
const MAX_TABLES: u16 = 64;

/// The longest outline (em, along x plus along y, by the control points) and the largest box (em²)
/// of a glyph in a sound face. The time to draw it grows with both.
const MAX_LENGTH: f32 = 256.0;
const MAX_AREA: f32 = 64.0;

/// 글꼴 단위(font unit), y는 위쪽이 +.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathSeg {
    MoveTo { x: f32, y: f32 },
    LineTo { x: f32, y: f32 },
    QuadTo { x1: f32, y1: f32, x: f32, y: f32 },
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceError {
    /// sfnt 머리말이 TrueType(0x00010000 / `true`)이 아님.
    BadMagic,
    /// 표 디렉터리나 필수 표가 파일 범위를 벗어남.
    Truncated,
    /// 표가 `MAX_TABLES`보다 많음.
    TooManyTables,
    /// 필수 표(`head`, `hhea`, `maxp`, `hmtx`, `cmap`, `loca`, `glyf`)가 없음.
    MissingTable([u8; 4]),
    /// 필수 표의 값이 쓸 수 없음(예: `unitsPerEm == 0`, 지원하는 `cmap` 하위 표 없음).
    BadTable([u8; 4]),
}

/// TrueType(`glyf`) 글꼴 한 면. 파일 바이트를 소유한다(수명 인자 없음).
/// `parse`가 성공한 뒤의 모든 메서드는 깨진 데이터에도 panic 하지 않는다.
pub struct Face {
    data: Vec<u8>,
    units_per_em: u16,
    ascender: i16,
    descender: i16,
    line_gap: i16,
    number_of_glyphs: u16,
    /// Never 0.
    number_of_h_metrics: u16,
    long_loca: bool,
    subtable: cmap::Subtable,
    hmtx: Span,
    cmap: Span,
    loca: Span,
    glyf: Span,
    gsub: Option<Span>,
    gpos: Option<Span>,
    x_height: f32,
}

/// Those of `hhea`, or the typographic ones of `OS/2` if it says so or `hhea` has none. As in Chrome, no line is above
/// or below itself.
fn line_heights(hhea: [i16; 3], os2: &[u8]) -> [i16; 3] {
    let is_typo = u16_at(os2, 62).is_some_and(|flags| flags & 0x80 != 0) || hhea[..2] == [0, 0];
    let typo = || Some([i16_at(os2, 68)?, i16_at(os2, 70)?, i16_at(os2, 72)?]);
    let [ascender, descender, line_gap] = if is_typo { typo().unwrap_or(hhea) } else { hhea };
    [ascender.max(0), -descender.saturating_abs(), line_gap.max(0)]
}

/// What `Face::check` knows of a glyph.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    /// The left, bottom, right and top of a box around the outline, in font units. 0 without one.
    pub area: [f32; 4],
    /// How many points and components are read for it.
    pub points: u32,
}

/// A table's place in the file.
#[derive(Clone, Copy)]
struct Span {
    start: usize,
    end: usize,
}

impl Face {
    pub fn parse(data: Vec<u8>) -> Result<Face, FaceError> {
        let magic = u32_at(&data, 0).ok_or(FaceError::Truncated)?;
        if magic != 0x0001_0000 && magic != u32::from_be_bytes(*b"true") {
            return Err(FaceError::BadMagic);
        }
        let tables = u16_at(&data, 4).ok_or(FaceError::Truncated)?;
        if tables > MAX_TABLES {
            return Err(FaceError::TooManyTables);
        }
        if data.len() < 12 + usize::from(tables) * 16 {
            return Err(FaceError::Truncated);
        }

        let head = find_table(&data, *b"head")?;
        let hhea = find_table(&data, *b"hhea")?;
        let maxp = find_table(&data, *b"maxp")?;
        let hmtx = find_table(&data, *b"hmtx")?;
        let cmap = find_table(&data, *b"cmap")?;
        let loca = find_table(&data, *b"loca")?;
        let glyf = find_table(&data, *b"glyf")?;

        let (units_per_em, long_loca) =
            read_head(bytes(&data, head)).ok_or(FaceError::BadTable(*b"head"))?;
        let (heights, number_of_h_metrics) =
            read_hhea(bytes(&data, hhea)).ok_or(FaceError::BadTable(*b"hhea"))?;
        let os2 = find_table(&data, *b"OS/2").map_or(&[][..], |os2| bytes(&data, os2));
        let [ascender, descender, line_gap] = line_heights(heights, os2);
        let number_of_glyphs = u16_at(bytes(&data, maxp), 4)
            .filter(|&count| count > 0)
            .ok_or(FaceError::BadTable(*b"maxp"))?;
        if number_of_h_metrics == 0 || hmtx.end - hmtx.start < usize::from(number_of_h_metrics) * 4
        {
            return Err(FaceError::BadTable(*b"hmtx"));
        }
        let subtable = cmap::choose(bytes(&data, cmap)).ok_or(FaceError::BadTable(*b"cmap"))?;

        let mut face = Face {
            units_per_em,
            ascender,
            descender,
            line_gap,
            number_of_glyphs,
            number_of_h_metrics,
            long_loca,
            subtable,
            hmtx,
            cmap,
            loca,
            glyf,
            gsub: find_table(&data, *b"GSUB").ok(),
            gpos: find_table(&data, *b"GPOS").ok(),
            x_height: 0.0,
            data,
        };
        if let Some(x) = face.glyph_index('x').and_then(|x| face.outline_glyph(x)) {
            face.x_height = measure(&x).1[3];
        }
        Ok(face)
    }

    /// Reads every glyph once. `None` if one of them, or all of them, are more than any real font has.
    /// `points_left` is what all faces of a page may still have, and goes down also for a refused one.
    pub fn check(&self, points_left: &mut usize) -> Option<Vec<Extent>> {
        let em = f32::from(self.units_per_em);
        let mut extents = vec![Extent { area: [0.0; 4], points: 0 }; usize::from(self.number_of_glyphs)];
        for id in 0..self.number_of_glyphs {
            let mut points = 0;
            let outline = glyf::outline(&self.glyphs(), id, &mut points);
            // A contour of one point has three segments, and underlined text holds all of them.
            let read = points.max(outline.as_ref().map_or(0, Vec::len));
            let is_over = points > glyf::MAX_POINTS || read > *points_left;
            *points_left = points_left.saturating_sub(read);
            if is_over {
                return None;
            }
            let Some(outline) = outline else { continue };
            let (length, [left, bottom, right, top]) = measure(&outline);
            // Text can be slanted, and a high and narrow glyph has a large box then.
            let area = (right - left + (top - bottom) / 4.0) * (top - bottom) / (em * em);
            if length > MAX_LENGTH * em || area > MAX_AREA {
                return None;
            }
            extents[usize::from(id)] = Extent { area: [left, bottom, right, top], points: points as u32 };
        }
        Some(extents)
    }

    pub fn units_per_em(&self) -> u16 {
        self.units_per_em
    }

    /// Above the baseline, in font units. As `line_gap` it is not negative, and `descender` is not positive.
    pub fn ascender(&self) -> i16 {
        self.ascender
    }

    pub fn descender(&self) -> i16 {
        self.descender
    }

    pub fn line_gap(&self) -> i16 {
        self.line_gap
    }

    /// The top of the outline of `x`, or 0 if there is none.
    pub fn x_height(&self) -> f32 {
        self.x_height
    }

    pub fn number_of_glyphs(&self) -> u16 {
        self.number_of_glyphs
    }

    /// `cmap` format 12(있으면 우선) 또는 4. 없는 글자와 글리프 0은 `None`.
    pub fn glyph_index(&self, c: char) -> Option<u16> {
        cmap::glyph_index(bytes(&self.data, self.cmap), self.subtable, c)
    }

    /// `hmtx`의 advance(글꼴 단위). `glyph_id >= number_of_glyphs()`면 `None`.
    pub fn glyph_hor_advance(&self, glyph_id: u16) -> Option<u16> {
        if glyph_id >= self.number_of_glyphs {
            return None;
        }
        // The last advance is that of all later glyphs too.
        let index = glyph_id.min(self.number_of_h_metrics - 1);
        u16_at(bytes(&self.data, self.hmtx), usize::from(index) * 4)
    }

    /// 윤곽. 윤곽이 없는 글리프(공백)나 깨진 데이터는 `None`.
    /// 세그먼트 열은 `ttf-parser` 0.25의 `Face::outline_glyph`가 `OutlineBuilder`에 부르는 것과 같다
    /// (합성 글리프는 변환을 적용해 펼친다, 깊이 한도 32).
    pub fn outline_glyph(&self, glyph_id: u16) -> Option<Vec<PathSeg>> {
        glyf::outline(&self.glyphs(), glyph_id, &mut 0)
    }

    fn glyphs(&self) -> glyf::Tables<'_> {
        glyf::Tables {
            loca: bytes(&self.data, self.loca),
            long_loca: self.long_loca,
            glyf: bytes(&self.data, self.glyf),
            number_of_glyphs: self.number_of_glyphs,
        }
    }

    /// 표의 원시 바이트(`b"GSUB"`, `b"GPOS"` …).
    pub fn table(&self, tag: [u8; 4]) -> Option<&[u8]> {
        let span = match &tag {
            // For each word.
            b"GSUB" => self.gsub,
            b"GPOS" => self.gpos,
            _ => find_table(&self.data, tag).ok(),
        };
        span.map(|span| bytes(&self.data, span))
    }
}

/// How far the outline goes along x plus along y, and its left, bottom, right and top. The control
/// points of curves count, so neither is less than that of the curve.
fn measure(outline: &[PathSeg]) -> (f32, [f32; 4]) {
    let mut length = 0.0;
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let mut at = (0.0, 0.0);
    let mut add = |x: f32, y: f32, is_drawn: bool| {
        if is_drawn {
            length += (x - at.0).abs() + (y - at.1).abs();
        }
        at = (x, y);
        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    };
    for segment in outline {
        match *segment {
            PathSeg::MoveTo { x, y } => add(x, y, false),
            PathSeg::LineTo { x, y } => add(x, y, true),
            PathSeg::QuadTo { x1, y1, x, y } => {
                add(x1, y1, true);
                add(x, y, true);
            }
            // There is a line back to the start before it.
            PathSeg::Close => {}
        }
    }
    (length, b)
}

fn find_table(data: &[u8], tag: [u8; 4]) -> Result<Span, FaceError> {
    let tables = usize::from(u16_at(data, 4).ok_or(FaceError::Truncated)?);
    for index in 0..tables {
        let record = 12 + index * 16;
        if u32_at(data, record) == Some(u32::from_be_bytes(tag)) {
            let start = u32_at(data, record + 8).ok_or(FaceError::Truncated)? as usize;
            let length = u32_at(data, record + 12).ok_or(FaceError::Truncated)? as usize;
            let end = start + length;
            if end > data.len() {
                return Err(FaceError::Truncated);
            }
            return Ok(Span { start, end });
        }
    }
    Err(FaceError::MissingTable(tag))
}

/// The bytes of a table that `find_table` found in this data.
fn bytes(data: &[u8], span: Span) -> &[u8] {
    &data[span.start..span.end]
}

/// `unitsPerEm`, and whether the offsets in `loca` have 32 bits.
fn read_head(head: &[u8]) -> Option<(u16, bool)> {
    let units_per_em = u16_at(head, 18)?;
    let long_loca = match u16_at(head, 50)? {
        0 => false,
        1 => true,
        _ => return None,
    };
    if (16..=16384).contains(&units_per_em) {
        Some((units_per_em, long_loca))
    } else {
        None
    }
}

/// The ascender, descender and line gap, and the number of metrics in `hmtx`.
fn read_hhea(hhea: &[u8]) -> Option<([i16; 3], u16)> {
    Some((
        [i16_at(hhea, 4)?, i16_at(hhea, 6)?, i16_at(hhea, 8)?],
        u16_at(hhea, 34)?,
    ))
}
