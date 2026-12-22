// Ported from starfish-rs crates/style/src/cascade.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! The cascade: collect matching declarations, order by precedence, apply.

use std::rc::Rc;

use starfish_css::{Declaration, Rgba, Specificity, Stylesheet};

use crate::computed::{BorderStyle, ComputedStyle};
use crate::matching::{Subject, match_step};
use crate::properties::{EmContext, FontFamilies, MEDIUM, apply_declaration, font_family_of};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    UserAgent,
    Author,
}

struct MatchedDecl<'a> {
    origin: Origin,
    specificity: Specificity,
    source_order: usize,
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

/// Cascade matching declarations from `sheets` (each tagged with an origin, in
/// precedence-base order) onto `style`, seeded by inheritance/initial.
/// `parent_marks` and the returned marks of the element are those of
/// `match_step`, for all selectors in a row.
pub(crate) fn cascade(
    subject: &Subject,
    sheets: &[(Origin, &Stylesheet)],
    parent_marks: &[u8],
    ctx: EmContext,
    families: &mut FontFamilies,
    style: &mut ComputedStyle,
) -> Vec<u8> {
    let mut marks = vec![0; parent_marks.len()];
    let mut at = 0;
    let mut matched: Vec<MatchedDecl> = Vec::new();
    // Counts the declarations that don't match too, which makes it an id of a declaration.
    let mut source_order = 0usize;

    for (origin, sheet) in sheets {
        for rule in &sheet.rules {
            // Max specificity among this rule's matching selectors.
            let mut best: Option<Specificity> = None;
            for sel in &rule.selectors {
                let end = at + sel.parts.len();
                if match_step(subject, &sel.parts, &parent_marks[at..end], &mut marks[at..end]) {
                    best = Some(match best {
                        Some(b) => b.max(sel.specificity),
                        None => sel.specificity,
                    });
                }
                at = end;
            }
            if let Some(specificity) = best {
                for (i, declaration) in rule.declarations.iter().enumerate() {
                    matched.push(MatchedDecl {
                        origin: *origin,
                        specificity,
                        source_order: source_order + i,
                        declaration,
                    });
                }
            }
            source_order += rule.declarations.len();
        }
    }

    // Ascending sort: applied first → last wins (stable preserves source order
    // already encoded, but key includes it explicitly).
    matched.sort_by_key(|m| {
        (
            origin_rank(m.origin, m.declaration.important),
            m.specificity,
            m.source_order,
        )
    });

    // Apply font-size first so `em` on other lengths resolves against this
    // element's own computed font-size.
    let mut border_color: Option<Rgba> = None;
    for m in matched.iter().filter(|m| m.declaration.name == "font-size") {
        apply_declaration(style, m.declaration, ctx, &mut border_color);
    }
    // The initial width, which counts only once a side has a style.
    style.border_top_width = MEDIUM;
    style.border_right_width = MEDIUM;
    style.border_bottom_width = MEDIUM;
    style.border_left_width = MEDIUM;
    for m in matched.iter().filter(|m| m.declaration.name != "font-size") {
        if m.declaration.name == "font-family" {
            let raw = &m.declaration.value.raw;
            let list = families.entry(m.source_order).or_insert_with(|| font_family_of(raw).map(Rc::new));
            if let Some(list) = list {
                style.font_family = Rc::clone(list);
            }
        } else {
            apply_declaration(style, m.declaration, ctx, &mut border_color);
        }
    }
    finish_borders(style, border_color);
    marks
}

/// Whole pixels, at least one (CSS Values 4, "snap as a border width").
fn line_width(px: f32) -> f32 {
    if px > 0.0 { px.floor().max(1.0) } else { px }
}

/// A border color not set is currentColor. A border whose style is `none` or
/// `hidden` has a computed width of 0.
fn finish_borders(style: &mut ComputedStyle, border_color: Option<Rgba>) {
    style.border_color = border_color.unwrap_or(style.color);
    let shown = style.border_style != BorderStyle::None;
    for width in [
        &mut style.border_top_width,
        &mut style.border_right_width,
        &mut style.border_bottom_width,
        &mut style.border_left_width,
    ] {
        *width = if shown { line_width(*width) } else { 0.0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use starfish_css::parse_stylesheet;
    use starfish_dom::NodeId;
    use starfish_html::parse;

    /// UA-important outranks author-important (origin_rank 3 > 2): when both an
    /// UA and an author sheet set the same property `!important`, UA wins.
    #[test]
    fn ua_important_beats_author_important() {
        let doc = parse("<p>x</p>");
        let p = (0..doc.len())
            .map(NodeId::from_index)
            .find(|n| doc.tag_name(*n) == Some("p"))
            .expect("<p>");

        let ua = parse_stylesheet("p { color: #ff0000 !important }");
        let author = parse_stylesheet("p { color: #0000ff !important }");
        let sheets = [(Origin::UserAgent, &ua), (Origin::Author, &author)];
        let ctx = EmContext { parent_font_size: 16.0, root_font_size: 16.0 };

        let mut style = ComputedStyle::initial();
        let marks = [0; 2]; // two selectors of one part
        cascade(&Subject::new(&doc, p), &sheets, &marks, ctx, &mut FontFamilies::new(), &mut style);
        assert_eq!(style.color, Rgba { r: 255, g: 0, b: 0, a: 255 });
    }
}
