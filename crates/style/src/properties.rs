// Ported from starfish-rs crates/style/src/properties.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Declaration → typed field application.

use std::collections::BTreeMap;
use std::rc::Rc;

use starfish_css::tokenizer::{Token, Tokenizer};
use starfish_css::{Component, Declaration, Rgba, Value};

use crate::computed::{
    AlignItems, AlignSelf, BorderStyle, BoxSizing, Clear, ComputedStyle, Display, FlexDirection, FlexWrap,
    Float, FontSizeKind, FontWeight, JustifyContent, Length, LineHeight, ListStyleType, Overflow, OverflowWrap, Position,
    TextAlign, TextDecorationLine, TextTransform, VerticalAlign, WhiteSpace, WordBreak,
};
use crate::effects;
use crate::grid::{self, GridStyle};
use crate::svg::{self, SvgStyle};
use crate::values::{QUIRKY_EM, Units, length, number, positive_length, positive_number};

/// Computed numbers stay within ±this. CSS leaves the supported range to the UA, and `1e999px` arrives
/// as infinity, which would become NaN in `0 * inf` here or `inf - inf` in layout. NaN itself, as in
/// `calc(0px / 0)`, is 0 (CSS Values 4, 10.9.1).
const LIMIT: f32 = 1e9;

pub(crate) fn in_range(v: f32) -> f32 {
    if v.is_nan() { 0.0 } else { v.clamp(-LIMIT, LIMIT) }
}

/// `border-width: medium`, the initial value.
pub(crate) const MEDIUM: f32 = 3.0;

/// The families of a declaration, and whether they are `monospace` alone.
pub(crate) type Families = (Rc<Vec<String>>, bool);

/// Those of `font-family` and `font` declarations by source order, `None` for an invalid one. One long
/// list can apply to every element, so it is parsed and stored once.
pub(crate) type FontFamilies = BTreeMap<usize, Option<Families>>;

/// What is known only when all declarations are applied.
#[derive(Default)]
pub(crate) struct Pending {
    /// `box-shadow` has no color of its own.
    pub shadow_is_current_color: bool,
    /// Top, right, bottom, left. `None` is currentColor.
    pub border_color: [Option<Rgba>; 4],
    /// `overflow-x` and `overflow-y`.
    pub overflow: [Overflow; 2],
}

/// Applies `inherit`, `initial` or `unset`, if that is `value` and the property `name` is supported.
// shortcut: `revert` and `revert-layer` are invalid but in `border`; that needs the values of the UA sheet.
pub(crate) fn apply_wide_keyword(
    style: &mut ComputedStyle,
    name: &str,
    value: &Value,
    parent: &ComputedStyle,
    pending: &mut Pending,
) -> bool {
    let [c] = &value.components[..] else { return false };
    if is_word(c, "inherit") {
        copy(style, parent, name, true, pending)
    } else if is_word(c, "initial") {
        // What is not there is inherited.
        let svg = Some(Rc::new(SvgStyle::initial()));
        let initial = ComputedStyle { svg, own_color: true, own_visible: true, ..ComputedStyle::initial() };
        copy(style, &initial, name, false, pending)
    } else if is_word(c, "unset") {
        unset(style, name, parent, pending)
    } else {
        false
    }
}

/// Applies `unset`, which is `inherit` or `initial`. `false` if the property is not supported.
pub(crate) fn unset(style: &mut ComputedStyle, name: &str, parent: &ComputedStyle, pending: &mut Pending) -> bool {
    copy(style, &parent.inherit_from(), name, false, pending)
}

/// The property that the logical one `name` sets, or `name` itself. Those of two sides are supported beside the
/// physical ones, and those of borders are in [`border_parts`]. Of a logical property and the physical one that sets
/// the same, the last in the cascade wins.
// shortcut: text goes from left to right and lines from top to bottom, whatever `direction` and `writing-mode` say;
// give it those of the element when style has them.
fn physical(name: &str) -> &str {
    match name {
        "inline-size" => "width",
        "block-size" => "height",
        "min-inline-size" => "min-width",
        "min-block-size" => "min-height",
        "max-inline-size" => "max-width",
        "max-block-size" => "max-height",
        "inset-inline-start" => "left",
        "inset-inline-end" => "right",
        "inset-block-start" => "top",
        "inset-block-end" => "bottom",
        "margin-inline-start" => "margin-left",
        "margin-inline-end" => "margin-right",
        "margin-block-start" => "margin-top",
        "margin-block-end" => "margin-bottom",
        "padding-inline-start" => "padding-left",
        "padding-inline-end" => "padding-right",
        "padding-block-start" => "padding-top",
        "padding-block-end" => "padding-bottom",
        // Not logical, but the old names.
        "grid-gap" => "gap",
        "grid-row-gap" => "row-gap",
        "grid-column-gap" => "column-gap",
        _ => name,
    }
}

/// Copies what the property `name` sets from `from`, which is the parent or has the initial values of all
/// properties that do not inherit. `false` if the property is not supported.
fn copy(style: &mut ComputedStyle, from: &ComputedStyle, name: &str, is_parent: bool, pending: &mut Pending) -> bool {
    if let Some((sides, part)) = border_parts(name) {
        let parent_widths =
            [from.border_top_width, from.border_right_width, from.border_bottom_width, from.border_left_width];
        for &side in sides {
            if part.is_none_or(|p| p == BorderPart::Width) {
                // Without a style the parent's width is lost, so it counts as `medium`.
                let keeps = is_parent && from.border_style[side] != BorderStyle::None;
                *border_widths(style)[side] = if keeps { parent_widths[side] } else { MEDIUM };
            }
            if part.is_none_or(|p| p == BorderPart::Style) {
                style.border_style[side] = from.border_style[side];
            }
            if part.is_none_or(|p| p == BorderPart::Color) {
                let keeps = is_parent && !from.border_is_current_color[side];
                pending.border_color[side] = keeps.then_some(from.border_color[side]);
            }
        }
        return true;
    }
    match physical(name) {
        "all" => {
            let old = std::mem::replace(style, from.clone());
            // The cascade has set these before, and `all` does not set the last two.
            (style.color, style.own_color) = (old.color, old.own_color);
            (style.font_size, style.font_size_kind) = (old.font_size, old.font_size_kind);
            (style.font_family, style.monospace) = (old.font_family, old.monospace);
            (style.custom, style.decorations) = (old.custom, old.decorations);
            // The end of the cascade makes it from `pending`.
            style.overflow = Overflow::Visible;
            for name in ["border", "overflow", "box-shadow", "visibility"].into_iter().chain(svg::INHERITED) {
                copy(style, from, name, is_parent, pending);
            }
        }
        "display" => (style.display, style.list_item) = (from.display, from.list_item),
        "box-sizing" => style.box_sizing = from.box_sizing,
        "width" => style.width = from.width,
        "height" => style.height = from.height,
        "min-width" => style.min_width = from.min_width,
        "min-height" => style.min_height = from.min_height,
        "max-width" => style.max_width = from.max_width,
        "max-height" => style.max_height = from.max_height,
        "position" => style.position = from.position,
        "float" => style.float = from.float,
        "clear" => style.clear = from.clear,
        "top" => style.top = from.top,
        "right" => style.right = from.right,
        "bottom" => style.bottom = from.bottom,
        "left" => style.left = from.left,
        "inset" => (style.top, style.right, style.bottom, style.left) = (from.top, from.right, from.bottom, from.left),
        "inset-inline" => (style.left, style.right) = (from.left, from.right),
        "inset-block" => (style.top, style.bottom) = (from.top, from.bottom),
        "flex-direction" => style.flex_direction = from.flex_direction,
        "flex-wrap" => style.flex_wrap = from.flex_wrap,
        "justify-content" => style.justify_content = from.justify_content,
        "align-items" => style.align_items = from.align_items,
        "align-self" => style.align_self = from.align_self,
        "align-content" => style.align_content = from.align_content,
        "justify-items" => style.justify_items = from.justify_items,
        "justify-self" => style.justify_self = from.justify_self,
        "place-content" => (style.align_content, style.justify_content) = (from.align_content, from.justify_content),
        "place-items" => (style.align_items, style.justify_items) = (from.align_items, from.justify_items),
        "place-self" => (style.align_self, style.justify_self) = (from.align_self, from.justify_self),
        "flex-grow" => style.flex_grow = from.flex_grow,
        "flex-shrink" => style.flex_shrink = from.flex_shrink,
        "flex-basis" => style.flex_basis = from.flex_basis,
        "flex" => {
            style.flex_grow = from.flex_grow;
            style.flex_shrink = from.flex_shrink;
            style.flex_basis = from.flex_basis;
        }
        "order" => style.order = from.order,
        name if name.starts_with("grid") => {
            return grid::copy(style, from.grid.as_deref().unwrap_or(&GridStyle::default()), name);
        }
        "row-gap" => style.row_gap = from.row_gap,
        "column-gap" => style.column_gap = from.column_gap,
        "gap" => {
            style.row_gap = from.row_gap;
            style.column_gap = from.column_gap;
        }
        "margin-top" => {
            style.margin_top = from.margin_top;
            style.quirky_margins[0] = from.quirky_margins[0];
        }
        "margin-right" => style.margin_right = from.margin_right,
        "margin-bottom" => {
            style.margin_bottom = from.margin_bottom;
            style.quirky_margins[1] = from.quirky_margins[1];
        }
        "margin-left" => style.margin_left = from.margin_left,
        "margin" => {
            style.margin_top = from.margin_top;
            style.margin_right = from.margin_right;
            style.margin_bottom = from.margin_bottom;
            style.margin_left = from.margin_left;
            style.quirky_margins = from.quirky_margins;
        }
        "margin-inline" => (style.margin_left, style.margin_right) = (from.margin_left, from.margin_right),
        "margin-block" => {
            (style.margin_top, style.margin_bottom) = (from.margin_top, from.margin_bottom);
            style.quirky_margins = from.quirky_margins;
        }
        "padding-top" => style.padding_top = from.padding_top,
        "padding-right" => style.padding_right = from.padding_right,
        "padding-bottom" => style.padding_bottom = from.padding_bottom,
        "padding-left" => style.padding_left = from.padding_left,
        "padding" => {
            style.padding_top = from.padding_top;
            style.padding_right = from.padding_right;
            style.padding_bottom = from.padding_bottom;
            style.padding_left = from.padding_left;
        }
        "padding-inline" => (style.padding_left, style.padding_right) = (from.padding_left, from.padding_right),
        "padding-block" => (style.padding_top, style.padding_bottom) = (from.padding_top, from.padding_bottom),
        "color" => (style.color, style.own_color) = (from.color, from.own_color && !is_parent),
        "background" => {
            style.background_color = from.background_color;
            style.background_is_current_color = from.background_is_current_color;
            style.background_image = from.background_image.clone();
        }
        "background-color" => {
            style.background_color = from.background_color;
            style.background_is_current_color = from.background_is_current_color;
        }
        "background-image" => style.background_image = from.background_image.clone(),
        "border-radius" => style.border_radius = from.border_radius,
        "box-shadow" => {
            style.box_shadow = from.box_shadow.clone();
            pending.shadow_is_current_color = false;
        }
        "opacity" => style.opacity = from.opacity,
        "font-size" => {
            style.font_size = from.font_size;
            style.font_size_kind = from.font_size_kind;
        }
        // The cascade has set the size and the family before.
        "font" => {
            style.italic = from.italic;
            style.font_weight = from.font_weight;
            style.line_height = from.line_height;
        }
        "font-style" => style.italic = from.italic,
        "font-weight" => style.font_weight = from.font_weight,
        "line-height" => style.line_height = from.line_height,
        "font-family" => {
            style.font_family = Rc::clone(&from.font_family);
            style.monospace = from.monospace;
        }
        "text-align" => style.text_align = from.text_align,
        "text-decoration" | "text-decoration-line" => style.text_decoration_line = from.text_decoration_line,
        "list-style-type" => style.list_style_type = from.list_style_type,
        "list-style-position" => style.list_inside = from.list_inside,
        "list-style" => (style.list_style_type, style.list_inside) = (from.list_style_type, from.list_inside),
        "visibility" => (style.visible, style.own_visible) = (from.visible, from.own_visible && !is_parent),
        "white-space" => style.white_space = from.white_space,
        "text-wrap" | "text-wrap-mode" => style.white_space = style.white_space.with_wrap(from.white_space.wraps()),
        "text-transform" => style.text_transform = from.text_transform,
        "word-break" => style.word_break = from.word_break,
        "overflow-wrap" | "word-wrap" => style.overflow_wrap = from.overflow_wrap,
        "letter-spacing" => style.letter_spacing = from.letter_spacing,
        "text-indent" => style.text_indent = from.text_indent,
        "vertical-align" => style.vertical_align = from.vertical_align,
        "z-index" => style.z_index = from.z_index,
        // If one axis of the parent is not `visible`, neither is the other, whose computed value is `auto`.
        "overflow" => pending.overflow = [from.overflow; 2],
        "overflow-x" => pending.overflow[0] = from.overflow,
        "overflow-y" => pending.overflow[1] = from.overflow,
        "table-layout" => style.table_fixed = from.table_fixed,
        "appearance" | "-webkit-appearance" => style.native = from.native,
        "border-collapse" => style.border_collapse = from.border_collapse,
        "border-spacing" => style.border_spacing = from.border_spacing,
        name if matches!(name, "transform" | "-webkit-transform") || svg::INHERITED.contains(&name) => {
            svg::copy(style, from, name, is_parent)
        }
        _ => return false,
    }
    true
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BorderPart {
    Width,
    Style,
    Color,
}

/// The sides that a border property sets, in the order of its values, and which part of them, `None` for all three.
fn border_parts(name: &str) -> Option<(&'static [usize], Option<BorderPart>)> {
    let rest = name.strip_prefix("border")?;
    // The logical ones as in `physical`. One that starts with another is before it.
    let names: [(&str, &'static [usize]); 10] = [
        ("-top", &[0]),
        ("-right", &[1]),
        ("-bottom", &[2]),
        ("-left", &[3]),
        ("-block-start", &[0]),
        ("-block-end", &[2]),
        ("-block", &[0, 2]),
        ("-inline-start", &[3]),
        ("-inline-end", &[1]),
        ("-inline", &[3, 1]),
    ];
    let named = names.iter().find_map(|(side, sides)| Some((*sides, rest.strip_prefix(*side)?)));
    let (sides, part) = named.unwrap_or((&[0, 1, 2, 3], rest));
    let part = match part {
        "" => None,
        "-width" => Some(BorderPart::Width),
        "-style" => Some(BorderPart::Style),
        "-color" => Some(BorderPart::Color),
        _ => return None,
    };
    Some((sides, part))
}

/// Top, right, bottom, left.
pub(crate) fn border_widths(style: &mut ComputedStyle) -> [&mut f32; 4] {
    [
        &mut style.border_top_width,
        &mut style.border_right_width,
        &mut style.border_bottom_width,
        &mut style.border_left_width,
    ]
}

/// Apply one declaration onto `style`. Returns whether its property took the
/// value: unknown properties and invalid values are ignored (never panics).
/// `pending` is for the end of the cascade, which handles the color, and the
/// size and the family of a font itself.
pub(crate) fn apply_declaration(
    style: &mut ComputedStyle,
    decl: &Declaration,
    units: &Units,
    pending: &mut Pending,
) -> bool {
    let comps = &decl.value.components[..];
    let any = |c: &Component| length(c, units);
    let padding = |c: &Component| positive_length(c, units);
    let size = |c: &Component| auto(c).or_else(|| padding(c));
    let margin = |c: &Component| auto(c).or_else(|| any(c));
    let max_size = |c: &Component| if is_word(c, "none") { Some(Length::Auto) } else { padding(c) };
    let gap = |c: &Component| if is_word(c, "normal") { Some(Length::Px(0.0)) } else { padding(c) };
    let quirky = |c: &Component| Some(matches!(c, Component::Dimension { unit, .. } if unit == QUIRKY_EM));

    if let Some((sides, part)) = border_parts(&decl.name) {
        return apply_border(style, comps, sides, part, units, pending);
    }
    match physical(&decl.name) {
        "display" => {
            // shortcut: that of a page is not valid; needs the markers of all elements in layout.
            let item = units.is_ua && single(comps, |c| is_word(c, "list-item").then_some(())).is_some();
            let valid = set(&mut style.display, if item { Some(Display::Block) } else { display_of(comps) });
            style.list_item = if valid { item } else { style.list_item };
            valid
        }
        "box-sizing" => set(
            &mut style.box_sizing,
            one_of(comps, &[("content-box", BoxSizing::ContentBox), ("border-box", BoxSizing::BorderBox)]),
        ),
        "width" => set(&mut style.width, single(comps, size)),
        "height" => set(&mut style.height, single(comps, size)),
        "min-width" => set(&mut style.min_width, single(comps, size)),
        "min-height" => set(&mut style.min_height, single(comps, size)),
        "max-width" => set(&mut style.max_width, single(comps, max_size)),
        "max-height" => set(&mut style.max_height, single(comps, max_size)),

        "position" => set(&mut style.position, position_of(comps)),
        "float" => set(
            &mut style.float,
            one_of(comps, &[("none", Float::None), ("left", Float::Left), ("right", Float::Right)]),
        ),
        "clear" => set(&mut style.clear, clear_of(comps)),
        "top" => set(&mut style.top, single(comps, margin)),
        "right" => set(&mut style.right, single(comps, margin)),
        "bottom" => set(&mut style.bottom, single(comps, margin)),
        "left" => set(&mut style.left, single(comps, margin)),
        "inset" => {
            let Some([t, r, b, l]) = four_sides(comps, margin) else { return false };
            (style.top, style.right, style.bottom, style.left) = (t, r, b, l);
            true
        }
        "inset-inline" => set_two([&mut style.left, &mut style.right], comps, margin),
        "inset-block" => set_two([&mut style.top, &mut style.bottom], comps, margin),
        "z-index" => set(&mut style.z_index, single(comps, z_index_of)),
        "overflow" => {
            let axes = if comps.len() <= 2 { four_sides(comps, overflow_of) } else { None };
            set(&mut pending.overflow, axes.map(|[x, y, ..]| [x, y]))
        }
        "overflow-x" => set(&mut pending.overflow[0], single(comps, overflow_of)),
        "overflow-y" => set(&mut pending.overflow[1], single(comps, overflow_of)),

        "flex-direction" => set(&mut style.flex_direction, flex_direction_of(comps)),
        // shortcut: `wrap-reverse` is ignored like an invalid value; upgrade with `FlexWrap`.
        "flex-wrap" => {
            set(&mut style.flex_wrap, one_of(comps, &[("nowrap", FlexWrap::Nowrap), ("wrap", FlexWrap::Wrap)]))
        }
        "justify-content" => set(&mut style.justify_content, justify_content_of(comps)),
        "align-items" => set(&mut style.align_items, align_items_of(comps)),
        "align-self" => set(&mut style.align_self, align_self_of(comps, align_items_of)),
        "align-content" => set(&mut style.align_content, align_content_of(comps)),
        "justify-items" => set(&mut style.justify_items, justify_items_of(comps)),
        "justify-self" => set(&mut style.justify_self, align_self_of(comps, justify_items_of)),
        "place-content" => {
            let both = place_of(comps, align_content_of, justify_content_of);
            // `baseline` alone.
            let both = both.or(align_content_of(comps).map(|a| (a, JustifyContent::FlexStart)));
            both.map(|both| (style.align_content, style.justify_content) = both).is_some()
        }
        "place-items" => {
            let both = place_of(comps, align_items_of, justify_items_of);
            both.map(|both| (style.align_items, style.justify_items) = both).is_some()
        }
        "place-self" => {
            let own = |c: &[Component]| align_self_of(c, justify_items_of);
            let both = place_of(comps, |c| align_self_of(c, align_items_of), own);
            both.map(|both| (style.align_self, style.justify_self) = both).is_some()
        }
        "flex-grow" => set(&mut style.flex_grow, single(comps, positive_number)),
        "flex-shrink" => set(&mut style.flex_shrink, single(comps, positive_number)),
        "flex-basis" => set(&mut style.flex_basis, single(comps, size)),
        "flex" => {
            let Some((grow, shrink, basis)) = flex_of(comps, size) else { return false };
            (style.flex_grow, style.flex_shrink, style.flex_basis) = (grow, shrink, basis);
            true
        }
        // `auto` is not valid here.
        "order" => set(&mut style.order, single(comps, integer_of)),
        "row-gap" => set(&mut style.row_gap, single(comps, gap)),
        "column-gap" => set(&mut style.column_gap, single(comps, gap)),
        "gap" => {
            let gaps = if comps.len() <= 2 { four_sides(comps, gap) } else { None };
            let Some([row, column, ..]) = gaps else { return false };
            (style.row_gap, style.column_gap) = (row, column);
            true
        }

        "margin-top" => {
            let taken = set(&mut style.margin_top, single(comps, margin));
            taken && set(&mut style.quirky_margins[0], single(comps, quirky))
        }
        "margin-right" => set(&mut style.margin_right, single(comps, margin)),
        "margin-bottom" => {
            let taken = set(&mut style.margin_bottom, single(comps, margin));
            taken && set(&mut style.quirky_margins[1], single(comps, quirky))
        }
        "margin-left" => set(&mut style.margin_left, single(comps, margin)),
        "margin" => {
            let Some([t, r, b, l]) = four_sides(comps, margin) else { return false };
            style.margin_top = t;
            style.margin_right = r;
            style.margin_bottom = b;
            style.margin_left = l;
            set(&mut style.quirky_margins, four_sides(comps, quirky).map(|[top, _, bottom, _]| [top, bottom]))
        }
        "margin-inline" => set_two([&mut style.margin_left, &mut style.margin_right], comps, margin),
        "margin-block" => {
            let taken = set_two([&mut style.margin_top, &mut style.margin_bottom], comps, margin);
            // The UA sheet does not have it.
            taken && set(&mut style.quirky_margins, Some([false; 2]))
        }

        "padding-top" => set(&mut style.padding_top, single(comps, padding)),
        "padding-right" => set(&mut style.padding_right, single(comps, padding)),
        "padding-bottom" => set(&mut style.padding_bottom, single(comps, padding)),
        "padding-left" => set(&mut style.padding_left, single(comps, padding)),
        "padding" => {
            let Some([t, r, b, l]) = four_sides(comps, padding) else { return false };
            style.padding_top = t;
            style.padding_right = r;
            style.padding_bottom = b;
            style.padding_left = l;
            true
        }
        "padding-inline" => set_two([&mut style.padding_left, &mut style.padding_right], comps, padding),
        "padding-block" => set_two([&mut style.padding_top, &mut style.padding_bottom], comps, padding),

        "opacity" => set(&mut style.opacity, single(comps, |c| opacity_of(c, units))),
        "visibility" => {
            let words = [("visible", true), ("hidden", false), ("collapse", false)];
            set(&mut style.visible, one_of(comps, &words)) && set(&mut style.own_visible, Some(true))
        }

        "font-style" => {
            let font_style = font_style_of(comps).filter(|(_, len)| *len == comps.len());
            set(&mut style.italic, font_style.map(|(italic, _)| italic))
        }
        "font-weight" => set(&mut style.font_weight, single(comps, font_weight_of)),
        "line-height" => set(&mut style.line_height, single(comps, |c| line_height_of(c, units))),
        "letter-spacing" => set(&mut style.letter_spacing, single(comps, |c| {
            if is_word(c, "normal") {
                return Some(0.0);
            }
            // shortcut: a percentage is invalid; it needs to be inherited as one.
            px(c, units)
        })),
        // Of the UA sheet for <th>. No other text-align is applied before it, so this is the inherited one.
        "text-align" if decl.value.raw.trim() == "-internal-center" => {
            style.text_align == TextAlign::Start && set(&mut style.text_align, Some(TextAlign::Center))
        }
        "text-align" => set(&mut style.text_align, text_align_of(comps)),
        "text-indent" => set(&mut style.text_indent, single(comps, any)),
        "text-transform" => set(&mut style.text_transform, text_transform_of(comps)),
        "white-space" => set(&mut style.white_space, white_space_of(comps)),
        name @ ("text-wrap" | "text-wrap-mode") => {
            let wraps = text_wrap_of(comps, name == "text-wrap");
            let of = style.white_space;
            set(&mut style.white_space, wraps.map(|wraps| of.with_wrap(wraps)))
        }
        "word-break" => {
            // It works like `overflow-wrap: anywhere` (CSS Text 3 §5.2).
            // shortcut: an `overflow-wrap` after it takes it away; needs a value of its own in `WordBreak`.
            if single(comps, |c| is_word(c, "break-word").then_some(())).is_some() {
                (style.word_break, style.overflow_wrap) = (WordBreak::Normal, OverflowWrap::Anywhere);
                return true;
            }
            let words =
                [("normal", WordBreak::Normal), ("break-all", WordBreak::BreakAll), ("keep-all", WordBreak::KeepAll)];
            set(&mut style.word_break, one_of(comps, &words))
        }
        "overflow-wrap" | "word-wrap" => {
            let words = [
                ("normal", OverflowWrap::Normal),
                ("break-word", OverflowWrap::BreakWord),
                ("anywhere", OverflowWrap::Anywhere),
            ];
            set(&mut style.overflow_wrap, one_of(comps, &words))
        }
        "vertical-align" => {
            let word = vertical_align_of(comps);
            set(&mut style.vertical_align, word.or_else(|| single(comps, any).map(VerticalAlign::Length)))
        }
        "text-decoration-line" => {
            let line = decoration_lines(comps).filter(|(_, len)| *len == comps.len());
            set(&mut style.text_decoration_line, line.map(|(line, _)| line))
        }
        "text-decoration" => set(&mut style.text_decoration_line, text_decoration_of(comps, units)),
        "list-style-type" => set(&mut style.list_style_type, list_style_type_of(comps)),
        "list-style-position" => set(&mut style.list_inside, one_of(comps, &[("inside", true), ("outside", false)])),
        "list-style" => {
            let kind = list_style_of(comps);
            let inside = kind.map(|_| comps.iter().any(|c| is_word(c, "inside")));
            set(&mut style.list_style_type, kind) && set(&mut style.list_inside, inside)
        }
        "table-layout" => set(&mut style.table_fixed, one_of(comps, &[("auto", false), ("fixed", true)])),
        // All other words look as `auto` does.
        "appearance" | "-webkit-appearance" => {
            set(&mut style.native, single(comps, |c| matches!(c, Component::Keyword(_)).then(|| !is_word(c, "none"))))
        }
        "border-collapse" => {
            set(&mut style.border_collapse, one_of(comps, &[("separate", false), ("collapse", true)]))
        }
        "border-spacing" => {
            let space = |c: &Component| positive_px(c, units);
            let spaces = if comps.len() <= 2 { four_sides(comps, space) } else { None };
            // One value is for both, and the first of two is across.
            set(&mut style.border_spacing, spaces.map(|[across, down, ..]| [across, down]))
        }
        name if matches!(name, "transform" | "-webkit-transform") || svg::INHERITED.contains(&name) => {
            svg::apply(style, name, &decl.value, units)
        }
        name => effects::apply(style, name, &decl.value, units, pending),
    }
}

/// Whether the property `name` takes a length without a unit in quirks mode (Quirks Mode 3.2).
pub(crate) fn takes_unitless(name: &str) -> bool {
    matches!(
        name,
        "border-spacing" | "border-width" | "border-top-width" | "border-right-width" | "border-bottom-width"
            | "border-left-width" | "bottom" | "font-size" | "height" | "left" | "letter-spacing" | "margin"
            | "margin-top" | "margin-right" | "margin-bottom" | "margin-left" | "max-height" | "max-width"
            | "min-height" | "min-width" | "padding" | "padding-top" | "padding-right" | "padding-bottom"
            | "padding-left" | "right" | "text-indent" | "top" | "vertical-align" | "width"
    )
}

/// `<length>`, without percentages.
fn px(c: &Component, units: &Units) -> Option<f32> {
    match length(c, units) {
        Some(Length::Px(px)) => Some(px),
        _ => None,
    }
}

fn positive_px(c: &Component, units: &Units) -> Option<f32> {
    match positive_length(c, units) {
        Some(Length::Px(px)) => Some(px),
        _ => None,
    }
}

/// `units` are those of the parent, whose size may be absolute, which makes a relative one absolute too.
pub(crate) fn font_size_of(c: &Component, units: &Units) -> Option<(f32, FontSizeKind)> {
    if let Some(size) = font_size_word(c, units.em) {
        return Some(size);
    }
    match positive_length(c, units)? {
        // Math with `em` in it is absolute in Chrome.
        Length::Px(px) if matches!(c, Component::Dimension { unit, .. } if ["em", "ex", "ch"].contains(&unit.as_str())) => {
            Some((px, FontSizeKind::Relative))
        }
        Length::Px(px) => Some((px, FontSizeKind::Absolute)),
        Length::Percent(percent) => Some((in_range(units.em * percent / 100.0), FontSizeKind::Relative)),
        Length::Calc { percent, px } => Some((sum_of_em(percent, px, units), FontSizeKind::Absolute)),
        Length::Auto => None,
    }
}

/// A sum with a percentage of `em`, for a property without negative values.
fn sum_of_em(percent: f32, px: f32, units: &Units) -> f32 {
    let sum = in_range(units.em * percent / 100.0 + px);
    if sum < 0.0 { 0.0 } else { sum }
}

/// The parts of a `font` declaration.
pub(crate) struct Font<'a> {
    pub italic: bool,
    pub weight: FontWeight,
    /// `None` for a system font.
    pub size: Option<&'a Component>,
    pub line_height: Option<&'a Component>,
    /// For [`font_family_of`], empty for a system font.
    pub family: &'a str,
}

/// `[<style> || <variant> || <weight> || <stretch>]? <size> [/ <line-height>]? <family>`, or a system font,
/// which has the initial values here. `None` if it is invalid up to the size: the parts after it are not read.
pub(crate) fn font_of(value: &Value) -> Option<Font<'_>> {
    let mut font = Font { italic: false, weight: FontWeight(400), size: None, line_height: None, family: "" };
    let mut rest = &value.components[..];
    let system = ["caption", "icon", "menu", "message-box", "small-caption", "status-bar"];
    if let [c] = rest && system.iter().any(|word| is_word(c, word)) {
        return Some(font);
    }
    let stretches = [
        "ultra-condensed", "extra-condensed", "condensed", "semi-condensed", "semi-expanded", "expanded",
        "extra-expanded", "ultra-expanded",
    ];
    let (mut italic, mut weight, mut variant, mut stretch, mut normals) = (false, false, false, false, 0);
    while let Some(c) = rest.first() {
        let mut len = 1;
        if is_word(c, "normal") {
            normals += 1;
            // Not to read a long value to its end for each element.
            if normals > 4 {
                return None;
            }
        } else if !italic && let Some((is_italic, n)) = font_style_of(rest) {
            (italic, font.italic, len) = (true, is_italic, n);
        } else if !weight && let Some(w) = font_weight_of(c) {
            (weight, font.weight) = (true, w);
        } else if !variant && is_word(c, "small-caps") {
            variant = true;
        } else if !stretch && stretches.iter().any(|word| is_word(c, word)) {
            stretch = true;
        } else {
            break;
        }
        rest = &rest[len..];
    }
    if normals + [italic, weight, variant, stretch].iter().filter(|known| **known).count() > 4 {
        return None;
    }
    let (size, mut after) = rest.split_first()?;
    font.size = Some(size);
    if let [slash, line, more @ ..] = after && is_slash(slash) {
        font.line_height = Some(line);
        after = more;
    }
    font.family = after_components(&value.raw, value.components.len() - after.len());
    Some(font)
}

/// What is left of a value after its first `count` components. In those a font called `Red` is a color.
fn after_components(raw: &str, count: usize) -> &str {
    let mut tokens = Tokenizer::new(raw);
    let (mut seen, mut depth) = (0, 0_usize);
    while seen < count {
        match tokens.next_token() {
            Token::Eof => break,
            Token::Whitespace => continue,
            Token::Function(_) => depth += 1,
            Token::LeftParen if depth > 0 => depth += 1,
            Token::RightParen if depth > 0 => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            seen += 1;
        }
    }
    &raw[tokens.pos()..]
}

/// Whether the `font-style` that `comps` starts with is slanted, and how many components it is.
fn font_style_of(comps: &[Component]) -> Option<(bool, usize)> {
    let slanted = one_of(comps.get(..1)?, &[("normal", false), ("italic", true), ("oblique", true)])?;
    let angle = comps.get(1).filter(|_| is_word(&comps[0], "oblique"));
    match angle {
        Some(c @ Component::Dimension { .. }) if let Some(angle) = effects::angle_of(c) => {
            (angle.abs() <= 90.0).then_some((angle != 0.0, 2))
        }
        _ => Some((slanted, 1)),
    }
}

/// The keywords of `font-size` and their sizes in Chrome, the last ones in `monospace` alone.
const FONT_SIZES: [(&str, f32, f32); 8] = [
    ("xx-small", 9.0, 9.0),
    ("x-small", 10.0, 10.0),
    ("small", 13.0, 12.0),
    ("medium", 16.0, 13.0),
    ("large", 18.0, 16.0),
    ("x-large", 24.0, 20.0),
    ("xx-large", 32.0, 26.0),
    ("xxx-large", 48.0, 39.0),
];

/// `medium` in `FONT_SIZES`.
pub(crate) const MEDIUM_FONT: u8 = 3;

fn font_size_word(c: &Component, parent: f32) -> Option<(f32, FontSizeKind)> {
    if is_word(c, "smaller") {
        return Some((in_range(parent / 1.2), FontSizeKind::Relative));
    }
    if is_word(c, "larger") {
        return Some((in_range(parent * 1.2), FontSizeKind::Relative));
    }
    let i = FONT_SIZES.iter().position(|(word, _, _)| is_word(c, word))?;
    Some((FONT_SIZES[i].1, FontSizeKind::Word(i as u8)))
}

/// Fits the size, which is still that for the family of `parent`, to the family of `style`.
pub(crate) fn fit_font_size(style: &mut ComputedStyle, parent: &ComputedStyle) {
    let ratio = 13.0 / 16.0;
    match style.font_size_kind {
        FontSizeKind::Word(i) => {
            let (_, size, monospace) = FONT_SIZES[usize::from(i)];
            style.font_size = if style.monospace { monospace } else { size };
        }
        FontSizeKind::Relative if parent.font_size_kind == FontSizeKind::Absolute => {
            style.font_size_kind = FontSizeKind::Absolute;
        }
        FontSizeKind::Relative if style.monospace && !parent.monospace => style.font_size *= ratio,
        FontSizeKind::Relative if !style.monospace && parent.monospace => {
            style.font_size = in_range(style.font_size / ratio);
        }
        _ => {}
    }
}

/// Returns whether there is a value.
pub(crate) fn set<T>(slot: &mut T, value: Option<T>) -> bool {
    let Some(v) = value else { return false };
    *slot = v;
    true
}

/// Sets a start and an end to one value or to two. Returns whether they are valid.
fn set_two(slots: [&mut Length; 2], comps: &[Component], parse: impl Fn(&Component) -> Option<Length>) -> bool {
    let values = if comps.len() <= 2 { four_sides(comps, parse) } else { None };
    let Some([start, end, ..]) = values else { return false };
    let [first, last] = slots;
    (*first, *last) = (start, end);
    true
}

// --- value helpers ---

/// The value of a property that takes a single component.
pub(crate) fn single<T>(comps: &[Component], parse: impl Fn(&Component) -> Option<T>) -> Option<T> {
    match comps {
        [c] => parse(c),
        _ => None,
    }
}

pub(crate) fn auto(c: &Component) -> Option<Length> {
    is_word(c, "auto").then_some(Length::Auto)
}

pub(crate) fn is_slash(c: &Component) -> bool {
    matches!(c, Component::Raw(text) if text == "/")
}

pub(crate) fn is_word(c: &Component, word: &str) -> bool {
    matches!(c, Component::Keyword(k) if k.eq_ignore_ascii_case(word))
}

/// The value of a property that takes a single keyword of `table`.
pub(crate) fn one_of<T: Copy>(comps: &[Component], table: &[(&str, T)]) -> Option<T> {
    single(comps, |c| table.iter().find(|(word, _)| is_word(c, word)).map(|(_, value)| *value))
}

fn border_width_of(c: &Component, units: &Units) -> Option<f32> {
    if let Component::Keyword(k) = c {
        return match k.to_ascii_lowercase().as_str() {
            "thin" => Some(1.0),
            "medium" => Some(MEDIUM),
            "thick" => Some(5.0),
            _ => None,
        };
    }
    positive_px(c, units)
}

/// `None` inside is currentColor, which is known only when all declarations are applied.
pub(crate) fn color_or_current(c: &Component) -> Option<Option<Rgba>> {
    match c {
        Component::Color(rgba) => Some(Some(*rgba)),
        _ => is_word(c, "currentcolor").then_some(None),
    }
}

fn display_of(comps: &[Component]) -> Option<Display> {
    one_of(comps, &[
        ("block", Display::Block),
        ("inline", Display::Inline),
        ("inline-block", Display::InlineBlock),
        ("flex", Display::Flex),
        ("inline-flex", Display::InlineFlex),
        ("grid", Display::Grid),
        ("inline-grid", Display::InlineGrid),
        ("none", Display::None),
        ("table", Display::Table),
        ("inline-table", Display::InlineTable),
        ("table-caption", Display::TableCaption),
        ("table-header-group", Display::TableHeaderGroup),
        ("table-row-group", Display::TableRowGroup),
        ("table-footer-group", Display::TableFooterGroup),
        ("table-row", Display::TableRow),
        ("table-cell", Display::TableCell),
        ("table-column-group", Display::TableColumnGroup),
        ("table-column", Display::TableColumn),
    ])
}

fn position_of(comps: &[Component]) -> Option<Position> {
    one_of(comps, &[
        ("static", Position::Static),
        ("relative", Position::Relative),
        ("absolute", Position::Absolute),
        ("fixed", Position::Fixed),
    ])
}

fn clear_of(comps: &[Component]) -> Option<Clear> {
    one_of(comps, &[
        ("none", Clear::None),
        ("left", Clear::Left),
        ("right", Clear::Right),
        ("both", Clear::Both),
    ])
}

fn flex_direction_of(comps: &[Component]) -> Option<FlexDirection> {
    one_of(comps, &[
        ("row", FlexDirection::Row),
        ("row-reverse", FlexDirection::RowReverse),
        ("column", FlexDirection::Column),
        ("column-reverse", FlexDirection::ColumnReverse),
    ])
}

/// `first baseline` is `baseline`.
fn without_first(comps: &[Component]) -> &[Component] {
    match comps {
        [first, line] if is_word(first, "first") && is_word(line, "baseline") => &comps[1..],
        _ => comps,
    }
}

/// The values of a `place-*` property: what is down, and across, which is the same if there is only one.
fn place_of<A, B>(
    comps: &[Component],
    down: impl Fn(&[Component]) -> Option<A>,
    across: impl Fn(&[Component]) -> Option<B>,
) -> Option<(A, B)> {
    // A value can have two words.
    let both = |at: usize| Some((down(comps.get(..at)?)?, across(comps.get(at..)?)?));
    both(1).or_else(|| both(2)).or_else(|| Some((down(comps)?, across(comps)?)))
}

fn justify_content_of(comps: &[Component]) -> Option<JustifyContent> {
    let sides = [("left", JustifyContent::FlexStart), ("right", JustifyContent::FlexEnd)];
    one_of(comps, &sides).or_else(|| distribution_of(comps))
}

/// `baseline` is `start`, as nothing else is aligned with a grid.
fn align_content_of(comps: &[Component]) -> Option<JustifyContent> {
    one_of(without_first(comps), &[("baseline", JustifyContent::FlexStart)]).or_else(|| distribution_of(comps))
}

fn distribution_of(comps: &[Component]) -> Option<JustifyContent> {
    one_of(comps, &[
        ("normal", JustifyContent::Normal),
        ("stretch", JustifyContent::Normal),
        ("flex-start", JustifyContent::FlexStart),
        ("start", JustifyContent::FlexStart),
        ("flex-end", JustifyContent::FlexEnd),
        ("end", JustifyContent::FlexEnd),
        ("center", JustifyContent::Center),
        ("space-between", JustifyContent::SpaceBetween),
        ("space-around", JustifyContent::SpaceAround),
        ("space-evenly", JustifyContent::SpaceEvenly),
    ])
}

fn justify_items_of(comps: &[Component]) -> Option<AlignItems> {
    let sides = [("left", AlignItems::FlexStart), ("right", AlignItems::FlexEnd)];
    one_of(comps, &sides).or_else(|| align_items_of(comps))
}

/// `normal` is `stretch`.
fn align_items_of(comps: &[Component]) -> Option<AlignItems> {
    one_of(without_first(comps), &[
        ("normal", AlignItems::Stretch),
        ("stretch", AlignItems::Stretch),
        ("flex-start", AlignItems::FlexStart),
        ("start", AlignItems::FlexStart),
        ("self-start", AlignItems::FlexStart),
        ("flex-end", AlignItems::FlexEnd),
        ("end", AlignItems::FlexEnd),
        ("self-end", AlignItems::FlexEnd),
        ("center", AlignItems::Center),
        ("baseline", AlignItems::Baseline),
    ])
}

/// `auto`, or what `items` takes.
fn align_self_of(comps: &[Component], items: impl Fn(&[Component]) -> Option<AlignItems>) -> Option<AlignSelf> {
    if single(comps, auto).is_some() {
        return Some(AlignSelf::Auto);
    }
    items(comps).map(|a| match a {
        AlignItems::Stretch => AlignSelf::Stretch,
        AlignItems::FlexStart => AlignSelf::FlexStart,
        AlignItems::FlexEnd => AlignSelf::FlexEnd,
        AlignItems::Center => AlignSelf::Center,
        AlignItems::Baseline => AlignSelf::Baseline,
    })
}

/// `auto` is `None`.
// shortcut: `1.0` passes, which is no integer in CSS, and above 2^24 close numbers are equal, because a
// component has an `f32`.
fn z_index_of(c: &Component) -> Option<Option<i32>> {
    if is_word(c, "auto") {
        return Some(None);
    }
    match c {
        Component::Number(n) if n.fract() == 0.0 || n.is_infinite() => Some(Some(*n as i32)),
        // To the nearest, and a half up.
        Component::Function { .. } => number(c).map(|n: f32| Some((n + 0.5).floor() as i32)),
        _ => None,
    }
}

pub(crate) fn integer_of(c: &Component) -> Option<i32> {
    z_index_of(c).flatten()
}

/// `scroll`, `auto` and `clip` cut off like `hidden`.
fn overflow_of(c: &Component) -> Option<Overflow> {
    if is_word(c, "visible") {
        return Some(Overflow::Visible);
    }
    let cuts = ["hidden", "scroll", "auto", "clip", "overlay"].iter().any(|word| is_word(c, word));
    cuts.then_some(Overflow::Hidden)
}

fn vertical_align_of(comps: &[Component]) -> Option<VerticalAlign> {
    one_of(comps, &[
        ("baseline", VerticalAlign::Baseline),
        ("sub", VerticalAlign::Sub),
        ("super", VerticalAlign::Super),
        ("text-top", VerticalAlign::TextTop),
        ("text-bottom", VerticalAlign::TextBottom),
        ("middle", VerticalAlign::Middle),
        ("top", VerticalAlign::Top),
        ("bottom", VerticalAlign::Bottom),
    ])
}

fn text_transform_of(comps: &[Component]) -> Option<TextTransform> {
    one_of(comps, &[
        ("none", TextTransform::None),
        ("uppercase", TextTransform::Uppercase),
        ("lowercase", TextTransform::Lowercase),
        ("capitalize", TextTransform::Capitalize),
    ])
}

fn white_space_of(comps: &[Component]) -> Option<WhiteSpace> {
    one_of(comps, &[
        ("normal", WhiteSpace::Normal),
        ("nowrap", WhiteSpace::Nowrap),
        ("pre", WhiteSpace::Pre),
        ("pre-wrap", WhiteSpace::PreWrap),
        ("pre-line", WhiteSpace::PreLine),
        // shortcut: its spaces hang at the end of a line, and do not wrap; needs a value in `WhiteSpace`.
        ("break-spaces", WhiteSpace::PreWrap),
    ])
}

/// Whether lines wrap with `text-wrap`, or with `text-wrap-mode` if that has no `styles`.
// shortcut: all styles break lines as `auto` does; needs a value in `ComputedStyle` and the breaks of `balance`.
fn text_wrap_of(comps: &[Component], styles: bool) -> Option<bool> {
    let mode = |c: &Component| if is_word(c, "nowrap") { Some(false) } else { is_word(c, "wrap").then_some(true) };
    let is_style = |c: &Component| styles && ["auto", "balance", "pretty", "stable"].iter().any(|word| is_word(c, word));
    match comps {
        [c] if is_style(c) => Some(true),
        [c] => mode(c),
        [c, style] | [style, c] if is_style(style) => mode(c),
        _ => None,
    }
}

/// `flex: none | initial | [<grow> <shrink>? || <basis>]` as (grow, shrink, basis).
fn flex_of(comps: &[Component], basis: impl Fn(&Component) -> Option<Length>) -> Option<(f32, f32, Length)> {
    let words = [("none", (0.0, 0.0, Length::Auto)), ("initial", (0.0, 1.0, Length::Auto))];
    if let Some(all) = one_of(comps, &words) {
        return Some(all);
    }
    let (factors, basis) = match comps {
        // From a `var()`.
        [] => return None,
        [b, factors @ ..] if positive_number(b).is_none() => (factors, basis(b)?),
        // After two factors even a 0 is the basis.
        [factors @ .., b] if factors.len() == 2 || positive_number(b).is_none() => (factors, basis(b)?),
        // Left out it is 0, and a percentage as in Chrome, so that it is `content` in a column without a height.
        _ => (comps, Length::Percent(0.0)),
    };
    match factors {
        [] => Some((1.0, 1.0, basis)),
        [grow] => Some((positive_number(grow)?, 1.0, basis)),
        [grow, shrink] => Some((positive_number(grow)?, positive_number(shrink)?, basis)),
        _ => None,
    }
}

pub(crate) fn opacity_of(c: &Component, units: &Units) -> Option<f32> {
    let opacity = match (number(c), length(c, units)) {
        (Some(n), _) => n,
        (_, Some(Length::Percent(percent))) => percent / 100.0,
        _ => return None,
    };
    Some(opacity.clamp(0.0, 1.0))
}

/// The lines that `comps` starts with, and how many components they are.
fn decoration_lines(comps: &[Component]) -> Option<(TextDecorationLine, usize)> {
    if comps.first().is_some_and(|c| is_word(c, "none")) {
        return Some((TextDecorationLine::NONE, 1));
    }
    let table = [
        ("underline", TextDecorationLine::UNDERLINE),
        ("overline", TextDecorationLine::OVERLINE),
        ("line-through", TextDecorationLine::LINE_THROUGH),
    ];
    let mut lines = TextDecorationLine::NONE;
    let mut len = 0;
    for c in comps {
        match one_of(std::slice::from_ref(c), &table) {
            Some(line) if !lines.contains(line) => lines.insert(line),
            _ => break,
        }
        len += 1;
    }
    (len > 0).then_some((lines, len))
}

/// `text-decoration: <line> || <style> || <color> || <thickness>`. Without a line there is none.
// shortcut: all but the line is checked and then ignored; upgrade when `Decoration` has the rest.
fn text_decoration_of(comps: &[Component], units: &Units) -> Option<TextDecorationLine> {
    let mut lines = None;
    let (mut style, mut color, mut thickness) = (false, false, false);
    let mut rest = comps;
    while let Some(c) = rest.first() {
        let mut len = 1;
        if lines.is_none() && let Some((l, n)) = decoration_lines(rest) {
            (lines, len) = (Some(l), n);
        } else if !style && is_decoration_style(c) {
            style = true;
        } else if !color && border_color_of(c).is_some() {
            color = true;
        } else if !thickness && is_thickness(c, units) {
            thickness = true;
        } else if !is_substitution(c) {
            return None;
        }
        rest = &rest[len..];
    }
    Some(lines.unwrap_or(TextDecorationLine::NONE))
}

fn is_decoration_style(c: &Component) -> bool {
    ["solid", "double", "dotted", "dashed", "wavy"].iter().any(|word| is_word(c, word))
}

fn is_thickness(c: &Component, units: &Units) -> bool {
    is_word(c, "auto") || is_word(c, "from-font") || length(c, units).is_some() || math_width(c).is_some()
}

fn list_style_type_of(comps: &[Component]) -> Option<ListStyleType> {
    one_of(comps, &[
        ("disc", ListStyleType::Disc),
        ("circle", ListStyleType::Circle),
        ("square", ListStyleType::Square),
        ("decimal", ListStyleType::Decimal),
        ("disclosure-closed", ListStyleType::Disclosure),
        ("none", ListStyleType::None),
    ])
}

/// The type in `list-style: <type> || <position> || <image>`. A `none` is for the type or the image,
/// whichever is not there.
// shortcut: an image is ignored; upgrade when `ComputedStyle` has it.
fn list_style_of(comps: &[Component]) -> Option<ListStyleType> {
    let mut kind = None;
    let (mut position, mut image, mut nones) = (false, false, 0);
    for c in comps {
        if is_word(c, "none") {
            nones += 1;
        } else if kind.is_none() && let Some(t) = list_style_type_of(std::slice::from_ref(c)) {
            kind = Some(t);
        } else if !position && (is_word(c, "inside") || is_word(c, "outside")) {
            position = true;
        } else if !image && matches!(c, Component::Function { name, .. } if name == "url") {
            image = true;
        } else {
            return None;
        }
    }
    if nones > usize::from(kind.is_none()) + usize::from(!image) {
        return None;
    }
    Some(kind.unwrap_or(if nones > 0 { ListStyleType::None } else { ListStyleType::Disc }))
}

fn line_style(c: &Component) -> Option<BorderStyle> {
    match c {
        Component::Keyword(k) => match k.to_ascii_lowercase().as_str() {
            "none" | "hidden" => Some(BorderStyle::None),
            "solid" | "dashed" | "dotted" | "double" | "groove" | "ridge" | "inset" | "outset" => {
                Some(BorderStyle::Solid)
            }
            _ => None,
        },
        _ => None,
    }
}

// shortcut: `bolder` and `lighter` do not look at the parent's weight; there are two weights to draw.
fn font_weight_of(c: &Component) -> Option<FontWeight> {
    let words = [("normal", 400), ("bold", 700), ("bolder", 700), ("lighter", 400)];
    if let Some((_, weight)) = words.iter().find(|(word, _)| is_word(c, word)) {
        return Some(FontWeight(*weight));
    }
    let n = match c {
        Component::Function { .. } => number(c)?.clamp(1.0, 1000.0),
        _ => number(c).filter(|n| (1.0..=1000.0).contains(n))?,
    };
    Some(FontWeight(n as u16))
}

/// A percentage becomes a length here, so that children inherit the length.
pub(crate) fn line_height_of(c: &Component, units: &Units) -> Option<LineHeight> {
    if is_word(c, "normal") {
        return Some(LineHeight::Normal);
    }
    if let Some(n) = positive_number(c) {
        return Some(LineHeight::Number(n));
    }
    match positive_length(c, units)? {
        Length::Px(px) => Some(LineHeight::Px(px)),
        Length::Percent(percent) => Some(LineHeight::Px(in_range(units.em * percent / 100.0))),
        Length::Calc { percent, px } => Some(LineHeight::Px(sum_of_em(percent, px, units))),
        Length::Auto => None,
    }
}

fn text_align_of(comps: &[Component]) -> Option<TextAlign> {
    one_of(comps, &[
        // Text goes from left to right.
        ("start", TextAlign::Start),
        ("left", TextAlign::Left),
        ("end", TextAlign::Right),
        ("right", TextAlign::Right),
        ("center", TextAlign::Center),
        ("justify", TextAlign::Justify),
        ("-webkit-left", TextAlign::LeftBlocks),
        ("-webkit-right", TextAlign::RightBlocks),
        ("-webkit-center", TextAlign::CenterBlocks),
    ])
}

/// A comma list of strings and of names written as words. Read from the source
/// text, because in the components a word such as `Red` is a color. A word that CSS reserves is no name.
pub(crate) fn font_family_of(raw: &str) -> Option<Families> {
    let mut tokens = Tokenizer::new(raw);
    let mut out = Vec::new();
    let mut name = String::new();
    let mut quoted = false;
    loop {
        match tokens.next_token() {
            Token::Whitespace => {}
            Token::Str(s) if name.is_empty() && !quoted => {
                name = s;
                quoted = true;
            }
            Token::Ident(word) if !quoted => {
                if !name.is_empty() {
                    // Only a comma can follow these. The other generic names of Chrome can start another name.
                    let generic = ["serif", "sans-serif", "cursive", "fantasy", "monospace", "system-ui", "math", "-webkit-body"];
                    if generic.iter().any(|g| name.eq_ignore_ascii_case(g)) {
                        return None;
                    }
                    name.push(' ');
                }
                name.push_str(&word);
            }
            end @ (Token::Comma | Token::Eof) if quoted || !name.is_empty() => {
                let reserved = ["inherit", "initial", "unset", "revert", "revert-layer", "default"];
                if !quoted && reserved.iter().any(|word| name.eq_ignore_ascii_case(word)) {
                    return None;
                }
                let monospace = !quoted && out.is_empty() && name.eq_ignore_ascii_case("monospace");
                out.push(std::mem::take(&mut name));
                quoted = false;
                if end == Token::Eof {
                    return Some((Rc::new(out), monospace));
                }
            }
            _ => return None,
        }
    }
}

// --- shorthands ---

/// 1–4 values → [top, right, bottom, left]. If one is invalid, all are.
pub(crate) fn four_sides<T: Copy>(comps: &[Component], parse: impl Fn(&Component) -> Option<T>) -> Option<[T; 4]> {
    // Each element reads the value again, so a long one is not read to its end.
    if comps.len() > 4 {
        return None;
    }
    let mut vals = Vec::with_capacity(4);
    for c in comps {
        vals.push(parse(c)?);
    }
    match vals[..] {
        [a] => Some([a, a, a, a]),
        [v, h] => Some([v, h, v, h]),
        [t, h, b] => Some([t, h, b, h]),
        [t, r, b, l] => Some([t, r, b, l]),
        _ => None,
    }
}

/// The system colors of CSS Color 4 and its deprecated ones.
// shortcut: only the words, so these draw in currentColor; upgrade when starfish_css knows their values.
const SYSTEM_COLORS: &[&str] = &[
    "accentcolor", "accentcolortext", "activetext", "buttonborder", "buttonface", "buttontext",
    "canvas", "canvastext", "field", "fieldtext", "graytext", "highlight", "highlighttext", "linktext",
    "mark", "marktext", "selecteditem", "selecteditemtext", "visitedtext",
    // Deprecated ones.
    "activeborder", "activecaption", "appworkspace", "background", "buttonhighlight", "buttonshadow",
    "captiontext", "inactiveborder", "inactivecaption", "inactivecaptiontext", "infobackground",
    "infotext", "menu", "menutext", "scrollbar", "threeddarkshadow", "threedface", "threedhighlight",
    "threedlightshadow", "threedshadow", "window", "windowframe", "windowtext",
];

/// The color of a border or of another line, `None` for currentColor.
// shortcut: a color function starfish_css can't compute draws in currentColor, and its arguments are
// not checked, so `lab(x)` passes; drop each one that starfish_css learns.
pub(crate) fn border_color_of(c: &Component) -> Option<Option<Rgba>> {
    match c {
        Component::Color(rgba) => Some(Some(*rgba)),
        Component::Function { name, raw_args } => {
            let relative = raw_args.to_ascii_lowercase().starts_with("from ");
            let known = match name.as_str() {
                // Without these, starfish_css would have read a valid one.
                "rgb" | "rgba" | "hsl" | "hsla" => raw_args.contains('(') || relative,
                "alpha" => relative,
                "hwb" | "lab" | "lch" | "oklab" | "oklch" | "color" | "color-mix"
                | "light-dark" | "contrast-color" => true,
                _ => false,
            };
            known.then_some(None)
        }
        Component::Keyword(k) => {
            let word = k.to_ascii_lowercase();
            (word == "currentcolor" || SYSTEM_COLORS.contains(&word.as_str())).then_some(None)
        }
        _ => None,
    }
}

/// A math function that is not computed and may be a length, which counts as `medium`.
// shortcut: without a letter there is no unit, as in `calc(1%)`, but no other type error is found.
fn math_width(c: &Component) -> Option<f32> {
    let Component::Function { raw_args, .. } = c else {
        return None;
    };
    (is_math(c) && raw_args.contains(|c: char| c.is_ascii_alphabetic())).then_some(MEDIUM)
}

/// A math function whose value is not computed.
pub(crate) fn is_math(c: &Component) -> bool {
    let math = ["round", "mod", "rem", "abs", "hypot", "random"];
    matches!(c, Component::Function { name, .. } if math.contains(&name.as_str()))
}

/// Whether anything can take the place of `c`, so that it makes no declaration invalid.
fn is_substitution(c: &Component) -> bool {
    let Component::Function { name, raw_args } = c else {
        return false;
    };
    match name.as_str() {
        "attr" | "if" => !raw_args.is_empty(),
        // A function of the page's own.
        _ => name.starts_with("--") && name.len() > 2,
    }
}

/// `sides` and `part` are those of [`border_parts`]. A value for more than one side may be one for each.
fn apply_border(
    style: &mut ComputedStyle,
    comps: &[Component],
    sides: &[usize],
    part: Option<BorderPart>,
    units: &Units,
    pending: &mut Pending,
) -> bool {
    if part.is_some() && comps.len() > sides.len() {
        return false;
    }
    let (widths, lines, colors) = match part {
        Some(BorderPart::Width) => (four_sides(comps, |c| border_width_of(c, units)), None, None),
        Some(BorderPart::Style) => (None, four_sides(comps, line_style), None),
        Some(BorderPart::Color) => (None, None, four_sides(comps, color_or_current)),
        None => {
            let Some((width, line, color)) = border_shorthand(comps, units) else { return false };
            (Some([width; 4]), Some([line; 4]), Some([color; 4]))
        }
    };
    for (i, &side) in sides.iter().enumerate() {
        if let Some(widths) = widths {
            *border_widths(style)[side] = widths[i];
        }
        if let Some(lines) = lines {
            style.border_style[side] = lines[i];
        }
        if let Some(colors) = colors {
            pending.border_color[side] = colors[i];
        }
    }
    widths.is_some() || lines.is_some() || colors.is_some()
}

/// `<width> || <style> || <color>` in any order. An omitted part has its initial value.
fn border_shorthand(comps: &[Component], units: &Units) -> Option<(f32, BorderStyle, Option<Rgba>)> {
    if comps.is_empty() || comps.len() > 3 {
        return None;
    }
    // shortcut: these go back to the UA sheet, whose <hr> has a border; they are the initial value here.
    let reset = matches!(comps, [Component::Keyword(k)]
        if matches!(k.to_ascii_lowercase().as_str(), "revert" | "revert-layer"));
    let (mut width, mut line, mut color) = (None, None, None);
    for c in if reset { &[] } else { comps } {
        if width.is_none() && let Some(w) = border_width_of(c, units).or_else(|| math_width(c)) {
            width = Some(w);
        } else if line.is_none() && let Some(s) = line_style(c) {
            line = Some(s);
        } else if color.is_none() && let Some(rgba) = border_color_of(c) {
            color = Some(rgba);
        } else if !is_substitution(c) {
            return None;
        }
    }
    Some((width.unwrap_or(MEDIUM), line.unwrap_or(BorderStyle::None), color.flatten()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_function_is_one_component() {
        for (raw, count, rest) in [
            ("f(1 2) a", 1, " a"), ("f((1) 2) 3 a", 2, " a"), ("f(g(1) 2) 3 a", 2, " a"), ("1 f(2)/3 a", 4, " a"),
            ("f(1", 1, ""), ("1", 2, ""),
        ] {
            assert_eq!(after_components(raw, count), rest, "{raw}");
        }
    }
}
