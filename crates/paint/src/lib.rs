use starfish_dom::Document;
use starfish_layout::{BoxTree, FontQuery, LineMetrics, Rect, TextMeasurer};
use starfish_style::{FontWeight, Rgba, StyledTree};

pub use starfish_font::{FontDb, GlyphBitmap};
pub use starfish_raster::Pixmap;

/// 페이지 좌표의 그리기 명령. 좌표는 f32 그대로이고 반올림은 래스터가 한다. 색은 straight RGBA.
#[derive(Debug, Clone, PartialEq)]
pub enum PaintCmd {
    FillRect { rect: Rect, color: Rgba },
    /// `origin`은 content 영역의 왼쪽 위. 기준선은 `origin.1 + ascent`.
    GlyphRun { origin: (f32, f32), text: String, font_size: f32, weight: FontWeight, color: Rgba, ascent: f32 },
}

/// `FontDb`를 레이아웃의 `TextMeasurer`로: 레이아웃이 재는 폭 == 페인트가 걷는 펜.
pub struct FontMeasurer<'a>(pub &'a FontDb);

impl TextMeasurer for FontMeasurer<'_> {
    fn measure(&self, text: &str, font: &FontQuery) -> f32 { todo!() }
    fn line_metrics(&self, font: &FontQuery) -> LineMetrics { todo!() }
}

/// 전위 순서로 박스마다 배경 → 테두리(4변) → 텍스트. 맨 앞에 캔버스 배경
/// (`canvas` = 픽셀 버퍼의 (폭, 높이)).
pub fn build_display_list(tree: &BoxTree, doc: &Document, styled: &StyledTree, fonts: &FontDb, canvas: (f32, f32)) -> Vec<PaintCmd> { todo!() }

/// 흰색 `width × height` 버퍼에 명령을 순서대로 그린다. 버퍼를 만들 수 없으면 1×1.
pub fn rasterize(cmds: &[PaintCmd], width: u32, height: u32, fonts: &FontDb) -> Pixmap { todo!() }

/// `build_display_list` + `rasterize`.
pub fn paint(tree: &BoxTree, doc: &Document, styled: &StyledTree, fonts: &FontDb, width: u32, height: u32) -> Pixmap { todo!() }
