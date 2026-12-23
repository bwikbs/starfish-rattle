// Ported from starfish-rs crates/style/src/properties.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Declaration → typed field application.

use std::collections::BTreeMap;
use std::rc::Rc;

use starfish_css::tokenizer::{Token, Tokenizer};
use starfish_css::{Component, Declaration, Rgba};

use crate::computed::{
    AlignItems, AlignSelf, BorderStyle, BoxSizing, Clear, ComputedStyle, Display, FlexDirection, FlexWrap,
    Float, FontWeight, JustifyContent, Length, LineHeight, ListStyleType, Position, TextAlign,
    TextDecorationLine,
};
use crate::effects::{self, Pending};

/// Computed numbers stay within ±this. CSS leaves the supported range to the UA, and `1e999px` arrives
/// as infinity, which would become NaN in `0 * inf` here or `inf - inf` in layout.
const LIMIT: f32 = 1e9;

pub(crate) fn in_range(v: f32) -> f32 {
    v.clamp(-LIMIT, LIMIT)
}

/// `value` in a unit of `unit_px` pixels.
fn to_px(value: f32, unit_px: f32) -> f32 {
    in_range(in_range(value) * unit_px)
}

/// `border-width: medium`, the initial value.
pub(crate) const MEDIUM: f32 = 3.0;

/// The parsed `font-family` declarations by source order, `None` for an invalid one. One long list
/// can apply to every element, so it is parsed and stored once.
pub(crate) type FontFamilies = BTreeMap<usize, Option<Rc<Vec<String>>>>;

/// Per-element resolution context for `em`/`rem`.
#[derive(Clone, Copy)]
pub(crate) struct EmContext {
    /// Parent's computed font-size (basis for `em` on `font-size`).
    pub parent_font_size: f32,
    /// Root element's computed font-size (basis for `rem`).
    pub root_font_size: f32,
}

/// Applies `inherit`, `initial` or `unset`, if that is the value of `decl` and its property is one that the UA
/// sheet or an attribute can set, `background-image` or `border-radius`. `border_color` is as in
/// [`apply_declaration`].
// shortcut: other properties ignore these words like an invalid value, and all ignore `revert`; add a
// property when a page needs it.
pub(crate) fn apply_wide_keyword(
    style: &mut ComputedStyle,
    decl: &Declaration,
    parent: &ComputedStyle,
    border_color: &mut Option<Rgba>,
) -> bool {
    let [c] = &decl.value.components[..] else { return false };
    let name = decl.name.as_str();
    let inherited = matches!(
        name,
        "color" | "font-size" | "font-weight" | "font-family" | "text-align" | "list-style" | "list-style-type"
    );
    let from_parent = is_word(c, "inherit") || (inherited && is_word(c, "unset"));
    let initial;
    let from = if from_parent {
        parent
    } else if is_word(c, "initial") || is_word(c, "unset") {
        initial = ComputedStyle::initial();
        &initial
    } else {
        return false;
    };
    // Without a style the parent's width is lost, so it counts as `medium`.
    let keeps_width = from_parent && parent.border_style[0] != BorderStyle::None;
    let width = |of_parent: f32| if keeps_width { of_parent } else { MEDIUM };
    // Whether `name` is `prefix`, or the longhand of it for this side.
    let side = |prefix: &str, side: &str| {
        name.strip_prefix(prefix).is_some_and(|rest: &str| rest.is_empty() || rest.strip_prefix('-') == Some(side))
    };
    match name {
        "display" => style.display = from.display,
        "width" => style.width = from.width,
        "height" => style.height = from.height,
        "float" => style.float = from.float,
        "color" => style.color = from.color,
        "background" => {
            style.background_color = from.background_color;
            style.background_image = from.background_image.clone();
        }
        "background-color" => style.background_color = from.background_color,
        "background-image" => style.background_image = from.background_image.clone(),
        "border-radius" => style.border_radius = from.border_radius,
        "font-size" => style.font_size = from.font_size,
        "font-weight" => style.font_weight = from.font_weight,
        "font-family" => style.font_family = Rc::clone(&from.font_family),
        "text-align" => style.text_align = from.text_align,
        "text-decoration" | "text-decoration-line" => style.text_decoration_line = from.text_decoration_line,
        "list-style" | "list-style-type" => style.list_style_type = from.list_style_type,
        _ if name.starts_with("margin") => {
            for (at, slot, value) in [
                ("top", &mut style.margin_top, from.margin_top),
                ("right", &mut style.margin_right, from.margin_right),
                ("bottom", &mut style.margin_bottom, from.margin_bottom),
                ("left", &mut style.margin_left, from.margin_left),
            ] {
                if side("margin", at) {
                    *slot = value;
                }
            }
        }
        _ if name.starts_with("padding") => {
            for (at, slot, value) in [
                ("top", &mut style.padding_top, from.padding_top),
                ("right", &mut style.padding_right, from.padding_right),
                ("bottom", &mut style.padding_bottom, from.padding_bottom),
                ("left", &mut style.padding_left, from.padding_left),
            ] {
                if side("padding", at) {
                    *slot = value;
                }
            }
        }
        "border" | "border-width" | "border-style" | "border-color" => {
            if matches!(name, "border" | "border-width") {
                style.border_top_width = width(from.border_top_width);
                style.border_right_width = width(from.border_right_width);
                style.border_bottom_width = width(from.border_bottom_width);
                style.border_left_width = width(from.border_left_width);
            }
            if matches!(name, "border" | "border-style") {
                style.border_style = from.border_style;
            }
            if matches!(name, "border" | "border-color") {
                *border_color = from_parent.then_some(from.border_color[0]);
            }
        }
        "border-top-width" => style.border_top_width = width(from.border_top_width),
        "border-right-width" => style.border_right_width = width(from.border_right_width),
        "border-bottom-width" => style.border_bottom_width = width(from.border_bottom_width),
        "border-left-width" => style.border_left_width = width(from.border_left_width),
        _ => return false,
    }
    true
}

/// Apply one declaration onto `style`, or its border color onto `border_color`,
/// where `None` is currentColor. Unknown properties and invalid values are
/// ignored (never panics). `pending` is for [`effects::finish`]. The cascade handles `font-family` itself.
pub(crate) fn apply_declaration(
    style: &mut ComputedStyle,
    decl: &Declaration,
    ctx: EmContext,
    border_color: &mut Option<Rgba>,
    pending: &mut Pending,
) {
    let comps = &decl.value.components;
    // `em` on non-font-size lengths resolves against this element's own,
    // already-applied font-size (font-size is applied first; see cascade).
    let em = style.font_size;
    let rem = ctx.root_font_size;
    let size = |c: &Component| auto(c).or_else(|| length_pct(c, em, rem).filter(|_| !is_negative(c)));
    let margin = |c: &Component| auto(c).or_else(|| length_pct(c, em, rem));
    let padding = |c: &Component| length_pct(c, em, rem).filter(|_| !is_negative(c));
    let max_size = |c: &Component| if is_word(c, "none") { Some(Length::Auto) } else { padding(c) };
    let gap = |c: &Component| if is_word(c, "normal") { Some(Length::Px(0.0)) } else { padding(c) };
    let border_width = |c: &Component| border_width_of(c, em, rem);

    match decl.name.as_str() {
        "display" => set(&mut style.display, as_display(comps)),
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

        "flex-direction" => set(&mut style.flex_direction, flex_direction_of(comps)),
        // shortcut: `wrap-reverse` is ignored like an invalid value; upgrade with `FlexWrap`.
        "flex-wrap" => {
            set(&mut style.flex_wrap, one_of(comps, &[("nowrap", FlexWrap::Nowrap), ("wrap", FlexWrap::Wrap)]));
        }
        "justify-content" => set(&mut style.justify_content, justify_content_of(comps)),
        "align-items" => set(&mut style.align_items, align_items_of(comps)),
        "align-self" => set(&mut style.align_self, align_self_of(comps)),
        "flex-grow" => set(&mut style.flex_grow, single(comps, flex_factor)),
        "flex-shrink" => set(&mut style.flex_shrink, single(comps, flex_factor)),
        "flex-basis" => set(&mut style.flex_basis, single(comps, size)),
        "flex" => {
            if let Some((grow, shrink, basis)) = flex_of(comps, size) {
                style.flex_grow = grow;
                style.flex_shrink = shrink;
                style.flex_basis = basis;
            }
        }
        "row-gap" => set(&mut style.row_gap, single(comps, gap)),
        "column-gap" => set(&mut style.column_gap, single(comps, gap)),
        "gap" => {
            if comps.len() <= 2 && let Some([row, column, ..]) = four_sides(comps, gap) {
                style.row_gap = row;
                style.column_gap = column;
            }
        }

        "margin-top" => set(&mut style.margin_top, single(comps, margin)),
        "margin-right" => set(&mut style.margin_right, single(comps, margin)),
        "margin-bottom" => set(&mut style.margin_bottom, single(comps, margin)),
        "margin-left" => set(&mut style.margin_left, single(comps, margin)),
        "margin" => {
            if let Some([t, r, b, l]) = four_sides(comps, margin) {
                style.margin_top = t;
                style.margin_right = r;
                style.margin_bottom = b;
                style.margin_left = l;
            }
        }

        "padding-top" => set(&mut style.padding_top, single(comps, padding)),
        "padding-right" => set(&mut style.padding_right, single(comps, padding)),
        "padding-bottom" => set(&mut style.padding_bottom, single(comps, padding)),
        "padding-left" => set(&mut style.padding_left, single(comps, padding)),
        "padding" => {
            if let Some([t, r, b, l]) = four_sides(comps, padding) {
                style.padding_top = t;
                style.padding_right = r;
                style.padding_bottom = b;
                style.padding_left = l;
            }
        }

        "border-top-width" => set(&mut style.border_top_width, single(comps, border_width)),
        "border-right-width" => set(&mut style.border_right_width, single(comps, border_width)),
        "border-bottom-width" => set(&mut style.border_bottom_width, single(comps, border_width)),
        "border-left-width" => set(&mut style.border_left_width, single(comps, border_width)),
        "border-width" => {
            if let Some([t, r, b, l]) = four_sides(comps, border_width) {
                style.border_top_width = t;
                style.border_right_width = r;
                style.border_bottom_width = b;
                style.border_left_width = l;
            }
        }
        // shortcut: one style and one color for all sides, so a declaration with a value per side is
        // ignored; upgrade when `ComputedStyle` has them per side.
        "border-style" => set(&mut style.border_style, single(comps, line_style).map(|line| [line; 4])),
        "border-color" => {
            if single(comps, is_current_color).is_some() {
                *border_color = None;
            } else if let Some(c) = as_color(comps) {
                *border_color = Some(c);
            }
        }
        "border" => apply_border_shorthand(style, comps, border_width, border_color),

        "color" => set(&mut style.color, as_color(comps)),
        "opacity" => set(&mut style.opacity, single(comps, opacity_of)),

        // `em` and `%` on font-size resolve against the *parent* font-size.
        "font-size" => set(&mut style.font_size, single(comps, |c| {
            if let Some(size) = font_size_word(c, ctx.parent_font_size) {
                return Some(size);
            }
            let size = length_pct(c, ctx.parent_font_size, rem).filter(|_| !is_negative(c));
            match size? {
                Length::Px(px) => Some(px),
                Length::Percent(pct) => Some(in_range(ctx.parent_font_size * pct / 100.0)),
                Length::Auto | Length::Calc { .. } => None,
            }
        })),
        "font-weight" => set(&mut style.font_weight, font_weight_of(comps).map(FontWeight)),
        "line-height" => set(&mut style.line_height, single(comps, |c| line_height_of(c, em, rem))),
        "text-align" => set(&mut style.text_align, text_align_of(comps)),
        "text-decoration-line" => {
            let line = decoration_lines(comps).filter(|(_, len)| *len == comps.len());
            set(&mut style.text_decoration_line, line.map(|(line, _)| line));
        }
        "text-decoration" => set(&mut style.text_decoration_line, text_decoration_of(comps)),
        "list-style-type" => set(&mut style.list_style_type, list_style_type_of(comps)),
        "list-style" => set(&mut style.list_style_type, list_style_of(comps)),
        name => effects::apply(style, name, &decl.value, em, rem, pending),
    }
}

/// The keywords of `font-size`, as Chrome has them for a `medium` of 16 px.
fn font_size_word(c: &Component, parent: f32) -> Option<f32> {
    let words = [
        ("smaller", in_range(parent / 1.2)),
        ("larger", in_range(parent * 1.2)),
        ("xx-small", 9.0),
        ("x-small", 10.0),
        ("small", 13.0),
        ("medium", 16.0),
        ("large", 18.0),
        ("x-large", 24.0),
        ("xx-large", 32.0),
        ("xxx-large", 48.0),
    ];
    words.into_iter().find(|(word, _)| is_word(c, word)).map(|(_, size)| size)
}

pub(crate) fn set<T>(slot: &mut T, value: Option<T>) {
    if let Some(v) = value {
        *slot = v;
    }
}

// --- value helpers ---

/// The value of a property that takes a single component.
pub(crate) fn single<T>(comps: &[Component], parse: impl Fn(&Component) -> Option<T>) -> Option<T> {
    match comps {
        [c] => parse(c),
        _ => None,
    }
}

/// `<length-percentage>`. Only 0 may lack a unit.
pub(crate) fn length_pct(c: &Component, em: f32, rem: f32) -> Option<Length> {
    match c {
        Component::Dimension { value, unit } => match unit.as_str() {
            "px" => Some(Length::Px(in_range(*value))),
            "%" => Some(Length::Percent(in_range(*value))),
            "em" => Some(Length::Px(to_px(*value, em))),
            "rem" => Some(Length::Px(to_px(*value, rem))),
            "in" => Some(Length::Px(to_px(*value, 96.0))),
            "cm" => Some(Length::Px(to_px(*value, 96.0 / 2.54))),
            "mm" => Some(Length::Px(to_px(*value, 96.0 / 25.4))),
            "q" => Some(Length::Px(to_px(*value, 96.0 / 101.6))),
            "pt" => Some(Length::Px(to_px(*value, 96.0 / 72.0))),
            "pc" => Some(Length::Px(to_px(*value, 16.0))),
            _ => None,
        },
        Component::Number(n) if *n == 0.0 => Some(Length::Px(0.0)),
        _ => None,
    }
}

pub(crate) fn auto(c: &Component) -> Option<Length> {
    is_word(c, "auto").then_some(Length::Auto)
}

pub(crate) fn is_word(c: &Component, word: &str) -> bool {
    matches!(c, Component::Keyword(k) if k.eq_ignore_ascii_case(word))
}

/// The value of a property that takes a single keyword of `table`.
fn one_of<T: Copy>(comps: &[Component], table: &[(&str, T)]) -> Option<T> {
    single(comps, |c| table.iter().find(|(word, _)| is_word(c, word)).map(|(_, value)| *value))
}

/// Judged on the specified value: `-1em` is invalid even where an `em` is 0.
pub(crate) fn is_negative(c: &Component) -> bool {
    matches!(c, Component::Dimension { value, .. } | Component::Number(value) if *value < 0.0)
}

fn border_width_of(c: &Component, em: f32, rem: f32) -> Option<f32> {
    if let Component::Keyword(k) = c {
        return match k.to_ascii_lowercase().as_str() {
            "thin" => Some(1.0),
            "medium" => Some(MEDIUM),
            "thick" => Some(5.0),
            _ => None,
        };
    }
    match length_pct(c, em, rem) {
        Some(Length::Px(px)) if !is_negative(c) => Some(px),
        _ => None,
    }
}

pub(crate) fn is_current_color(c: &Component) -> Option<()> {
    is_word(c, "currentcolor").then_some(())
}

pub(crate) fn as_color(comps: &[Component]) -> Option<Rgba> {
    match comps {
        [Component::Color(c)] => Some(*c),
        _ => None,
    }
}

fn as_display(comps: &[Component]) -> Option<Display> {
    match comps {
        [Component::Keyword(k)] => match k.to_ascii_lowercase().as_str() {
            "block" => Some(Display::Block),
            "inline" => Some(Display::Inline),
            "inline-block" => Some(Display::InlineBlock),
            "flex" => Some(Display::Flex),
            "inline-flex" => Some(Display::InlineFlex),
            "none" => Some(Display::None),
            _ => None,
        },
        _ => None,
    }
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

/// In a flex container `normal` is `flex-start`.
fn justify_content_of(comps: &[Component]) -> Option<JustifyContent> {
    one_of(comps, &[
        ("normal", JustifyContent::FlexStart),
        ("flex-start", JustifyContent::FlexStart),
        ("start", JustifyContent::FlexStart),
        ("left", JustifyContent::FlexStart),
        ("flex-end", JustifyContent::FlexEnd),
        ("end", JustifyContent::FlexEnd),
        ("right", JustifyContent::FlexEnd),
        ("center", JustifyContent::Center),
        ("space-between", JustifyContent::SpaceBetween),
        ("space-around", JustifyContent::SpaceAround),
        ("space-evenly", JustifyContent::SpaceEvenly),
    ])
}

/// In a flex container `normal` is `stretch`.
fn align_items_of(comps: &[Component]) -> Option<AlignItems> {
    one_of(comps, &[
        ("normal", AlignItems::Stretch),
        ("stretch", AlignItems::Stretch),
        ("flex-start", AlignItems::FlexStart),
        ("start", AlignItems::FlexStart),
        ("flex-end", AlignItems::FlexEnd),
        ("end", AlignItems::FlexEnd),
        ("center", AlignItems::Center),
        ("baseline", AlignItems::Baseline),
    ])
}

fn align_self_of(comps: &[Component]) -> Option<AlignSelf> {
    if single(comps, auto).is_some() {
        return Some(AlignSelf::Auto);
    }
    align_items_of(comps).map(|a| match a {
        AlignItems::Stretch => AlignSelf::Stretch,
        AlignItems::FlexStart => AlignSelf::FlexStart,
        AlignItems::FlexEnd => AlignSelf::FlexEnd,
        AlignItems::Center => AlignSelf::Center,
        AlignItems::Baseline => AlignSelf::Baseline,
    })
}

fn flex_factor(c: &Component) -> Option<f32> {
    match c {
        Component::Number(n) if *n >= 0.0 => Some(in_range(*n)),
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
        [b, factors @ ..] if flex_factor(b).is_none() => (factors, basis(b)?),
        // After two factors even a 0 is the basis.
        [factors @ .., b] if factors.len() == 2 || flex_factor(b).is_none() => (factors, basis(b)?),
        // Left out it is 0, and a percentage as in Chrome, so that it is `content` in a column without a height.
        _ => (comps, Length::Percent(0.0)),
    };
    match factors {
        [] => Some((1.0, 1.0, basis)),
        [grow] => Some((flex_factor(grow)?, 1.0, basis)),
        [grow, shrink] => Some((flex_factor(grow)?, flex_factor(shrink)?, basis)),
        _ => None,
    }
}

fn opacity_of(c: &Component) -> Option<f32> {
    match c {
        Component::Number(n) => Some(n.clamp(0.0, 1.0)),
        Component::Dimension { value, unit } if unit == "%" => Some((value / 100.0).clamp(0.0, 1.0)),
        _ => None,
    }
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
fn text_decoration_of(comps: &[Component]) -> Option<TextDecorationLine> {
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
        } else if !thickness && is_thickness(c) {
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

fn is_thickness(c: &Component) -> bool {
    is_word(c, "auto") || is_word(c, "from-font") || length_pct(c, 0.0, 0.0).is_some() || math_width(c).is_some()
}

fn list_style_type_of(comps: &[Component]) -> Option<ListStyleType> {
    one_of(comps, &[
        ("disc", ListStyleType::Disc),
        ("circle", ListStyleType::Circle),
        ("square", ListStyleType::Square),
        ("decimal", ListStyleType::Decimal),
        ("none", ListStyleType::None),
    ])
}

/// The type in `list-style: <type> || <position> || <image>`. A `none` is for the type or the image,
/// whichever is not there.
// shortcut: `inside` and an image are ignored; upgrade when `ComputedStyle` has them.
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

fn font_weight_of(comps: &[Component]) -> Option<u16> {
    match comps {
        [Component::Keyword(k)] => match k.to_ascii_lowercase().as_str() {
            "bold" | "bolder" => Some(700),
            "normal" | "lighter" => Some(400),
            _ => None,
        },
        [Component::Number(n)] => Some(*n as u16),
        _ => None,
    }
}

/// A percentage becomes a length here, so that children inherit the length.
fn line_height_of(c: &Component, em: f32, rem: f32) -> Option<LineHeight> {
    if is_negative(c) {
        return None;
    }
    match c {
        Component::Number(n) => Some(LineHeight::Number(in_range(*n))),
        Component::Keyword(k) if k.eq_ignore_ascii_case("normal") => Some(LineHeight::Normal),
        _ => match length_pct(c, em, rem)? {
            Length::Px(px) => Some(LineHeight::Px(px)),
            Length::Percent(pct) => Some(LineHeight::Px(in_range(em * pct / 100.0))),
            Length::Auto | Length::Calc { .. } => None,
        },
    }
}

fn text_align_of(comps: &[Component]) -> Option<TextAlign> {
    match comps {
        [Component::Keyword(k)] => match k.to_ascii_lowercase().as_str() {
            "left" => Some(TextAlign::Left),
            "right" => Some(TextAlign::Right),
            "center" => Some(TextAlign::Center),
            "justify" => Some(TextAlign::Justify),
            _ => None,
        },
        _ => None,
    }
}

/// A comma list of strings and of names written as words. Read from the source
/// text, because in the components a word such as `Red` is a color. A word that CSS reserves is no name.
pub(crate) fn font_family_of(raw: &str) -> Option<Vec<String>> {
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
                    name.push(' ');
                }
                name.push_str(&word);
            }
            end @ (Token::Comma | Token::Eof) if quoted || !name.is_empty() => {
                let reserved = ["inherit", "initial", "unset", "revert", "revert-layer", "default"];
                if !quoted && reserved.iter().any(|word| name.eq_ignore_ascii_case(word)) {
                    return None;
                }
                out.push(std::mem::take(&mut name));
                quoted = false;
                if end == Token::Eof {
                    return Some(out);
                }
            }
            _ => return None,
        }
    }
}

// --- shorthands ---

/// 1–4 values → [top, right, bottom, left]. If one is invalid, all are.
pub(crate) fn four_sides<T: Copy>(comps: &[Component], parse: impl Fn(&Component) -> Option<T>) -> Option<[T; 4]> {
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

/// A math function, which may be a length. Its value is not computed, so it counts as `medium`.
// shortcut: without a letter there is no unit, as in `calc(1%)`, but no other type error is found.
fn math_width(c: &Component) -> Option<f32> {
    let Component::Function { raw_args, .. } = c else {
        return None;
    };
    (is_math(c) && raw_args.contains(|c: char| c.is_ascii_alphabetic())).then_some(MEDIUM)
}

/// A math function, whose value is not computed.
pub(crate) fn is_math(c: &Component) -> bool {
    let math = [
        "calc", "-webkit-calc", "min", "max", "clamp", "round", "mod", "rem", "abs", "hypot", "random",
    ];
    matches!(c, Component::Function { name, .. } if math.contains(&name.as_str()))
}

/// Whether anything can take the place of `c`, so that it makes no declaration invalid.
fn is_substitution(c: &Component) -> bool {
    let Component::Function { name, raw_args } = c else {
        return false;
    };
    match name.as_str() {
        "var" => raw_args.starts_with("--"),
        "env" | "attr" | "if" => !raw_args.is_empty(),
        // A function of the page's own.
        _ => name.starts_with("--") && name.len() > 2,
    }
}

/// `border: <width> || <style> || <color>` in any order for all four sides. An
/// omitted part is reset to its initial value.
fn apply_border_shorthand(
    style: &mut ComputedStyle,
    comps: &[Component],
    border_width: impl Fn(&Component) -> Option<f32>,
    border_color: &mut Option<Rgba>,
) {
    if comps.is_empty() || comps.len() > 3 {
        return;
    }
    // shortcut: these go back to the UA sheet, whose <hr> has a border; they are the initial value here.
    let reset = matches!(comps, [Component::Keyword(k)]
        if matches!(k.to_ascii_lowercase().as_str(), "revert" | "revert-layer"));
    let (mut width, mut line, mut color) = (None, None, None);
    for c in if reset { &[] } else { comps } {
        if width.is_none() && let Some(w) = border_width(c).or_else(|| math_width(c)) {
            width = Some(w);
        } else if line.is_none() && let Some(s) = line_style(c) {
            line = Some(s);
        } else if color.is_none() && let Some(rgba) = border_color_of(c) {
            color = Some(rgba);
        } else if !is_substitution(c) {
            return;
        }
    }
    let width = width.unwrap_or(MEDIUM);
    style.border_top_width = width;
    style.border_right_width = width;
    style.border_bottom_width = width;
    style.border_left_width = width;
    style.border_style = [line.unwrap_or(BorderStyle::None); 4];
    *border_color = color.flatten();
}
