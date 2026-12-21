use starfish_dom::Document;
use starfish_style::{ComputedStyle, FontWeight, StyledTree};

pub use starfish_dom::NodeId;

// ---- dimensions.rs ----
/// 페이지 절대 좌표의 사각형(px).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect { pub x: f32, pub y: f32, pub width: f32, pub height: f32 }

impl Rect {
    pub fn expanded_by(&self, edge: &EdgeSizes) -> Rect { todo!() }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EdgeSizes { pub top: f32, pub right: f32, pub bottom: f32, pub left: f32 }

/// `content`가 절대 좌표의 content 사각형. `margin`은 지정값을 푼 것(상쇄 결과가 아니다).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Dimensions { pub content: Rect, pub padding: EdgeSizes, pub border: EdgeSizes, pub margin: EdgeSizes }

impl Dimensions {
    pub fn padding_box(&self) -> Rect { todo!() }
    pub fn border_box(&self) -> Rect { todo!() }
    pub fn margin_box(&self) -> Rect { todo!() }
}

// ---- measure.rs ----
/// 정수 픽셀 메트릭. `Normal` 줄 높이는 `ascent + descent + line_gap`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineMetrics { pub ascent: f32, pub descent: f32, pub line_gap: f32 }

impl LineMetrics {
    pub fn normal_line_height(&self) -> f32 { todo!() }
}

/// 면과 크기를 정하는 데 필요한 것. `family`는 M1에서 해석하지 않는다(면은 `weight`로만 고른다).
#[derive(Debug, Clone, Copy)]
pub struct FontQuery<'a> { pub family: &'a [String], pub weight: FontWeight, pub size: f32 }

impl<'a> FontQuery<'a> {
    pub fn of(style: &'a ComputedStyle) -> FontQuery<'a> { todo!() }
}

/// 레이아웃이 텍스트 폭과 줄 메트릭을 묻는 창구. `dyn`으로 쓰지 않는다(제네릭 인자).
pub trait TextMeasurer {
    /// `text`(공백 없는 단어 하나, 또는 `" "`)의 advance 폭(px).
    fn measure(&self, text: &str, font: &FontQuery) -> f32;
    fn line_metrics(&self, font: &FontQuery) -> LineMetrics;
}

/// 테스트용: 글자당 `0.5 * size`, 메트릭은 `size`의 0.8 / 0.2 / 0.2.
pub struct DefaultMeasurer;

impl TextMeasurer for DefaultMeasurer {
    fn measure(&self, text: &str, font: &FontQuery) -> f32 { todo!() }
    fn line_metrics(&self, font: &FontQuery) -> LineMetrics { todo!() }
}

// ---- boxtree.rs ----
/// `BoxTree` 안의 색인.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BoxId(u32);

impl BoxId {
    pub fn index(self) -> usize { todo!() }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxKind {
    /// 블록 레벨 박스. 자식이 전부 블록이거나 전부 `LineBox`다.
    BlockContainer,
    /// `display: inline`/`inline-block` 요소. 레이아웃이 끝난 트리에는 남지 않는다(줄로 펼쳐짐).
    InlineBox,
    /// 인라인 자식 묶음을 감싸는 익명 블록.
    AnonymousBlock,
    /// 텍스트. 레이아웃 뒤에는 `LineBox`의 자식인 단어 조각 하나.
    TextRun,
    /// 인라인 레이아웃이 만든 한 줄.
    LineBox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxStyleRef {
    /// 스타일 있는 요소(`TextRun`은 부모 요소).
    Node(NodeId),
    /// 익명 박스·줄: 박스 모델 속성은 초기값, 글꼴·색은 이 요소의 것.
    Anonymous(NodeId),
}

impl BoxStyleRef {
    pub fn node(&self) -> NodeId { todo!() }
}

#[derive(Debug, Clone)]
pub struct LayoutBox {
    pub kind: BoxKind,
    pub style: BoxStyleRef,
    /// `TextRun`일 때만 `Some`.
    pub text: Option<String>,
    pub dimensions: Dimensions,
    pub children: Vec<BoxId>,
    /// `LineBox`: 줄 위쪽에서 기준선까지. 그 밖에는 0.
    pub baseline: f32,
}

impl LayoutBox {
    pub fn new(kind: BoxKind, style: BoxStyleRef) -> LayoutBox { todo!() }
    pub fn is_inline_level(&self) -> bool { todo!() }
}

/// 박스 arena. 박스는 지워지지 않는다(인라인 레이아웃이 버린 박스는 도달 불가능한 채 남는다).
#[derive(Debug, Clone)]
pub struct BoxTree { boxes: Vec<LayoutBox>, root: BoxId }

impl BoxTree {
    pub fn root(&self) -> BoxId { todo!() }
    pub fn len(&self) -> usize { todo!() }
    pub fn get(&self, id: BoxId) -> &LayoutBox { todo!() }
    pub fn get_mut(&mut self, id: BoxId) -> &mut LayoutBox { todo!() }
    pub fn push(&mut self, b: LayoutBox) -> BoxId { todo!() }
    /// 루트에서 도달 가능한 박스를 전위 순서로.
    pub fn preorder(&self) -> Vec<BoxId> { todo!() }
    /// `style.node() == node`이고 `LineBox`가 아닌 첫 박스(전위 순서). 테스트용.
    pub fn box_for(&self, node: NodeId) -> Option<BoxId> { todo!() }
    /// 페이지 높이: 루트 마진 박스의 `y + height`.
    pub fn page_height(&self) -> f32 { todo!() }
}

// ---- lib.rs ----
/// 박스 트리를 만들고 폭 `viewport_width`의 초기 컨테이닝 블록에 배치한다.
/// 루트 요소가 없으면 박스 하나(`Anonymous(doc.root())`, 크기 0)짜리 트리.
pub fn layout<M: TextMeasurer>(doc: &Document, styled: &StyledTree, viewport_width: f32, measurer: &M) -> BoxTree { todo!() }

// ---- inline.rs (L2가 맡는 파일; 크레이트 안의 이음매) ----
pub mod inline {
    use super::*;
    use starfish_style::LineHeight;

    /// 사용 줄 높이(px).
    pub fn used_line_height(style: &ComputedStyle, lm: &LineMetrics) -> f32 { let _ = LineHeight::Normal; todo!() }

    /// `container`(content의 x, y, width가 정해진 블록)의 인라인 자식을 줄로 나눈다.
    /// 끝나면 `container.children`은 `LineBox`들이고, 각 `LineBox`의 자식은 단어마다 하나인 `TextRun`이다.
    /// 줄 높이의 합을 돌려준다.
    pub(crate) fn layout_inline<M: TextMeasurer>(tree: &mut BoxTree, container: BoxId, styled: &StyledTree, m: &M) -> f32 { todo!() }
}
