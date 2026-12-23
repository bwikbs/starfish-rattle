// Ported from starfish-rs crates/style/src/cascade.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! The cascade: collect matching declarations, order by precedence, apply.

use std::rc::Rc;

use starfish_css::{Declaration, Rgba, Rule, Specificity, Stylesheet};

use crate::computed::{BorderStyle, ComputedStyle, Decoration, Display, Float, Position};
use crate::effects::{self, Pending};
use crate::properties::{EmContext, FontFamilies, MEDIUM, apply_declaration, apply_wide_keyword, font_family_of, set};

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
    source_order: usize,
}

/// The rules of `sheets`, in precedence-base order.
pub(crate) fn place_rules<'a>(sheets: &[(Origin, &'a Stylesheet)]) -> Vec<PlacedRule<'a>> {
    let mut out = Vec::new();
    let mut source_order = 0;
    for (origin, sheet) in sheets {
        for rule in &sheet.rules {
            out.push(PlacedRule { origin: *origin, rule, source_order });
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
/// `rules` and their specificity, and `own` onto what a child of `parent` inherits.
pub(crate) fn cascade(
    rules: &[PlacedRule],
    matched_rules: &[(usize, Specificity)],
    own: &[OwnDecls],
    parent: &ComputedStyle,
    root_font_size: f32,
    families: &mut FontFamilies,
) -> ComputedStyle {
    let ctx = EmContext { parent_font_size: parent.font_size, root_font_size };
    let mut matched: Vec<MatchedDecl> = Vec::new();
    for OwnDecls { origin, specificity, declarations } in own {
        for declaration in declarations {
            matched.push(MatchedDecl { origin: *origin, specificity: *specificity, source_order: None, declaration });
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
    // element's own computed font-size.
    let mut result = parent.inherit_from();
    let style = &mut result;
    let mut border_color: Option<Rgba> = None;
    let mut pending = Pending::default();
    for m in matched.iter().filter(|m| m.declaration.name == "font-size") {
        if !apply_wide_keyword(style, m.declaration, parent, &mut border_color) {
            apply_declaration(style, m.declaration, ctx, &mut border_color, &mut pending);
        }
    }
    // The initial width, which counts only once a side has a style.
    style.border_top_width = MEDIUM;
    style.border_right_width = MEDIUM;
    style.border_bottom_width = MEDIUM;
    style.border_left_width = MEDIUM;
    for m in matched.iter().filter(|m| m.declaration.name != "font-size") {
        if apply_wide_keyword(style, m.declaration, parent, &mut border_color) {
            continue;
        }
        if m.declaration.name == "font-family" {
            let raw = &m.declaration.value.raw;
            let parse = || font_family_of(raw).map(Rc::new);
            let list = match m.source_order {
                Some(place) => families.entry(place).or_insert_with(parse).clone(),
                None => parse(),
            };
            set(&mut style.font_family, list);
        } else {
            apply_declaration(style, m.declaration, ctx, &mut border_color, &mut pending);
        }
    }
    let in_flex = matches!(parent.display, Display::Flex | Display::InlineFlex);
    finish(style, border_color, &pending, in_flex);
    result
}

/// What needs the final values of other properties.
fn finish(style: &mut ComputedStyle, border_color: Option<Rgba>, pending: &Pending, in_flex: bool) {
    finish_borders(style, border_color);
    effects::finish(style, pending);
    finish_decorations(style, in_flex);
}

/// The most boxes whose lines one text can have.
// shortcut: the lines of an element within more are not drawn. Each element with a line of its own has
// a list, so without a limit a page of n elements could take n * depth of them; raise it if a page needs it.
const MAX_DECORATIONS: usize = 32;

/// `style.decorations` starts as the parent's. They do not go into a float, an absolutely positioned
/// box or an atomic inline (CSS Text Decoration 3 §2.1). A flex item is no atomic inline, as it is a block.
fn finish_decorations(style: &mut ComputedStyle, in_flex: bool) {
    if style.float != Float::None
        || matches!(style.position, Position::Absolute | Position::Fixed)
        || (!in_flex && matches!(style.display, Display::InlineBlock | Display::InlineFlex | Display::InlineTable))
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

/// A border color not set is currentColor. A border whose style is `none` or
/// `hidden` has a computed width of 0.
fn finish_borders(style: &mut ComputedStyle, border_color: Option<Rgba>) {
    style.border_color = [border_color.unwrap_or(style.color); 4];
    for (width, line) in [
        &mut style.border_top_width,
        &mut style.border_right_width,
        &mut style.border_bottom_width,
        &mut style.border_left_width,
    ]
    .into_iter()
    .zip(style.border_style)
    {
        *width = if line == BorderStyle::None { 0.0 } else { line_width(*width) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::computed::{BoxShadow, TextDecorationLine};
    use starfish_css::parse_stylesheet;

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
        let style = cascade(&rules, &[(0, same), (1, same)], &[], &parent, 16.0, &mut FontFamilies::new());
        assert_eq!(style.color, Rgba { r: 255, g: 0, b: 0, a: 255 });
    }

    #[test]
    fn what_waits_for_the_color_gets_it() {
        let (color, other) = (Rgba { r: 1, g: 2, b: 3, a: 4 }, Rgba { r: 5, g: 6, b: 7, a: 8 });
        let mut style = ComputedStyle::initial();
        style.color = color;
        style.text_decoration_line = TextDecorationLine::UNDERLINE;
        style.box_shadow = Some(BoxShadow { offset_x: 1.0, offset_y: 1.0, blur: 0.0, spread: 0.0, color: other });
        finish(&mut style, None, &Pending { shadow_is_current_color: true }, false);
        assert_eq!(style.border_color, [color; 4]);
        assert_eq!(style.box_shadow.map(|s| s.color), Some(color));
        assert_eq!(style.decorations.as_ref().map(|d| d[0].color), Some(color));

        // The decorations of the box around an atomic inline stay outside, but not of a flex item.
        for (display, in_flex, count) in [
            (Display::InlineTable, false, 0),
            (Display::InlineTable, true, 1),
            (Display::Table, false, 1),
        ] {
            let mut style = ComputedStyle { text_decoration_line: TextDecorationLine::NONE, display, ..style.clone() };
            finish(&mut style, None, &Pending::default(), in_flex);
            assert_eq!(style.decorations.map_or(0, |d| d.len()), count, "{display:?} {in_flex}");
        }
    }
}
