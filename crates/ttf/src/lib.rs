mod cmap;
mod glyf;
mod read;
#[cfg(test)]
mod tests;

use read::{i16_at, u16_at, u32_at};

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
        let ([ascender, descender, line_gap], number_of_h_metrics) =
            read_hhea(bytes(&data, hhea)).ok_or(FaceError::BadTable(*b"hhea"))?;
        let number_of_glyphs = u16_at(bytes(&data, maxp), 4)
            .filter(|&count| count > 0)
            .ok_or(FaceError::BadTable(*b"maxp"))?;
        if number_of_h_metrics == 0 || hmtx.end - hmtx.start < usize::from(number_of_h_metrics) * 4
        {
            return Err(FaceError::BadTable(*b"hmtx"));
        }
        let subtable = cmap::choose(bytes(&data, cmap)).ok_or(FaceError::BadTable(*b"cmap"))?;

        Ok(Face {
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
            data,
        })
    }

    pub fn units_per_em(&self) -> u16 {
        self.units_per_em
    }

    /// `hhea`의 값(글꼴 단위). `descender`는 음수.
    pub fn ascender(&self) -> i16 {
        self.ascender
    }

    pub fn descender(&self) -> i16 {
        self.descender
    }

    pub fn line_gap(&self) -> i16 {
        self.line_gap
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
        let tables = glyf::Tables {
            loca: bytes(&self.data, self.loca),
            long_loca: self.long_loca,
            glyf: bytes(&self.data, self.glyf),
            number_of_glyphs: self.number_of_glyphs,
        };
        glyf::outline(&tables, glyph_id)
    }

    /// 표의 원시 바이트(`b"GSUB"`, `b"GPOS"` …).
    pub fn table(&self, tag: [u8; 4]) -> Option<&[u8]> {
        find_table(&self.data, tag)
            .ok()
            .map(|span| bytes(&self.data, span))
    }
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
