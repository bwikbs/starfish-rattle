pub use starfish_glyph::GlyphBitmap;
pub use starfish_ttf::FaceError;

/// 기본 Regular 면. starfish-rs가 내장한 파일과 md5가 같다(`6d5eb3d5b2ed190cab2be8a39e8877a5`).
pub const DEFAULT_REGULAR_PATH: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";
pub const DEFAULT_BOLD_PATH: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceId { Regular, Bold }

/// px 단위. `x_advance`에는 커닝이 들어 있다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapedGlyph {
    pub face: FaceId,
    pub glyph_id: u16,
    pub x_advance: f32,
    pub x_offset: f32,
    pub y_offset: f32,
    pub cluster: usize,
}

/// 정수 픽셀로 반올림한 줄 메트릭. 둘 다 양수.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics { pub ascent: f32, pub descent: f32, pub line_gap: f32 }

/// 면 둘(Regular, 선택적 Bold). 캐시도 내부 가변성도 없다.
pub struct FontDb { regular: starfish_ttf::Face, bold: Option<starfish_ttf::Face> }

impl FontDb {
    /// 파일 입출력은 호출자가 한다(`starfish_engine::load_fonts`).
    pub fn from_bytes(regular: Vec<u8>, bold: Option<Vec<u8>>) -> Result<FontDb, FaceError> { todo!() }
    /// `weight >= 600`이고 Bold 면이 있으면 `Bold`, 아니면 `Regular`.
    pub fn face_for(&self, weight: u16) -> FaceId { todo!() }
    /// `text` 전체를 LTR 한 런으로 shaping 한다: cmap(없는 글자는 글리프 0) → GSUB → hmtx → GPOS.
    /// `scale = size / units_per_em as f32`, `x_advance = units as f32 * scale` (이 순서로 계산).
    pub fn shape(&self, text: &str, weight: u16, size: f32) -> Vec<ShapedGlyph> { todo!() }
    /// `shape(..)`의 `x_advance`를 앞에서부터 차례로 더한 값(`0.0`에서 시작).
    pub fn advance_width(&self, text: &str, weight: u16, size: f32) -> f32 { todo!() }
    /// `ascent = round(ascender * scale)`, `descent = round(-descender * scale)`, `line_gap = max(round(line_gap * scale), 0)`.
    pub fn line_metrics(&self, weight: u16, size: f32) -> FontMetrics { todo!() }
    pub fn rasterize_indexed_glyph(&self, face: FaceId, glyph_id: u16, size: f32) -> GlyphBitmap { todo!() }
}
