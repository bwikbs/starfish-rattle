// Ported from starfish-rs crates/style/src/hints.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The declarations of an element's own attributes: `style`, and the presentational hints of the HTML
//! standard, "Rendering", such as `width` or `<font color>`.
//!
//! The value of a hint is read into a number, a color or a word of a list here, and only that becomes CSS.
//! So a value such as `red;position:fixed` adds no declaration.

use starfish_css::{Component, Declaration, Media, Specificity, Value, color, parse_components, parse_declarations};
use starfish_dom::{Document, NodeId};

use crate::cascade::{Origin, OwnDecls};
use crate::computed::Length;
use crate::matching::Subject;
use crate::properties::in_range;
use crate::svg::{INHERITED, transform_attribute};
use crate::values::{Units, is_negative, length, number};

/// The presentational attributes that `element` has. Only these reach [`hint`], because siblings share a
/// style by comparing them.
pub(crate) fn attributes<'a>(doc: &'a Document, element: NodeId, tag: &str) -> Vec<(&'static str, &'a str)> {
    let names: &[&'static str] = match tag {
        "body" => &["bgcolor", "text"],
        "div" | "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => &["align"],
        "font" => &["color", "size", "face"],
        "img" | "object" => &["width", "height", "border", "hspace", "vspace", "align"],
        "embed" => &["width", "height", "hspace", "vspace", "align"],
        "iframe" => &["width", "height", "frameborder", "align"],
        "video" => &["width", "height"],
        "svg" => &[
            "width",
            "height",
            "color",
            "display",
            "visibility",
            "opacity",
            "fill",
            "fill-opacity",
            "fill-rule",
            "stroke",
            "stroke-opacity",
            "stroke-width",
            "stroke-linecap",
            "stroke-linejoin",
            "stroke-miterlimit",
            "transform",
        ],
        // shortcut: outside of an `<svg>` they count too, and those of the `<a>` in one do not: more to look up for
        // each link; tell what is in one when a page needs it.
        "g" | "path" | "rect" | "circle" | "ellipse" | "line" | "polyline" | "polygon" | "use" | "symbol" => &[
            "color",
            "display",
            "visibility",
            "opacity",
            "overflow",
            "fill",
            "fill-opacity",
            "fill-rule",
            "stroke",
            "stroke-opacity",
            "stroke-width",
            "stroke-linecap",
            "stroke-linejoin",
            "stroke-miterlimit",
            "transform",
        ],
        "table" => &["width", "height", "bgcolor", "align", "border", "cellspacing", "rules"],
        "thead" | "tbody" | "tfoot" | "tr" => &["height", "bgcolor", "align", "valign"],
        "td" | "th" => &["width", "height", "bgcolor", "align", "valign", "nowrap"],
        "col" | "colgroup" => &["width"],
        "ul" | "ol" | "li" => &["type"],
        _ => &[],
    };
    let mut out = Vec::new();
    for &name in names {
        if let Some(value) = doc.get_attribute(element, name) {
            out.push((name, value));
        }
    }
    if matches!(tag, "td" | "th") {
        // The parser puts no more than a row and its group between a cell and its table.
        let mut around = doc.parent(element);
        for _ in 0..3 {
            let Some(table) = around.filter(|n| doc.tag_name(*n) != Some("table")) else { break };
            around = doc.parent(table);
        }
        for (name, of_table) in [("border", "cell-border"), ("rules", "cell-rules"), ("cellpadding", "cellpadding")] {
            if let Some(value) = around.and_then(|table| doc.get_attribute(table, name)) {
                out.push((of_table, value));
            }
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
            // Read as `font-family` alone, never as part of a list of declarations.
            "face" => hints.push(Declaration {
                name: "font-family".to_string(),
                value: Value { raw: value.to_string(), components: Vec::new() },
                important: false,
            }),
            // The same words as in a sheet, so what else is in `value` makes it invalid.
            "display" | "visibility" | "opacity" | "overflow" => hints.extend(svg_property(name, value)),
            name if INHERITED.contains(&name) => hints.extend(svg_property(name, value)),
            "color" if subject.tag != "font" => hints.extend(svg_property(name, value)),
            "transform" => hints.extend(transform_attribute(value).and_then(|m| {
                let numbers = m.map(|v| v.to_string()).join(",");
                svg_property(name, &format!("matrix({numbers})"))
            })),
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

/// A presentation attribute of SVG, which is as the property but for `!important`.
fn svg_property(name: &str, value: &str) -> Option<Declaration> {
    let read = || Value { raw: value.to_string(), components: parse_components(value) };
    (value.len() <= MAX_SVG_VALUE).then(|| Declaration { name: name.to_string(), value: read(), important: false })
}

/// The CSS of one attribute, `None` if its value is invalid.
fn hint(tag: &str, name: &str, value: &str) -> Option<String> {
    Some(match name {
        "width" | "height" if tag == "svg" => {
            // A negative one is none. But as in Chrome, one in a function has to be so whatever the units
            // are: with these, all that hangs on them is NaN, which is 0 as a length.
            let units = Units::new(f32::NAN, f32::NAN, &Media { width: f32::NAN, height: f32::NAN });
            match svg_size(value, &units) {
                Some((c, _)) if is_negative(&c) => return None,
                Some((_, Length::Px(v) | Length::Percent(v))) if v < 0.0 => return None,
                Some((c, _)) => match number(&c) {
                    Some(px) => format!("{name}: {px}px"),
                    None => format!("{name}: {value}"),
                },
                None => format!("{name}: 100%"),
            }
        }
        "width" | "height" => {
            let size = dimension(value)?;
            // HTML, "maps to the dimension property (ignoring zero)".
            let needs_size = matches!(tag, "td" | "th") || tag == "table" && name == "width";
            if needs_size && matches!(size.as_str(), "0px" | "0%") {
                return None;
            }
            format!("{name}: {size}")
        }
        "hspace" => {
            let v = dimension(value)?;
            format!("margin-left: {v}; margin-right: {v}")
        }
        "vspace" => {
            let v = dimension(value)?;
            format!("margin-top: {v}; margin-bottom: {v}")
        }
        // shortcut: `outset` and `inset`, with the colors that Chrome makes of black; add these styles for texts of other
        // colors, and for a table with a `border-color`.
        "border" if tag == "table" => format!(
            "border-style: solid; border-width: {}px; border-color: #a8a8a8 #545454 #545454 #a8a8a8",
            table_border(value)
        ),
        "cell-border" if table_border(value) > 0 => {
            "border: 1px solid; border-color: #545454 #a8a8a8 #a8a8a8 #545454".to_string()
        }
        "rules" => {
            keyword(value, &RULES)?;
            "border-collapse: collapse".to_string()
        }
        // shortcut: no line between the groups of rows for `groups`; it is the only one that is not in the cells.
        "cell-rules" => {
            let width = match keyword(value, &RULES)? {
                "all" => "1px",
                "rows" => "1px 0",
                "cols" => "0 1px",
                _ => "0",
            };
            format!("border: 1px solid; border-width: {width}")
        }
        "border" => format!("border: {}px solid", integer(value).unwrap_or(0)),
        // Only the integer 0, and what is none.
        "frameborder" => {
            let size = value.trim_start_matches(is_space);
            if integer(size.strip_prefix('-').unwrap_or(size)).unwrap_or(0) > 0 {
                return None;
            }
            "border-width: 0".to_string()
        }
        "cellpadding" => format!("padding: {}px", integer(value).unwrap_or(0)),
        "cellspacing" => format!("border-spacing: {}px", integer(value)?),
        "nowrap" => "white-space: nowrap".to_string(),
        "valign" => {
            let word = keyword(trim(value), &["top", "middle", "center", "bottom", "baseline"])?;
            format!("vertical-align: {}", if word == "center" { "middle" } else { word })
        }
        // shortcut: the other values align the box in its line; add them with `vertical-align`.
        "align" if matches!(tag, "img" | "iframe" | "embed" | "object") => {
            format!("float: {}", keyword(value, &["left", "right"])?)
        }
        "align" if tag == "table" => match keyword(trim(value), &["left", "right", "center"])? {
            "center" => "margin-left: auto; margin-right: auto".to_string(),
            side => format!("float: {side}"),
        },
        "align" => {
            let word = match keyword(trim(value), &["left", "right", "center", "middle", "justify"])? {
                "middle" => "center",
                word => word,
            };
            // The blocks inside a <div>, <p> or cell align too, but not those in a heading, as in Chrome.
            let blocks = !tag.starts_with('h') && word != "justify";
            format!("text-align: {}{word}", if blocks { "-webkit-" } else { "" })
        }
        "bgcolor" => format!("background-color: {}", legacy_color(value)?),
        "text" | "color" => format!("color: {}", legacy_color(value)?),
        "size" => format!("font-size: {}", font_size(value)?),
        // shortcut: `a`, `A`, `i` and `I` are ignored; add them with their values of `ListStyleType`.
        "type" if tag != "ul" && value == "1" => "list-style-type: decimal".to_string(),
        "type" if tag != "ol" => {
            format!("list-style-type: {}", keyword(value, &["disc", "circle", "square", "none"])?)
        }
        _ => return None,
    })
}

const RULES: [&str; 5] = ["none", "groups", "rows", "cols", "all"];

/// The width of a `<table border>`, which is 1 if it has no number.
fn table_border(value: &str) -> u32 {
    integer(value).unwrap_or(1)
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

/// The longest attribute of SVG that is read, in bytes, but for the data of a shape.
pub(crate) const MAX_SVG_VALUE: usize = 1024;

/// The `width` or `height` of an `<svg>` as it is and as a length: a number is in px.
// shortcut: `var()` and `env()` are invalid here, and Chrome reads them; add them when a page needs it.
fn svg_size(value: &str, units: &Units) -> Option<(Component, Length)> {
    // Layout reads it again and again.
    if value.len() > MAX_SVG_VALUE {
        return None;
    }
    let mut components = parse_components(value);
    let c = components.pop().filter(|_| components.is_empty())?;
    let size = number(&c).map(Length::Px).or_else(|| length(&c, units))?;
    Some((c, size))
}

/// The natural size in px that the `width` or `height` of an `<svg>` gives, whose font is `em` large, and that
/// of the root `rem`. `None` for one with a percentage or that is invalid. As in Chrome, a negative one is 0,
/// but no hint.
pub fn svg_length(value: &str, em: f32, rem: f32, (width, height): (f32, f32)) -> Option<f32> {
    match svg_size(value, &Units::new(em, rem, &Media { width, height }))?.1 {
        Length::Px(px) => Some(px.max(0.0)),
        _ => None,
    }
}

/// `x`, `r` and the like of a shape, `None` if it is invalid. The units of the viewport are 0.
// shortcut: Chrome reads `var()` here, too, and these properties in a sheet; add them when a page needs it.
pub fn svg_coordinate(value: &str, em: f32, rem: f32) -> Option<Length> {
    Some(svg_size(value, &Units::new(em, rem, &Media { width: 0.0, height: 0.0 }))?.1)
}

/// HTML, "rules for parsing non-negative integers". `None` also for one that is too large.
pub fn integer(value: &str) -> Option<u32> {
    let value = value.trim_start_matches(is_space);
    let value = value.strip_prefix('+').unwrap_or(value);
    value[..digits(value)].parse().ok()
}

/// HTML, "rules for parsing a legacy font size": `1` to `7`, or a difference from 3.
fn font_size(value: &str) -> Option<&'static str> {
    let value = value.trim_start_matches(is_space);
    let number = |s: &str| s[..digits(s)].parse::<u32>().ok();
    let size = if let Some(more) = value.strip_prefix('+') {
        number(more)?.saturating_add(3)
    } else if let Some(less) = value.strip_prefix('-') {
        3_u32.saturating_sub(number(less)?)
    } else {
        number(value)?
    };
    let sizes = ["x-small", "small", "medium", "large", "x-large", "xx-large", "xxx-large"];
    Some(sizes[size.clamp(1, 7) as usize - 1])
}

/// HTML, "rules for parsing a legacy color value", as `#rrggbb`. What is no color is read as one anyway,
/// so only an empty value and `transparent` give none.
pub(crate) fn legacy_color(value: &str) -> Option<String> {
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
