// Ported from starfish-rs crates/style/src/computed.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! `ComputedStyle` and its typed value enums.

use std::rc::Rc;

pub use starfish_css::Rgba;

/// Computed length for box-model sizing/spacing. `em`/`rem` are resolved to
/// `Px` at compute time, so only these three variants survive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Length {
    Px(f32),
    /// `50%` → `Percent(50.0)`; resolved against the containing block by layout.
    Percent(f32),
    Auto,
}

/// As specified: layout makes a float or an absolutely positioned box a block (CSS 2.1 §9.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Block,
    Inline,
    InlineBlock,
    Flex,
    InlineFlex,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxSizing {
    ContentBox,
    BorderBox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    Static,
    Relative,
    Absolute,
    Fixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Float {
    None,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clear {
    None,
    Left,
    Right,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexDirection {
    Row,
    RowReverse,
    Column,
    ColumnReverse,
}

impl FlexDirection {
    pub fn is_row(self) -> bool {
        matches!(self, FlexDirection::Row | FlexDirection::RowReverse)
    }

    pub fn is_reverse(self) -> bool {
        matches!(self, FlexDirection::RowReverse | FlexDirection::ColumnReverse)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexWrap {
    Nowrap,
    Wrap,
}

/// `start` and `left` are `FlexStart`, `end` and `right` are `FlexEnd`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JustifyContent {
    FlexStart,
    FlexEnd,
    Center,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignItems {
    Stretch,
    FlexStart,
    FlexEnd,
    Center,
    Baseline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignSelf {
    Auto,
    Stretch,
    FlexStart,
    FlexEnd,
    Center,
    Baseline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListStyleType {
    Disc,
    Circle,
    Square,
    Decimal,
    None,
}

/// A set of lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextDecorationLine(u8);

impl TextDecorationLine {
    pub const NONE: TextDecorationLine = TextDecorationLine(0);
    pub const UNDERLINE: TextDecorationLine = TextDecorationLine(1);
    pub const OVERLINE: TextDecorationLine = TextDecorationLine(2);
    pub const LINE_THROUGH: TextDecorationLine = TextDecorationLine(4);

    /// Whether it has any of the lines of `f`.
    pub fn contains(self, f: TextDecorationLine) -> bool {
        self.0 & f.0 != 0
    }

    pub fn insert(&mut self, f: TextDecorationLine) {
        self.0 |= f.0;
    }

    pub fn is_none(self) -> bool {
        self.0 == 0
    }
}

/// The lines one element makes, in its own color and font size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decoration {
    pub line: TextDecorationLine,
    pub color: Rgba,
    pub font_size: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GradientLine {
    /// CSS degrees: 0 is up, 90 is right, clockwise. Always finite.
    Angle(f32),
    /// `to top right` and so on. The angle depends on the shape of the box, so paint resolves it
    /// (CSS Images 3 §3.4.1).
    Corner { right: bool, bottom: bool },
}

/// `pos` is only `Px` or `Percent`, and `None` if none was given.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop {
    pub color: Rgba,
    pub pos: Option<Length>,
}

/// `stops` has two or more.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearGradient {
    pub line: GradientLine,
    pub stops: Vec<GradientStop>,
}

/// One outer shadow, in px. `blur >= 0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxShadow {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Rgba,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderStyle {
    /// Also covers `hidden`.
    None,
    /// The only painted line style; dashed/dotted/etc. fold to `Solid`.
    Solid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Right,
    Center,
    Justify,
}

/// `font-weight`, normalized to a numeric weight. `normal`→400, `bold`→700.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FontWeight(pub u16);

/// `line-height`. Resolved to px against the element's own font-size by layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineHeight {
    /// Layout takes it from the font's metrics.
    Normal,
    /// Unitless multiplier of font-size.
    Number(f32),
    /// Absolute length (em/rem/% already folded to px).
    Px(f32),
}

/// Resolved, typed values for the layout-sufficient property subset.
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedStyle {
    // box generation
    pub display: Display,

    // box dimensions
    pub box_sizing: BoxSizing,
    pub width: Length,
    pub height: Length,
    /// `Auto` is the automatic minimum size of a flex item, and 0 for any other box.
    pub min_width: Length,
    pub min_height: Length,
    /// `Auto` is `none`.
    pub max_width: Length,
    pub max_height: Length,

    // position and float
    pub position: Position,
    pub float: Float,
    pub clear: Clear,
    pub top: Length,
    pub right: Length,
    pub bottom: Length,
    pub left: Length,

    // flex container and item
    pub flex_direction: FlexDirection,
    pub flex_wrap: FlexWrap,
    pub justify_content: JustifyContent,
    pub align_items: AlignItems,
    pub align_self: AlignSelf,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub flex_basis: Length,
    pub row_gap: Length,
    pub column_gap: Length,

    // margin (TRBL)
    pub margin_top: Length,
    pub margin_right: Length,
    pub margin_bottom: Length,
    pub margin_left: Length,

    // padding (TRBL)
    pub padding_top: Length,
    pub padding_right: Length,
    pub padding_bottom: Length,
    pub padding_left: Length,

    // border (TRBL widths + one shared style + one shared color)
    pub border_top_width: f32,
    pub border_right_width: f32,
    pub border_bottom_width: f32,
    pub border_left_width: f32,
    pub border_style: BorderStyle,
    pub border_color: Rgba,

    // color / background
    pub color: Rgba,
    pub background_color: Rgba,
    pub background_image: Option<Rc<LinearGradient>>,

    // effects
    /// TL, TR, BR, BL.
    pub border_radius: [Length; 4],
    pub box_shadow: Option<BoxShadow>,
    pub opacity: f32,

    // text / font
    pub font_size: f32,
    pub font_weight: FontWeight,
    pub line_height: LineHeight,
    pub text_align: TextAlign,
    /// Shared, because every element inherits it.
    pub font_family: Rc<Vec<String>>,
    /// The lines this element declares. Not inherited.
    pub text_decoration_line: TextDecorationLine,
    /// All that apply to the text of this element: its own and those of the boxes around it, outermost
    /// first.
    pub decorations: Option<Rc<Vec<Decoration>>>,
    pub list_style_type: ListStyleType,
}

const TRANSPARENT: Rgba = Rgba {
    r: 0,
    g: 0,
    b: 0,
    a: 0,
};
const BLACK: Rgba = Rgba {
    r: 0,
    g: 0,
    b: 0,
    a: 255,
};

impl ComputedStyle {
    /// The all-initial style. Doubles as the synthetic parent of the root.
    pub fn initial() -> ComputedStyle {
        ComputedStyle {
            display: Display::Inline,
            box_sizing: BoxSizing::ContentBox,
            width: Length::Auto,
            height: Length::Auto,
            min_width: Length::Auto,
            min_height: Length::Auto,
            max_width: Length::Auto,
            max_height: Length::Auto,
            position: Position::Static,
            float: Float::None,
            clear: Clear::None,
            top: Length::Auto,
            right: Length::Auto,
            bottom: Length::Auto,
            left: Length::Auto,
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Nowrap,
            justify_content: JustifyContent::FlexStart,
            align_items: AlignItems::Stretch,
            align_self: AlignSelf::Auto,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: Length::Auto,
            row_gap: Length::Px(0.0),
            column_gap: Length::Px(0.0),
            margin_top: Length::Px(0.0),
            margin_right: Length::Px(0.0),
            margin_bottom: Length::Px(0.0),
            margin_left: Length::Px(0.0),
            padding_top: Length::Px(0.0),
            padding_right: Length::Px(0.0),
            padding_bottom: Length::Px(0.0),
            padding_left: Length::Px(0.0),
            border_top_width: 0.0,
            border_right_width: 0.0,
            border_bottom_width: 0.0,
            border_left_width: 0.0,
            border_style: BorderStyle::None,
            border_color: BLACK, // currentColor = initial color
            color: BLACK,
            background_color: TRANSPARENT,
            background_image: None,
            border_radius: [Length::Px(0.0); 4],
            box_shadow: None,
            opacity: 1.0,
            font_size: 16.0,
            font_weight: FontWeight(400),
            line_height: LineHeight::Normal,
            text_align: TextAlign::Left,
            font_family: Rc::new(Vec::new()),
            text_decoration_line: TextDecorationLine::NONE,
            decorations: None,
            list_style_type: ListStyleType::Disc,
        }
    }

    /// Produce a fresh child style: inherited properties copied from `self`,
    /// everything else reset to initial. The cascade then overwrites onto this.
    /// `decorations` propagate, which the cascade stops where they must not.
    pub(crate) fn inherit_from(&self) -> ComputedStyle {
        let mut child = ComputedStyle::initial();
        child.color = self.color;
        child.font_size = self.font_size;
        child.font_weight = self.font_weight;
        child.line_height = self.line_height;
        child.text_align = self.text_align;
        child.font_family = Rc::clone(&self.font_family);
        child.list_style_type = self.list_style_type;
        child.decorations = self.decorations.clone();
        child
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every field by name, so that a new one does not compile until it is here.
    #[test]
    fn initial_values() {
        let zero = Length::Px(0.0);
        let want = ComputedStyle {
            display: Display::Inline,
            box_sizing: BoxSizing::ContentBox,
            width: Length::Auto,
            height: Length::Auto,
            min_width: Length::Auto,
            min_height: Length::Auto,
            max_width: Length::Auto,
            max_height: Length::Auto,
            position: Position::Static,
            float: Float::None,
            clear: Clear::None,
            top: Length::Auto,
            right: Length::Auto,
            bottom: Length::Auto,
            left: Length::Auto,
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Nowrap,
            justify_content: JustifyContent::FlexStart,
            align_items: AlignItems::Stretch,
            align_self: AlignSelf::Auto,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: Length::Auto,
            row_gap: zero,
            column_gap: zero,
            margin_top: zero,
            margin_right: zero,
            margin_bottom: zero,
            margin_left: zero,
            padding_top: zero,
            padding_right: zero,
            padding_bottom: zero,
            padding_left: zero,
            border_top_width: 0.0,
            border_right_width: 0.0,
            border_bottom_width: 0.0,
            border_left_width: 0.0,
            border_style: BorderStyle::None,
            border_color: Rgba { r: 0, g: 0, b: 0, a: 255 },
            color: Rgba { r: 0, g: 0, b: 0, a: 255 },
            background_color: Rgba { r: 0, g: 0, b: 0, a: 0 },
            background_image: None,
            border_radius: [zero; 4],
            box_shadow: None,
            opacity: 1.0,
            font_size: 16.0,
            font_weight: FontWeight(400),
            line_height: LineHeight::Normal,
            text_align: TextAlign::Left,
            font_family: Rc::new(Vec::new()),
            text_decoration_line: TextDecorationLine::NONE,
            decorations: None,
            list_style_type: ListStyleType::Disc,
        };
        assert_eq!(ComputedStyle::initial(), want);
    }

    /// The rest is in `exactly_the_inherited_properties_inherit`.
    #[test]
    fn effects_are_not_inherited() {
        let mut parent = ComputedStyle::initial();
        let stops = vec![GradientStop { color: BLACK, pos: None }; 2];
        parent.background_image = Some(Rc::new(LinearGradient { line: GradientLine::Angle(0.0), stops }));
        parent.border_radius = [Length::Px(1.0); 4];
        parent.box_shadow = Some(BoxShadow { offset_x: 1.0, offset_y: 1.0, blur: 1.0, spread: 1.0, color: BLACK });
        assert_eq!(parent.inherit_from(), ComputedStyle::initial());
    }
}
