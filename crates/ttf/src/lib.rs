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
pub struct Face { data: Vec<u8> }

impl Face {
    pub fn parse(data: Vec<u8>) -> Result<Face, FaceError> { todo!() }
    pub fn units_per_em(&self) -> u16 { todo!() }
    /// `hhea`의 값(글꼴 단위). `descender`는 음수.
    pub fn ascender(&self) -> i16 { todo!() }
    pub fn descender(&self) -> i16 { todo!() }
    pub fn line_gap(&self) -> i16 { todo!() }
    pub fn number_of_glyphs(&self) -> u16 { todo!() }
    /// `cmap` format 12(있으면 우선) 또는 4. 없는 글자와 글리프 0은 `None`.
    pub fn glyph_index(&self, c: char) -> Option<u16> { todo!() }
    /// `hmtx`의 advance(글꼴 단위). `glyph_id >= number_of_glyphs()`면 `None`.
    pub fn glyph_hor_advance(&self, glyph_id: u16) -> Option<u16> { todo!() }
    /// 윤곽. 윤곽이 없는 글리프(공백)나 깨진 데이터는 `None`.
    /// 세그먼트 열은 `ttf-parser` 0.25의 `Face::outline_glyph`가 `OutlineBuilder`에 부르는 것과 같다
    /// (합성 글리프는 변환을 적용해 펼친다, 깊이 한도 32).
    pub fn outline_glyph(&self, glyph_id: u16) -> Option<Vec<PathSeg>> { todo!() }
    /// 표의 원시 바이트(`b"GSUB"`, `b"GPOS"` …).
    pub fn table(&self, tag: [u8; 4]) -> Option<&[u8]> { todo!() }
}
