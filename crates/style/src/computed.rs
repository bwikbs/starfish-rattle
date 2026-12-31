// Ported from starfish-rs crates/style/src/computed.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! `ComputedStyle` and its typed value enums.

use std::rc::Rc;

pub use starfish_css::Rgba;

use crate::grid::GridStyle;
use crate::properties::MEDIUM_FONT;
use crate::svg::SvgStyle;
use crate::vars::CustomProps;

/// Computed length for box-model sizing/spacing. `em`/`rem` are resolved to
/// `Px` at compute time, so only these variants survive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Length {
    Px(f32),
    /// `50%` → `Percent(50.0)`; resolved against the containing block by layout.
    Percent(f32),
    Auto,
    /// The sum of `percent` % and `px`. With only one of them it is a `Px` or a `Percent`.
    Calc { percent: f32, px: f32 },
}

impl Length {
    /// Whether it needs something to be a percentage of: `Percent` or `Calc`.
    pub fn has_percent(self) -> bool {
        matches!(self, Length::Percent(_) | Length::Calc { .. })
    }
}

/// As specified: layout makes a float or an absolutely positioned box a block (CSS 2.1 §9.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Block,
    Inline,
    InlineBlock,
    Flex,
    InlineFlex,
    Grid,
    InlineGrid,
    None,
    Table,
    InlineTable,
    TableCaption,
    TableHeaderGroup,
    TableRowGroup,
    TableFooterGroup,
    TableRow,
    TableCell,
    TableColumnGroup,
    TableColumn,
}

impl Display {
    /// Whether the children are the items of a flex container or a grid.
    pub fn holds_items(self) -> bool {
        matches!(self, Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid)
    }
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
    /// And `stretch`: `FlexStart` in a flex container.
    Normal,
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
    /// The triangle of a `<summary>`.
    Disclosure,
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

/// The `Blocks` are of `<center>` and `align`, `-webkit-center` and so on in Chrome: text goes where it
/// does with the others, and so do blocks that leave room and have no `auto` margin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    /// The initial value: as `Left`, but a `<th>` in it is centered.
    Start,
    Left,
    Right,
    Center,
    Justify,
    LeftBlocks,
    RightBlocks,
    CenterBlocks,
}

impl TextAlign {
    pub(crate) fn moves_blocks(self) -> bool {
        matches!(self, TextAlign::LeftBlocks | TextAlign::RightBlocks | TextAlign::CenterBlocks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhiteSpace {
    Normal,
    Nowrap,
    Pre,
    PreWrap,
    PreLine,
    /// `pre-line` with `text-wrap: nowrap`, which no word of `white-space` has.
    PreLineNowrap,
}

impl WhiteSpace {
    pub fn keeps_spaces(self) -> bool {
        matches!(self, WhiteSpace::Pre | WhiteSpace::PreWrap)
    }

    pub fn keeps_newlines(self) -> bool {
        matches!(self, WhiteSpace::Pre | WhiteSpace::PreWrap | WhiteSpace::PreLine | WhiteSpace::PreLineNowrap)
    }

    pub fn wraps(self) -> bool {
        !matches!(self, WhiteSpace::Nowrap | WhiteSpace::Pre | WhiteSpace::PreLineNowrap)
    }

    /// With `text-wrap-mode`, which is the half of `white-space` that says whether lines wrap.
    pub(crate) fn with_wrap(self, wraps: bool) -> WhiteSpace {
        match (self, wraps) {
            (WhiteSpace::Normal | WhiteSpace::Nowrap, true) => WhiteSpace::Normal,
            (WhiteSpace::Normal | WhiteSpace::Nowrap, false) => WhiteSpace::Nowrap,
            (WhiteSpace::Pre | WhiteSpace::PreWrap, true) => WhiteSpace::PreWrap,
            (WhiteSpace::Pre | WhiteSpace::PreWrap, false) => WhiteSpace::Pre,
            (WhiteSpace::PreLine | WhiteSpace::PreLineNowrap, true) => WhiteSpace::PreLine,
            (WhiteSpace::PreLine | WhiteSpace::PreLineNowrap, false) => WhiteSpace::PreLineNowrap,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextTransform {
    None,
    Uppercase,
    Lowercase,
    Capitalize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordBreak {
    Normal,
    BreakAll,
    KeepAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverflowWrap {
    Normal,
    BreakWord,
    Anywhere,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VerticalAlign {
    Baseline,
    Sub,
    Super,
    TextTop,
    TextBottom,
    Middle,
    Top,
    Bottom,
    Length(Length),
}

/// `Hidden` is all that is not `visible`, in either axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Overflow {
    #[default]
    Visible,
    Hidden,
}

/// What layout must know of a form control. Each has a formatting context of its own, and each but a `Fieldset` is no
/// wider than its content where a block fills its container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    None,
    /// Its content is in the middle of its height.
    Button,
    /// A field of one line, a <select> or a box to check. As `Button`, and with a width in percent it can be as narrow
    /// as the box around it needs.
    Field,
    /// A <textarea> or a list. As `Field`, but the content is at the top.
    Area,
    Fieldset,
    /// That of a `Fieldset`.
    Legend,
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
    /// Whether `display` is `list-item`, which is a block here, and `::marker` leaves the marker. Only the UA
    /// sheet can say it, for `<summary>`.
    pub list_item: bool,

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
    // shortcut: only a grid reads these three; let `flex.rs` do so when a page needs `align-content`.
    pub align_content: JustifyContent,
    pub justify_items: AlignItems,
    pub justify_self: AlignSelf,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub flex_basis: Length,
    pub order: i32,
    /// `None` has the initial values.
    pub grid: Option<Rc<GridStyle>>,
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

    // border (TRBL)
    pub border_top_width: f32,
    pub border_right_width: f32,
    pub border_bottom_width: f32,
    pub border_left_width: f32,
    pub border_style: [BorderStyle; 4],
    pub border_color: [Rgba; 4],
    /// For a child that inherits the color, as for the background.
    pub border_is_current_color: [bool; 4],

    // color / background
    pub color: Rgba,
    /// Whether the element itself says its `color`. If not, a copy that a `<use>` shows inherits another one.
    pub own_color: bool,
    pub background_color: Rgba,
    /// For a child that inherits the background, which is then in the color of the child.
    pub background_is_current_color: bool,
    pub background_image: Option<Rc<LinearGradient>>,

    // effects
    /// TL, TR, BR, BL.
    pub border_radius: [Length; 4],
    pub box_shadow: Option<Rc<BoxShadow>>,
    pub opacity: f32,

    // text / font
    pub font_size: f32,
    pub font_size_kind: FontSizeKind,
    /// `font-family` is `monospace` and nothing else.
    pub monospace: bool,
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
    /// `list-style-position: inside`.
    // shortcut: only the triangle of a `<summary>` heeds it; the other markers are outside whatever it says.
    pub list_inside: bool,
    /// `oblique` too.
    pub italic: bool,
    /// Not with `collapse` either.
    pub visible: bool,
    /// Whether the element itself says its `visibility`, as with `own_color`.
    pub own_visible: bool,
    pub white_space: WhiteSpace,
    pub text_transform: TextTransform,
    pub word_break: WordBreak,
    pub overflow_wrap: OverflowWrap,
    /// In px, 0 is `normal`.
    pub letter_spacing: f32,
    pub text_indent: Length,
    pub border_collapse: bool,
    /// Across and down.
    pub border_spacing: [f32; 2],
    pub custom: Option<Rc<CustomProps>>,
    /// What the element itself declares of the properties of SVG, and of `transform`. Not inherited: who draws does
    /// that.
    pub svg: Option<Rc<SvgStyle>>,

    // the rest, not inherited
    pub vertical_align: VerticalAlign,
    /// `None` is `auto`.
    pub z_index: Option<i32>,
    pub overflow: Overflow,
    pub table_fixed: bool,
    /// `appearance` is not `none`: a control can have the look of the system.
    pub native: bool,
    /// Only set in `style_page`.
    pub control: Control,
    /// Whether the top and the bottom margin are ones of the UA sheet that quirks mode ignores at the top of
    /// `<body>` and at the ends of cells.
    pub quirky_margins: [bool; 2],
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

/// Where a font size is from. Text in `monospace` alone is smaller unless the page gives a size in px, so
/// the size changes with the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontSizeKind {
    /// Holds for every family.
    Absolute,
    /// A part of a size that is not absolute.
    Relative,
    /// The keyword of this index in `FONT_SIZES`.
    Word(u8),
}

impl ComputedStyle {
    /// The all-initial style. Doubles as the synthetic parent of the root.
    pub fn initial() -> ComputedStyle {
        ComputedStyle {
            display: Display::Inline,
            list_item: false,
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
            justify_content: JustifyContent::Normal,
            align_items: AlignItems::Stretch,
            align_self: AlignSelf::Auto,
            align_content: JustifyContent::Normal,
            justify_items: AlignItems::Stretch,
            justify_self: AlignSelf::Auto,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: Length::Auto,
            order: 0,
            grid: None,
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
            border_style: [BorderStyle::None; 4],
            border_color: [BLACK; 4], // currentColor = initial color
            border_is_current_color: [true; 4],
            color: BLACK,
            own_color: false,
            background_color: TRANSPARENT,
            background_is_current_color: false,
            background_image: None,
            border_radius: [Length::Px(0.0); 4],
            box_shadow: None,
            opacity: 1.0,
            font_size: 16.0,
            font_size_kind: FontSizeKind::Word(MEDIUM_FONT),
            monospace: false,
            font_weight: FontWeight(400),
            line_height: LineHeight::Normal,
            text_align: TextAlign::Start,
            font_family: Rc::new(Vec::new()),
            text_decoration_line: TextDecorationLine::NONE,
            decorations: None,
            list_style_type: ListStyleType::Disc,
            list_inside: false,
            italic: false,
            visible: true,
            own_visible: false,
            white_space: WhiteSpace::Normal,
            text_transform: TextTransform::None,
            word_break: WordBreak::Normal,
            overflow_wrap: OverflowWrap::Normal,
            letter_spacing: 0.0,
            text_indent: Length::Px(0.0),
            border_collapse: false,
            border_spacing: [0.0; 2],
            custom: None,
            svg: None,
            vertical_align: VerticalAlign::Baseline,
            z_index: None,
            overflow: Overflow::Visible,
            table_fixed: false,
            native: false,
            control: Control::None,
            quirky_margins: [false; 2],
        }
    }

    /// `Some` for any `transform` but `none`: how far its translations move the box, up to what turns or scales it.
    pub fn translate(&self) -> Option<[Length; 2]> {
        self.svg.as_deref()?.translate
    }

    /// Produce a fresh child style: inherited properties copied from `self`,
    /// everything else reset to initial. The cascade then overwrites onto this.
    /// `decorations` propagate, which the cascade stops where they must not.
    pub(crate) fn inherit_from(&self) -> ComputedStyle {
        let mut child = ComputedStyle::initial();
        child.color = self.color;
        child.font_size = self.font_size;
        child.font_size_kind = self.font_size_kind;
        child.monospace = self.monospace;
        child.font_weight = self.font_weight;
        child.line_height = self.line_height;
        child.text_align = self.text_align;
        child.font_family = Rc::clone(&self.font_family);
        child.list_style_type = self.list_style_type;
        child.list_inside = self.list_inside;
        child.decorations = self.decorations.clone();
        child.italic = self.italic;
        child.visible = self.visible;
        child.white_space = self.white_space;
        child.text_transform = self.text_transform;
        child.word_break = self.word_break;
        child.overflow_wrap = self.overflow_wrap;
        child.letter_spacing = self.letter_spacing;
        child.text_indent = self.text_indent;
        child.border_collapse = self.border_collapse;
        child.border_spacing = self.border_spacing;
        child.custom = self.custom.clone();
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
            list_item: false,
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
            justify_content: JustifyContent::Normal,
            align_items: AlignItems::Stretch,
            align_self: AlignSelf::Auto,
            align_content: JustifyContent::Normal,
            justify_items: AlignItems::Stretch,
            justify_self: AlignSelf::Auto,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: Length::Auto,
            order: 0,
            grid: None,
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
            border_style: [BorderStyle::None; 4],
            border_color: [Rgba { r: 0, g: 0, b: 0, a: 255 }; 4],
            border_is_current_color: [true; 4],
            color: Rgba { r: 0, g: 0, b: 0, a: 255 },
            own_color: false,
            background_color: Rgba { r: 0, g: 0, b: 0, a: 0 },
            background_is_current_color: false,
            background_image: None,
            border_radius: [zero; 4],
            box_shadow: None,
            opacity: 1.0,
            font_size: 16.0,
            font_size_kind: FontSizeKind::Word(MEDIUM_FONT),
            monospace: false,
            font_weight: FontWeight(400),
            line_height: LineHeight::Normal,
            text_align: TextAlign::Start,
            font_family: Rc::new(Vec::new()),
            text_decoration_line: TextDecorationLine::NONE,
            decorations: None,
            list_style_type: ListStyleType::Disc,
            list_inside: false,
            italic: false,
            visible: true,
            own_visible: false,
            white_space: WhiteSpace::Normal,
            text_transform: TextTransform::None,
            word_break: WordBreak::Normal,
            overflow_wrap: OverflowWrap::Normal,
            letter_spacing: 0.0,
            text_indent: Length::Px(0.0),
            border_collapse: false,
            border_spacing: [0.0; 2],
            custom: None,
            svg: None,
            vertical_align: VerticalAlign::Baseline,
            z_index: None,
            overflow: Overflow::Visible,
            table_fixed: false,
            native: false,
            control: Control::None,
            quirky_margins: [false; 2],
        };
        assert_eq!(ComputedStyle::initial(), want);
    }

    /// Those of M2B, of which the parser reads none yet.
    #[test]
    fn what_a_child_has_of_the_new_fields() {
        let mut parent = ComputedStyle::initial();
        let (length, custom) = (Length::Calc { percent: 1.0, px: 2.0 }, CustomProps { own: Vec::new(), around: None });
        parent.italic = true;
        parent.visible = false;
        parent.white_space = WhiteSpace::Pre;
        parent.text_transform = TextTransform::Uppercase;
        parent.word_break = WordBreak::KeepAll;
        parent.overflow_wrap = OverflowWrap::Anywhere;
        parent.letter_spacing = 1.0;
        parent.text_indent = length;
        parent.border_collapse = true;
        parent.border_spacing = [1.0, 2.0];
        parent.custom = Some(Rc::new(custom));
        let want = parent.clone();
        parent.vertical_align = VerticalAlign::Length(length);
        parent.z_index = Some(1);
        parent.order = 1;
        parent.overflow = Overflow::Hidden;
        parent.table_fixed = true;
        parent.native = true;
        parent.control = Control::Button;
        parent.svg = Some(Rc::new(SvgStyle::initial()));
        assert_eq!(parent.inherit_from(), want);
    }

    #[test]
    fn white_space_words() {
        use WhiteSpace::*;
        let of = |w: WhiteSpace| (w.keeps_spaces(), w.keeps_newlines(), w.wraps());
        assert_eq!([Normal, Nowrap, Pre, PreWrap, PreLine, PreLineNowrap].map(of), [
            (false, false, true),
            (false, false, false),
            (true, true, false),
            (true, true, true),
            (false, true, true),
            (false, true, false),
        ]);
    }

    /// The rest is in `exactly_the_inherited_properties_inherit`.
    #[test]
    fn effects_are_not_inherited() {
        let mut parent = ComputedStyle::initial();
        let stops = vec![GradientStop { color: BLACK, pos: None }; 2];
        parent.background_image = Some(Rc::new(LinearGradient { line: GradientLine::Angle(0.0), stops }));
        parent.border_radius = [Length::Px(1.0); 4];
        parent.box_shadow = Some(Rc::new(BoxShadow { offset_x: 1.0, offset_y: 1.0, blur: 1.0, spread: 1.0, color: BLACK }));
        assert_eq!(parent.inherit_from(), ComputedStyle::initial());
    }
}
