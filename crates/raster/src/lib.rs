/// 미리 곱한(premultiplied) RGBA8 픽셀 버퍼, 행 우선. `data.len() == width * height * 4`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixmap { width: u32, height: u32, data: Vec<u8> }

impl Pixmap {
    /// 투명 검정으로 채운 버퍼. 폭·높이가 0이거나 `width * height * 4`가 `usize`를 넘으면 `None`.
    pub fn new(width: u32, height: u32) -> Option<Pixmap> { todo!() }
    pub fn width(&self) -> u32 { todo!() }
    pub fn height(&self) -> u32 { todo!() }
    pub fn data(&self) -> &[u8] { todo!() }
    pub fn data_mut(&mut self) -> &mut [u8] { todo!() }
    /// `(x, y)`의 미리 곱한 `[r, g, b, a]`. 범위 밖이면 `None`.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> { todo!() }

    /// 전체를 `color`(straight `[r, g, b, a]`)로 덮어쓴다.
    pub fn fill(&mut self, color: [u8; 4]) { todo!() }

    /// 안티에일리어싱 없는 사각형 src-over. `w <= 0 || h <= 0`이면 아무것도 안 한다.
    /// 변: `l = round(x)`, `t = round(y)`, `r = max(round(x + w), l + 1)`, `b = max(round(y + h), t + 1)`,
    /// 그 뒤 버퍼 범위로 자른다. NaN·무한대는 아무것도 그리지 않는다.
    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [u8; 4]) { todo!() }

    /// 8비트 coverage 마스크(`cov_width * cov_height`, 행 우선)를 `(gx, gy)`에 `color`로 src-over.
    /// 픽셀마다 `a = cov * color.a / 255`(정수 나눗셈), 버퍼 밖은 자른다.
    /// `coverage.len() < cov_width * cov_height`이면 아무것도 안 한다.
    pub fn blit_coverage(&mut self, coverage: &[u8], cov_width: usize, cov_height: usize, gx: i32, gy: i32, color: [u8; 4]) { todo!() }

    /// PNG용: 미리 곱한 값을 되돌린 straight RGBA8 사본(`a == 255`와 `a == 0`은 그대로).
    pub fn to_straight_rgba(&self) -> Vec<u8> { todo!() }
}
