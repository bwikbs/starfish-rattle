/// 글리프 하나의 8비트 coverage 마스크와 펜 원점(기준선) 기준 위치.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphBitmap {
    pub width: usize,
    pub height: usize,
    /// 마스크 왼쪽 변의 x (오른쪽이 +).
    pub left: i32,
    /// 기준선에서 마스크 위쪽 변까지(위쪽이 +).
    pub top: i32,
    /// px 단위 advance: `px / units_per_em * advance_units`.
    pub advance: f32,
    /// `width * height`개, 행 우선.
    pub coverage: Vec<u8>,
}

/// 글꼴 단위의 윤곽을 선분으로 모은다(곡선은 평탄화). 내부는 비공개.
pub struct Outline { units_per_em: f32 }

impl Outline {
    pub fn new(units_per_em: u16) -> Outline { todo!() }
    pub fn move_to(&mut self, x: f32, y: f32) { todo!() }
    pub fn line_to(&mut self, x: f32, y: f32) { todo!() }
    pub fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) { todo!() }
    pub fn close(&mut self) { todo!() }
}

/// `outline`을 em당 `px` 픽셀로 래스터한다. `px <= 0`이거나 선분이 없으면 빈 마스크
/// (`width == 0`; 이때도 `advance`는 채운다 — 단 `px <= 0`이면 0).
/// 결과는 starfish-rs `crates/paint/src/glyph.rs`(= fontdue 0.9.3)와 바이트 단위로 같아야 한다.
pub fn rasterize(outline: Outline, px: f32, advance_units: u16) -> GlyphBitmap { todo!() }
