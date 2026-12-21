use starfish_css::{Selector, Stylesheet};
use starfish_dom::Document;

pub use starfish_css::Rgba;
pub use starfish_dom::NodeId;

/// `em`/`rem`은 계산 시점에 `Px`가 된다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Length { Px(f32), Percent(f32), Auto }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display { Block, Inline, InlineBlock, None }

/// `Solid`만 그린다. `hidden`은 `None`, 나머지 선 종류는 `Solid`로 접는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderStyle { None, Solid }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign { Left, Right, Center, Justify }

/// `normal` 400, `bold` 700.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontWeight(pub u16);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineHeight { Normal, Number(f32), Px(f32) }

#[derive(Debug, Clone, PartialEq)]
pub struct ComputedStyle {
    pub display: Display,
    pub width: Length,
    pub height: Length,
    pub margin_top: Length,
    pub margin_right: Length,
    pub margin_bottom: Length,
    pub margin_left: Length,
    pub padding_top: Length,
    pub padding_right: Length,
    pub padding_bottom: Length,
    pub padding_left: Length,
    pub border_top_width: f32,
    pub border_right_width: f32,
    pub border_bottom_width: f32,
    pub border_left_width: f32,
    pub border_style: BorderStyle,
    pub border_color: Rgba,
    pub color: Rgba,
    pub background_color: Rgba,
    pub font_size: f32,
    pub font_weight: FontWeight,
    pub line_height: LineHeight,
    pub text_align: TextAlign,
    pub font_family: Vec<String>,
}

impl ComputedStyle {
    /// 모든 속성이 초기값인 스타일(`display: inline`, `font_size: 16.0`, 검정, 투명 배경 …).
    pub fn initial() -> ComputedStyle { todo!() }
}

/// 요소마다 계산 스타일 하나. `NodeId::index()`로 색인하는 `Vec`이다(starfish-rs의 `HashMap`+`Rc` 대신).
#[derive(Debug, Default)]
pub struct StyledTree { styles: Vec<Option<ComputedStyle>> }

impl StyledTree {
    /// 스타일이 없는 노드(요소가 아님)면 panic.
    pub fn computed(&self, id: NodeId) -> &ComputedStyle { todo!() }
    pub fn get(&self, id: NodeId) -> Option<&ComputedStyle> { todo!() }
}

/// UA 시트 + `author_sheets`(주어진 순서)로 모든 요소를 cascade 한다. 실패하지 않는다.
pub fn style_tree(doc: &Document, author_sheets: &[Stylesheet]) -> StyledTree { todo!() }

/// `element`(요소 노드)가 `selector`에 맞는가.
pub fn matches(doc: &Document, element: NodeId, selector: &Selector) -> bool { todo!() }
