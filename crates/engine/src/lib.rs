use starfish_dom::Document;

pub use starfish_font::FontDb;
pub use starfish_raster::Pixmap;

/// 픽셀 버퍼 한 변의 상한.
pub const MAX_DIMENSION: u32 = 20_000;

/// 글꼴 파일을 읽어 `FontDb`를 만든다. `bold`가 `None`이거나 읽지 못하면 Regular만 쓴다.
/// Regular를 읽지 못하거나 파싱하지 못하면 사람이 읽을 메시지를 `Err`로.
pub fn load_fonts(regular: &str, bold: Option<&str>) -> Result<FontDb, String> { todo!() }

/// 문서의 모든 `<style>` 요소의 텍스트를 문서 순서로 이어 붙인다(사이에 `\n`).
pub fn extract_css(doc: &Document) -> String { todo!() }

/// HTML → 픽셀. `css`가 있으면 문서의 `<style>` 뒤에 오는 저자 시트로 더한다.
/// 버퍼 크기는 `clamp(round(viewport_width)) × clamp(round(page_height))`, 각 1 이상 `MAX_DIMENSION` 이하.
/// 실패하지 않는다.
pub fn render(html: &str, css: Option<&str>, viewport_width: f32, fonts: &FontDb) -> Pixmap { todo!() }

/// `Pixmap` → PNG 파일 바이트.
pub fn encode_png(pixmap: &Pixmap) -> Vec<u8> { todo!() }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DumpStage { Dom, Style, Layout, Display }

/// 파이프라인의 중간 결과를 결정적인 텍스트로(한 줄에 항목 하나, `f32`는 `to_bits()`의 16진 8자리).
/// 같은 소스의 rustc 빌드와 Rattle 빌드를 `diff`로 비교하는 데 쓴다.
pub fn dump(stage: DumpStage, html: &str, css: Option<&str>, viewport_width: f32, fonts: &FontDb) -> String { todo!() }
