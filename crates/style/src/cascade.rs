// Ported from starfish-rs crates/style/src/cascade.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! The cascade: collect matching declarations, order by precedence, apply.

use std::rc::Rc;

use starfish_css::{Component, Declaration, Rule, Specificity, Stylesheet, Value};

use crate::computed::{
    BorderStyle, ComputedStyle, Decoration, Display, Float, FontSizeKind, FontWeight, LineHeight, Overflow, Position,
};
use crate::effects;
use crate::grid;
use crate::properties::{
    Families, Font, FontFamilies, MEDIUM, Pending, apply_declaration, apply_wide_keyword, border_widths,
    color_or_current, fit_font_size, font_family_of, font_of, font_size_of, is_word, line_height_of, single,
    takes_unitless, unset,
};
use crate::values::Units;
use crate::vars::{VarCache, has_var};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    UserAgent,
    Author,
}

/// A rule and its place in the cascade.
pub(crate) struct PlacedRule<'a> {
    origin: Origin,
    pub rule: &'a Rule,
    /// How many declarations all rules before it have, which makes an id for each declaration.
    pub source_order: usize,
    /// For each declaration, whether it has a `var()`.
    pub vars: Vec<bool>,
}

/// The rules of `sheets`, in precedence-base order.
pub(crate) fn place_rules<'a>(sheets: &[(Origin, &'a Stylesheet)]) -> Vec<PlacedRule<'a>> {
    let mut out = Vec::new();
    let mut source_order = 0;
    for (origin, sheet) in sheets {
        for rule in &sheet.rules {
            let vars = rule.declarations.iter().map(|d| has_var(&d.value)).collect();
            out.push(PlacedRule { origin: *origin, rule, source_order, vars });
            source_order += rule.declarations.len();
        }
    }
    out
}

/// Declarations of one element that are not from a rule: its `style` and presentational attributes.
pub(crate) struct OwnDecls {
    pub origin: Origin,
    pub specificity: Specificity,
    pub declarations: Vec<Declaration>,
}

struct MatchedDecl<'a> {
    origin: Origin,
    specificity: Specificity,
    /// `None` for an element's own, which come before all rules of their origin and specificity.
    source_order: Option<usize>,
    declaration: &'a Declaration,
    has_var: bool,
}

/// Origin × importance rank, low→high precedence:
/// UA-normal < Author-normal < Author-important < UA-important.
fn origin_rank(origin: Origin, important: bool) -> u8 {
    match (origin, important) {
        (Origin::UserAgent, false) => 0,
        (Origin::Author, false) => 1,
        (Origin::Author, true) => 2,
        (Origin::UserAgent, true) => 3,
    }
}

/// Cascade the declarations of `matched_rules`, given by their index in
/// `rules` and their specificity, and `own` onto what a child of `parent` inherits. The `em` of `of_parent`
/// is that of `parent`. `quirks`: numbers are lengths in some properties.
#[allow(clippy::too_many_arguments)]
pub(crate) fn cascade(
    rules: &[PlacedRule],
    matched_rules: &[(usize, Specificity)],
    own: &[OwnDecls],
    parent: &ComputedStyle,
    of_parent: Units,
    quirks: bool,
    families: &mut FontFamilies,
    vars: &mut VarCache,
) -> ComputedStyle {
    let mut matched: Vec<MatchedDecl> = Vec::new();
    for OwnDecls { origin, specificity, declarations } in own {
        for declaration in declarations {
            let has_var = has_var(&declaration.value);
            matched.push(MatchedDecl { origin: *origin, specificity: *specificity, source_order: None, declaration, has_var });
        }
    }
    for &(index, specificity) in matched_rules {
        let placed = &rules[index];
        for (i, declaration) in placed.rule.declarations.iter().enumerate() {
            matched.push(MatchedDecl {
                origin: placed.origin,
                specificity,
                source_order: Some(placed.source_order + i),
                declaration,
                has_var: placed.vars[i],
            });
        }
    }

    // Ascending sort: applied first → last wins (stable preserves source order
    // already encoded, but key includes it explicitly, and an element's own rely on it).
    matched.sort_by_key(|m| {
        (
            origin_rank(m.origin, m.declaration.important),
            m.specificity,
            m.source_order,
        )
    });

    // Apply font-size first so `em` on other lengths resolves against this
    // element's own computed font-size, and the family with it, on which the size depends.
    // The color too, which is the currentColor of the others.
    let mut result = parent.inherit_from();
    let style = &mut result;
    let mut pending = Pending::default();
    let custom: Vec<&MatchedDecl> = matched.iter().filter(|m| m.declaration.name.starts_with("--")).collect();
    if !custom.is_empty() {
        let places: Option<Vec<usize>> = custom.iter().map(|m| m.source_order).collect();
        let declared: Vec<&Declaration> = custom.iter().map(|m| m.declaration).collect();
        style.custom = vars.custom(places, &declared, parent.custom.as_ref());
        matched.retain(|m| !m.declaration.name.starts_with("--"));
    }
    let read: Vec<Option<Rc<Declaration>>> = matched
        .iter()
        .map(|m| m.has_var.then(|| {
            let found = vars.declaration(m.source_order, m.declaration, style.custom.as_ref());
            found.unwrap_or_else(|| Rc::new(unset_declaration(&m.declaration.name)))
        }))
        .collect();
    for (m, read) in matched.iter_mut().zip(&read) {
        if let Some(read) = read {
            m.declaration = read;
        }
    }
    for m in &matched {
        let Declaration { name, value, .. } = m.declaration;
        let sets_color = matches!(name.as_str(), "color" | "all");
        if sets_color && !apply_wide_keyword(style, "color", value, parent, &mut pending) {
            match single(&value.components, color_or_current) {
                Some(color) if name == "color" => (style.color, style.own_color) = (color.unwrap_or(parent.color), color.is_some()),
                _ if m.has_var => (style.color, style.own_color) = (parent.color, false),
                _ => {}
            }
        }
        let (sets_size, sets_family) = match name.as_str() {
            "font" | "all" => (true, true),
            "font-size" => (true, false),
            "font-family" => (false, true),
            _ => continue,
        };
        let wide_size = sets_size && apply_wide_keyword(style, "font-size", value, parent, &mut pending);
        let wide_family = sets_family && apply_wide_keyword(style, "font-family", value, parent, &mut pending);
        if wide_size || wide_family {
            continue;
        }
        let (size, family) = match name.as_str() {
            "font" => read_font(m, &of_parent, &of_parent, families, vars).map(|font| (font.size, font.family)).unzip(),
            "font-size" => {
                let units = Units { unitless: quirks, ..of_parent };
                (single(&value.components, |c| font_size_of(c, &units)), None)
            }
            "all" => (None, None),
            _ => (None, read_family(m, &value.raw, families, vars)),
        };
        if m.has_var && sets_size && size.is_none() {
            unset(style, "font-size", parent, &mut pending);
        }
        if m.has_var && sets_family && family.is_none() {
            unset(style, "font-family", parent, &mut pending);
        }
        if let Some(size) = size {
            (style.font_size, style.font_size_kind) = size;
        }
        if let Some(family) = family {
            (style.font_family, style.monospace) = family;
        }
    }
    fit_font_size(style, parent);
    let units = Units { em: style.font_size, ..of_parent };
    // The initial width, which counts only once a side has a style.
    for width in border_widths(style) {
        *width = MEDIUM;
    }
    for m in matched.iter().filter(|m| !matches!(m.declaration.name.as_str(), "color" | "font-size" | "font-family")) {
        let Declaration { name, value, .. } = m.declaration;
        if apply_wide_keyword(style, name, value, parent, &mut pending) {
            continue;
        }
        let taken = match name.as_str() {
            "font" => {
                let font = read_font(m, &units, &of_parent, families, vars);
                if let Some(font) = &font {
                    style.italic = font.italic;
                    style.font_weight = font.weight;
                    style.line_height = font.line_height;
                }
                font.is_some()
            }
            // Not the old names of the gaps.
            name if name.starts_with("grid") && !name.ends_with("gap") => {
                vars.grid(m.source_order, name, &value.raw, &units).is_some_and(|from| grid::copy(style, &from, name))
            }
            name => {
                let is_ua = m.origin == Origin::UserAgent;
                let units = Units { unitless: quirks && takes_unitless(name), is_ua, ..units };
                apply_declaration(style, m.declaration, &units, &mut pending)
            }
        };
        // It has won over the declarations before it, when its value was not known yet.
        if m.has_var && !taken {
            unset(style, name, parent, &mut pending);
        }
    }
    let is_item = parent.display.holds_items();
    finish(style, &pending, is_item);
    result
}

/// What a declaration is whose `var()` has no value.
fn unset_declaration(name: &str) -> Declaration {
    let value = Value { raw: "unset".to_string(), components: vec![Component::Keyword("unset".to_string())] };
    Declaration { name: name.to_string(), value, important: false }
}

/// `raw` is the list of families in the declaration `m`.
fn read_family(m: &MatchedDecl, raw: &str, families: &mut FontFamilies, vars: &mut VarCache) -> Option<Families> {
    // As in Chrome, where `initial x` is a name, but not if it comes from a `var()`.
    let is_wide = |c: &Component| ["inherit", "initial", "unset", "revert", "revert-layer"].iter().any(|w| is_word(c, w));
    let parse = || match m.declaration.value.components.first() {
        Some(c) if m.has_var && is_wide(c) => None,
        _ => font_family_of(raw),
    };
    let families = if m.has_var { &mut vars.families } else { families };
    match m.source_order {
        Some(place) => families.entry(place).or_insert_with(parse).clone(),
        None => parse(),
    }
}

/// The longhands of a valid `font`.
struct ReadFont {
    italic: bool,
    weight: FontWeight,
    size: (f32, FontSizeKind),
    line_height: LineHeight,
    family: Families,
}

/// The `em` of the size is that of `of_parent`, and the one of the line height that of `units`.
fn read_font(
    m: &MatchedDecl,
    units: &Units,
    of_parent: &Units,
    families: &mut FontFamilies,
    vars: &mut VarCache,
) -> Option<ReadFont> {
    let Font { italic, weight, size, line_height, family } = font_of(&m.declaration.value)?;
    let Some(size) = size else {
        // shortcut: a system font is the initial one, but for its size, which is in px; upgrade if a page needs it.
        let initial = ComputedStyle::initial();
        return Some(ReadFont {
            italic,
            weight,
            size: (initial.font_size, FontSizeKind::Absolute),
            line_height: initial.line_height,
            family: (initial.font_family, initial.monospace),
        });
    };
    Some(ReadFont {
        italic,
        weight,
        size: font_size_of(size, of_parent)?,
        line_height: match line_height {
            Some(c) => line_height_of(c, units)?,
            None => LineHeight::Normal,
        },
        family: read_family(m, family, families, vars)?,
    })
}

/// What needs the final values of other properties.
fn finish(style: &mut ComputedStyle, pending: &Pending, is_item: bool) {
    finish_borders(style, pending);
    // One axis that is not `visible` makes the other `auto` (CSS Overflow 3 §3.1).
    if pending.overflow != [Overflow::Visible; 2] {
        style.overflow = Overflow::Hidden;
    }
    effects::finish(style, pending);
    finish_decorations(style, is_item);
}

/// The most boxes whose lines one text can have.
// shortcut: the lines of an element within more are not drawn. Each element with a line of its own has
// a list, so without a limit a page of n elements could take n * depth of them; raise it if a page needs it.
const MAX_DECORATIONS: usize = 32;

/// `style.decorations` starts as the parent's. They do not go into a float, an absolutely positioned
/// box or an atomic inline (CSS Text Decoration 3 §2.1). An item of a flex container or a grid is no atomic inline, as
/// it is a block.
fn finish_decorations(style: &mut ComputedStyle, is_item: bool) {
    if style.float != Float::None
        || matches!(style.position, Position::Absolute | Position::Fixed)
        || (!is_item
            && matches!(
                style.display,
                Display::InlineBlock | Display::InlineFlex | Display::InlineGrid | Display::InlineTable
            ))
    {
        style.decorations = None;
    }
    let around = style.decorations.as_ref().map_or(&[][..], |d| &d[..]);
    if style.text_decoration_line.is_none() || around.len() >= MAX_DECORATIONS {
        return;
    }
    let mut all = Vec::with_capacity(around.len() + 1);
    all.extend_from_slice(around);
    all.push(Decoration { line: style.text_decoration_line, color: style.color, font_size: style.font_size });
    style.decorations = Some(Rc::new(all));
}

/// Whole pixels, at least one (CSS Values 4, "snap as a border width").
fn line_width(px: f32) -> f32 {
    if px > 0.0 { px.floor().max(1.0) } else { px }
}

/// A border color not set is currentColor. A side whose style is `none` or
/// `hidden` has a computed width of 0.
fn finish_borders(style: &mut ComputedStyle, pending: &Pending) {
    style.border_color = pending.border_color.map(|color| color.unwrap_or(style.color));
    style.border_is_current_color = pending.border_color.map(|color| color.is_none());
    let lines = style.border_style;
    for (width, line) in border_widths(style).into_iter().zip(lines) {
        *width = if line == BorderStyle::None { 0.0 } else { line_width(*width) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::computed::{BoxShadow, TextDecorationLine};
    use starfish_css::{Media, Rgba, parse_stylesheet};

    /// UA-important outranks author-important (origin_rank 3 > 2): when both an
    /// UA and an author sheet set the same property `!important`, UA wins.
    #[test]
    fn ua_important_beats_author_important() {
        let ua = parse_stylesheet("p { color: #ff0000 !important }");
        let author = parse_stylesheet("p { color: #0000ff !important }");
        let sheets = [(Origin::UserAgent, &ua), (Origin::Author, &author)];
        let rules = place_rules(&sheets);
        let same = Specificity { a: 0, b: 0, c: 1 };
        let parent = ComputedStyle::initial();
        let units = Units::new(16.0, 16.0, &Media::default());
        let style = cascade(&rules, &[(0, same), (1, same)], &[], &parent, units, false, &mut FontFamilies::new(), &mut VarCache::default());
        assert_eq!(style.color, Rgba { r: 255, g: 0, b: 0, a: 255 });
    }

    #[test]
    fn what_waits_for_the_color_gets_it() {
        let (color, other) = (Rgba { r: 1, g: 2, b: 3, a: 4 }, Rgba { r: 5, g: 6, b: 7, a: 8 });
        let mut style = ComputedStyle::initial();
        style.color = color;
        style.text_decoration_line = TextDecorationLine::UNDERLINE;
        style.box_shadow = Some(Rc::new(BoxShadow { offset_x: 1.0, offset_y: 1.0, blur: 0.0, spread: 0.0, color: other }));
        finish(&mut style, &Pending { shadow_is_current_color: true, ..Pending::default() }, false);
        assert_eq!(style.border_color, [color; 4]);
        assert_eq!(style.box_shadow.as_ref().map(|s| s.color), Some(color));
        assert_eq!(style.decorations.as_ref().map(|d| d[0].color), Some(color));

        // The decorations of the box around an atomic inline stay outside, but not of a flex item.
        for (display, in_flex, count) in [
            (Display::InlineTable, false, 0),
            (Display::InlineTable, true, 1),
            (Display::Table, false, 1),
        ] {
            let mut style = ComputedStyle { text_decoration_line: TextDecorationLine::NONE, display, ..style.clone() };
            finish(&mut style, &Pending::default(), in_flex);
            assert_eq!(style.decorations.map_or(0, |d| d.len()), count, "{display:?} {in_flex}");
        }
    }
}
