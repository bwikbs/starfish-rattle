// Ported from starfish-rs crates/style/src/hints.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The declarations of an element's own attributes: `style`, and the presentational hints of the HTML
//! standard, "Rendering", such as `width` or `<font color>`.
//!
//! The value of a hint is read into a number, a color or a word of a list here, and only that becomes CSS.
//! So a value such as `red;position:fixed` adds no declaration.

use starfish_css::{Declaration, Specificity, Value, color, parse_declarations};
use starfish_dom::{Document, NodeId};

use crate::cascade::{Origin, OwnDecls};
use crate::matching::Subject;
use crate::properties::in_range;

/// The presentational attributes that `element` has. Only these reach [`hint`], because siblings share a
/// style by comparing them.
pub(crate) fn attributes<'a>(doc: &'a Document, element: NodeId, tag: &str) -> Vec<(&'static str, &'a str)> {
    let names: &[&'static str] = match tag {
        "a" => &["href"],
        "body" => &["bgcolor", "text"],
        "div" | "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => &["align"],
        "font" => &["color", "size", "face"],
        "img" => &["width", "height", "border", "hspace", "vspace", "align"],
        "ul" | "ol" | "li" => &["type"],
        _ => &[],
    };
    let mut out = Vec::new();
    for &name in names {
        if let Some(value) = doc.get_attribute(element, name) {
            // Where a link goes does not count, so that links next to each other share a style.
            out.push((name, if name == "href" { "" } else { value }));
        }
    }
    out
}

/// What `style` and the presentational attributes declare.
pub(crate) fn own_declarations(subject: &Subject) -> Vec<OwnDecls> {
    let mut out = Vec::new();
    let mut hints = Vec::new();
    for &(name, value) in &subject.hints {
        match name {
            // shortcut: in place of the UA rule `a[href]`; move it to ua.rs with attribute selectors.
            "href" => out.push(OwnDecls {
                origin: Origin::UserAgent,
                specificity: Specificity { a: 0, b: 1, c: 1 },
                declarations: parse_declarations("color: #0000ee; text-decoration: underline"),
            }),
            // Read as `font-family` alone, never as part of a list of declarations.
            "face" => hints.push(Declaration {
                name: "font-family".to_string(),
                value: Value { raw: value.to_string(), components: Vec::new() },
                important: false,
            }),
            _ => hints.extend(parse_declarations(&hint(subject.tag, name, value).unwrap_or_default())),
        }
    }
    // Before every rule of the page (HTML, "presentational hints").
    let specificity = Specificity { a: 0, b: 0, c: 0 };
    out.push(OwnDecls { origin: Origin::Author, specificity, declarations: hints });
    if let Some(style) = subject.style {
        // Above every selector (CSS Style Attributes, "Cascading Order").
        let specificity = Specificity { a: u32::MAX, b: 0, c: 0 };
        out.push(OwnDecls { origin: Origin::Author, specificity, declarations: parse_declarations(style) });
    }
    out
}

/// The CSS of one attribute, `None` if its value is invalid.
fn hint(tag: &str, name: &str, value: &str) -> Option<String> {
    Some(match name {
        "width" | "height" => format!("{name}: {}", dimension(value)?),
        "hspace" => {
            let v = dimension(value)?;
            format!("margin-left: {v}; margin-right: {v}")
        }
        "vspace" => {
            let v = dimension(value)?;
            format!("margin-top: {v}; margin-bottom: {v}")
        }
        "border" => format!("border: {}px solid", integer(value).unwrap_or(0)),
        // shortcut: the other values align the image in its line; add them with `vertical-align`.
        "align" if tag == "img" => format!("float: {}", keyword(value, &["left", "right"])?),
        // shortcut: only the text, while blocks inside a <div> or <p> align too; needs a value of its own
        // in `TextAlign`.
        "align" => match keyword(trim(value), &["left", "right", "center", "middle", "justify"])? {
            "middle" => "text-align: center".to_string(),
            word => format!("text-align: {word}"),
        },
        "bgcolor" => format!("background-color: {}", legacy_color(value)?),
        "text" | "color" => format!("color: {}", legacy_color(value)?),
        "size" => format!("font-size: {}px", font_size(value)?),
        // shortcut: `a`, `A`, `i` and `I` are ignored; add them with their values of `ListStyleType`.
        "type" if tag != "ul" && value == "1" => "list-style-type: decimal".to_string(),
        "type" if tag != "ol" => {
            format!("list-style-type: {}", keyword(value, &["disc", "circle", "square", "none"])?)
        }
        _ => return None,
    })
}

/// The one of `words` that `value` is, in any case.
fn keyword(value: &str, words: &[&'static str]) -> Option<&'static str> {
    words.iter().find(|w| value.eq_ignore_ascii_case(w)).copied()
}

fn is_space(c: char) -> bool {
    c.is_ascii_whitespace()
}

fn trim(value: &str) -> &str {
    value.trim_matches(is_space)
}

/// How many bytes of digits `s` starts with.
fn digits(s: &str) -> usize {
    s.bytes().take_while(|b| b.is_ascii_digit()).count()
}

/// HTML, "rules for parsing dimension values": `200`, `1.5px` or `50%`, and whatever follows is ignored.
fn dimension(value: &str) -> Option<String> {
    let value = value.trim_start_matches(is_space);
    let mut len = digits(value);
    if len == 0 {
        return None;
    }
    if value[len..].starts_with('.') {
        len += 1 + digits(&value[len + 1..]);
    }
    let number = in_range(value[..len].parse::<f32>().ok()?);
    let unit = if value[len..].starts_with('%') { "%" } else { "px" };
    Some(format!("{number}{unit}"))
}

/// HTML, "rules for parsing non-negative integers". `None` also for one that is too large.
fn integer(value: &str) -> Option<u32> {
    let value = value.trim_start_matches(is_space);
    let value = value.strip_prefix('+').unwrap_or(value);
    value[..digits(value)].parse().ok()
}

/// HTML, "rules for parsing a legacy font size", in px: `1` to `7`, or a difference from 3.
// shortcut: px instead of the words `x-small` to `xxx-large`, which depend on the family in browsers;
// upgrade when `font-size` knows them.
fn font_size(value: &str) -> Option<u32> {
    let value = value.trim_start_matches(is_space);
    let number = |s: &str| s[..digits(s)].parse::<u32>().ok();
    let size = if let Some(more) = value.strip_prefix('+') {
        number(more)?.saturating_add(3)
    } else if let Some(less) = value.strip_prefix('-') {
        3_u32.saturating_sub(number(less)?)
    } else {
        number(value)?
    };
    let sizes = [10, 13, 16, 18, 24, 32, 48];
    Some(sizes[size.clamp(1, 7) as usize - 1])
}

/// HTML, "rules for parsing a legacy color value", as `#rrggbb`. What is no color is read as one anyway,
/// so only an empty value and `transparent` give none.
fn legacy_color(value: &str) -> Option<String> {
    if value.is_empty() {
        return None;
    }
    let value = trim(value);
    let name = value.to_ascii_lowercase();
    if name == "transparent" {
        return None;
    }
    let short = value.strip_prefix('#').filter(|body| body.len() == 3).and_then(color::parse_hex);
    if let Some(c) = color::named(&name).or(short) {
        return Some(format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b));
    }
    // The limit is 128 characters, with the `#`.
    let (rest, limit) = value.strip_prefix('#').map_or((value, 128), |rest| (rest, 127));
    let mut digits: Vec<u8> = Vec::new();
    for c in rest.chars().take(limit) {
        digits.push(c.to_digit(16).unwrap_or(0) as u8);
        if c > '\u{ffff}' {
            digits.push(0);
        }
    }
    digits.truncate(limit);
    while digits.is_empty() || digits.len() % 3 != 0 {
        digits.push(0);
    }
    let len = digits.len() / 3;
    let start = len.saturating_sub(8);
    let mut parts = [&digits[start..len], &digits[len + start..2 * len], &digits[2 * len + start..]];
    while parts[0].len() > 2 && parts.iter().all(|p| p[0] == 0) {
        parts = parts.map(|p| &p[1..]);
    }
    let [r, g, b] = parts.map(|p| if p.len() == 1 { p[0] } else { p[0] * 16 + p[1] });
    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use starfish_dom::{Attr, NodeKind};

    /// No UA rule competes with a link's yet, so only this shows that it is as strong as `a[href]`.
    #[test]
    fn a_link_has_the_specificity_of_its_selector() {
        let mut doc = Document::new();
        let a = doc.create_element("a");
        if let NodeKind::Element(e) = &mut doc.node_mut(a).kind {
            e.attrs.push(Attr { name: "href".to_string(), value: "x".to_string() });
        }
        let own = own_declarations(&Subject::new(&doc, a));
        assert!(own[0].origin == Origin::UserAgent);
        assert_eq!(own[0].specificity, Specificity { a: 0, b: 1, c: 1 });
    }
}
