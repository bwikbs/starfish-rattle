// Ported from starfish-rs crates/style/src/properties.rs @ 1a56606 (MIT, Copyright (c) 2026 bwikbs).
//! The background, `border-radius` and `box-shadow`.

use std::rc::Rc;

use starfish_css::{Component, Rgba, Value, parse_components};

use crate::computed::{BoxShadow, ComputedStyle, GradientLine, GradientStop, Length, LinearGradient};
use crate::properties::{
    as_color, auto, four_sides, in_range, is_current_color, is_math, is_negative, is_word, length_pct, set, single,
};

/// What waits for the final `color`.
#[derive(Default)]
pub(crate) struct Pending {
    /// `box-shadow` has no color of its own.
    pub shadow_is_current_color: bool,
}

/// The most stops of a gradient. Each element with a gradient has its own list.
// shortcut: the stops after these are left out; raise it, or share the lists, if a page needs more.
const MAX_STOPS: usize = 64;

/// The longest gradient, in bytes, and the longest `background`, in components. Each element that a
/// declaration applies to reads it again.
// shortcut: a longer one is not read; raise them, or parse once as for `font-family`, if a page needs more.
const MAX_GRADIENT: usize = 1024;
const MAX_BACKGROUND: usize = 256;

const TRANSPARENT: Rgba = Rgba { r: 0, g: 0, b: 0, a: 0 };

/// Applies `name` if it is one of these properties. `em` and `rem` are in px.
pub(crate) fn apply(
    style: &mut ComputedStyle,
    name: &str,
    value: &Value,
    em: f32,
    rem: f32,
    pending: &mut Pending,
) {
    let comps = &value.components[..];
    match name {
        "background-color" => set(&mut style.background_color, as_color(comps)),
        "background-image" => {
            let image = match comps {
                [c] if is_word(c, "none") => Some(None),
                [Component::Function { name, raw_args }] if name == "linear-gradient" => {
                    gradient_of(raw_args, em, rem).map(Some)
                }
                _ => None,
            };
            set(&mut style.background_image, image.map(|g| g.map(Rc::new)));
        }
        "background" => {
            if let Some((color, image)) = background_of(comps, em, rem) {
                style.background_color = color.unwrap_or(TRANSPARENT);
                style.background_image = image.map(Rc::new);
            }
        }
        "border-radius" => {
            let radius = |c: &Component| length_pct(c, em, rem).filter(|_| !is_negative(c));
            set(&mut style.border_radius, four_sides(comps, radius));
        }
        "box-shadow" => {
            let none = |c: &Component| ["none", "initial", "unset"].iter().any(|word| is_word(c, word));
            if matches!(comps, [c] if none(c)) {
                style.box_shadow = None;
            } else if let Some((shadow, is_current_color)) = shadow_of(comps, em, rem) {
                pending.shadow_is_current_color = is_current_color;
                style.box_shadow = Some(shadow);
            }
        }
        _ => {}
    }
}

/// The color and the gradient of `background`. A valid value with an image that is not drawn has only its
/// color. Without one it is dropped, so that the fallback before it stays.
fn background_of(comps: &[Component], em: f32, rem: f32) -> Option<(Option<Rgba>, Option<LinearGradient>)> {
    if comps.len() > MAX_BACKGROUND {
        return None;
    }
    let mut layers = comps.split(|c| *c == Component::Comma);
    let mut layer = layer_of(layers.next()?, em, rem)?;
    for next in layers {
        // Only the last layer may have a color.
        if layer.color.is_some() {
            return None;
        }
        let lost = layer.lost || layer.gradient.is_some();
        layer = layer_of(next, em, rem)?;
        layer.lost |= lost || layer.gradient.is_some();
        layer.gradient = None;
    }
    if layer.lost && layer.color.is_none() {
        return None;
    }
    Some((layer.color, layer.gradient))
}

#[derive(Default)]
struct Layer {
    color: Option<Rgba>,
    gradient: Option<LinearGradient>,
    /// Whether there is an image that is not drawn.
    lost: bool,
}

/// `<image> || <position> [/ <size>]? || <repeat> || <attachment> || <box> || <box> || <color>`.
fn layer_of(comps: &[Component], em: f32, rem: f32) -> Option<Layer> {
    if comps.is_empty() {
        return None;
    }
    let mut layer = Layer::default();
    let (mut image, mut position, mut repeat, mut attachment) = (false, false, false, false);
    let (mut boxes, mut text) = (0, false);
    // Whether the image is where one that fills the box is.
    let mut fills = true;
    let mut rest = comps;
    while let Some(c) = rest.first() {
        let mut len = 1;
        if layer.color.is_none() && let Component::Color(rgba) = c {
            layer.color = Some(*rgba);
        } else if !image && is_word(c, "none") {
            image = true;
        } else if !image && let Component::Function { name, raw_args } = c && name == "linear-gradient" {
            image = true;
            // shortcut: an invalid one passes too, as `gradient_of` does not tell it from one that it can't read.
            layer.gradient = gradient_of(raw_args, em, rem);
            layer.lost = layer.gradient.is_none();
        } else if !image && is_other_image(c) {
            image = true;
            layer.lost = true;
        } else if !position && let Some(n) = position_len(rest) {
            (position, len) = (true, n);
            fills &= is_whole_box(&rest[..n]);
        } else if !repeat && let Some(n) = repeat_len(rest) {
            // An image as large as the box repeats only under the border, where M2 draws none.
            (repeat, len) = (true, n);
        } else if !attachment && ["scroll", "fixed", "local"].iter().any(|word| is_word(c, word)) {
            attachment = true;
            fills &= !is_word(c, "fixed");
        } else if boxes == 0 && let [a, b, ..] = rest && is_word(a, "padding-box") && is_word(b, "border-box") {
            // The initial values.
            (boxes, len) = (2, 2);
        } else if boxes < 2 && ["border-box", "padding-box", "content-box"].iter().any(|word| is_word(c, word)) {
            boxes += 1;
            fills = false;
        } else if boxes < 2 && !text && is_word(c, "text") {
            boxes += 1;
            text = true;
            fills = false;
        } else {
            return None;
        }
        rest = &rest[len..];
    }
    if !fills && layer.gradient.is_some() {
        layer.gradient = None;
        layer.lost = true;
    }
    Some(layer)
}

// shortcut: the arguments are not checked, so `url()` and `radial-gradient(x)` pass; check them with
// each image that gets drawn.
fn is_other_image(c: &Component) -> bool {
    let Component::Function { name, .. } = c else { return false };
    let name = name.strip_prefix("-webkit-").unwrap_or(name);
    matches!(name, "url" | "image-set" | "cross-fade" | "gradient" | "paint")
        || ["linear-gradient", "radial-gradient", "conic-gradient"].iter().any(|kind| name.ends_with(kind))
}

/// How many components at the start of `comps` are of a kind, at most `most`.
fn run(comps: &[Component], most: usize, of_kind: impl Fn(&Component) -> bool) -> usize {
    comps.iter().take(most).take_while(|c| of_kind(c)).count()
}

fn repeat_len(comps: &[Component]) -> Option<usize> {
    let first = comps.first()?;
    if is_word(first, "repeat-x") || is_word(first, "repeat-y") {
        return Some(1);
    }
    let len = run(comps, 2, |c| ["repeat", "space", "round", "no-repeat"].iter().any(|word| is_word(c, word)));
    (len > 0).then_some(len)
}

// shortcut: `vw` and the other units that `length_pct` does not know make the declaration invalid; they
// pass once it knows them.
fn is_length(c: &Component) -> bool {
    length_pct(c, 0.0, 0.0).is_some() || is_math(c)
}

fn is_slash(c: &Component) -> bool {
    matches!(c, Component::Raw(text) if text == "/")
}

/// Whether a gradient with the valid `<position> [/ <size>]?` is as large as the box and not moved. A
/// percentage moves it by none of the space that it leaves.
fn is_whole_box(comps: &[Component]) -> bool {
    let mut parts = comps.split(is_slash);
    let moves = |c: &Component| is_math(c) || matches!(length_pct(c, 1.0, 1.0), Some(Length::Px(v)) if v != 0.0);
    let is_whole = |c: &Component| match length_pct(c, 1.0, 1.0) {
        Some(size) => size == Length::Percent(100.0),
        None => !is_math(c),
    };
    !parts.next().is_some_and(|position| position.iter().any(moves))
        && parts.next().is_none_or(|size| size.iter().all(is_whole))
}

/// The orders of a horizontal word, a vertical one, `center` and a length in a position.
const POSITIONS: &str = "H V C L HV VH HC CH VC CV CC HL LV CL LC LL HLV VLH HVL VHL CVL CHL HLC VLC HLVL VLHL";

/// The length of `<position> [/ <size>]?` at the start of `comps`.
fn position_len(comps: &[Component]) -> Option<usize> {
    let mut kinds = String::new();
    for c in comps.iter().take(5) {
        kinds.push(match c {
            _ if is_word(c, "left") || is_word(c, "right") => 'H',
            _ if is_word(c, "top") || is_word(c, "bottom") => 'V',
            _ if is_word(c, "center") => 'C',
            _ if is_length(c) => 'L',
            _ => break,
        });
    }
    if !POSITIONS.split(' ').any(|p| p == kinds) {
        return None;
    }
    let len = kinds.len();
    if !comps.get(len).is_some_and(is_slash) {
        return Some(len);
    }
    let size = &comps[len + 1..];
    let words = run(size, 1, |c| is_word(c, "cover") || is_word(c, "contain"));
    let lengths = run(size, 2, |c| auto(c).is_some() || (is_length(c) && !is_negative(c)));
    let size_len = words.max(lengths);
    (size_len > 0).then_some(len + 1 + size_len)
}

/// `[<angle> | to <side or corner>]? , <stop> , <stop>..`
// shortcut: `currentcolor`, a hint such as `red, 30%, blue`, `in oklab` and a single stop without two
// positions make the gradient invalid; add each when a page needs it.
fn gradient_of(raw_args: &str, em: f32, rem: f32) -> Option<LinearGradient> {
    if raw_args.len() > MAX_GRADIENT {
        return None;
    }
    let comps = parse_components(raw_args);
    let mut parts = comps.split(|c| *c == Component::Comma).peekable();
    let mut line = GradientLine::Angle(180.0);
    if let Some(l) = parts.peek().and_then(|part| line_of(part)) {
        line = l;
        parts.next();
    }
    let mut stops = Vec::new();
    for part in parts {
        let [Component::Color(color), places @ ..] = part else { return None };
        let place = |c: &Component| length_pct(c, em, rem);
        match places {
            [] => stops.push(GradientStop { color: *color, pos: None }),
            [a] => stops.push(GradientStop { color: *color, pos: Some(place(a)?) }),
            [a, b] => {
                stops.push(GradientStop { color: *color, pos: Some(place(a)?) });
                stops.push(GradientStop { color: *color, pos: Some(place(b)?) });
            }
            _ => return None,
        }
    }
    stops.truncate(MAX_STOPS);
    stops.shrink_to_fit();
    (stops.len() >= 2).then_some(LinearGradient { line, stops })
}

fn line_of(part: &[Component]) -> Option<GradientLine> {
    let [to, sides @ ..] = part else { return None };
    if !is_word(to, "to") {
        return single(part, angle_of).map(GradientLine::Angle);
    }
    let one_of = |a: &str, b: &str| sides.iter().position(|c| is_word(c, a) || is_word(c, b));
    let right = one_of("left", "right").map(|i| is_word(&sides[i], "right"));
    let bottom = one_of("top", "bottom").map(|i| is_word(&sides[i], "bottom"));
    match (sides.len(), right, bottom) {
        (1, None, Some(bottom)) => Some(GradientLine::Angle(if bottom { 180.0 } else { 0.0 })),
        (1, Some(right), None) => Some(GradientLine::Angle(if right { 90.0 } else { 270.0 })),
        (2, Some(right), Some(bottom)) => Some(GradientLine::Corner { right, bottom }),
        _ => None,
    }
}

/// In degrees. Only 0 may lack a unit.
fn angle_of(c: &Component) -> Option<f32> {
    let (value, unit) = match c {
        Component::Dimension { value, unit } => (in_range(*value), unit.as_str()),
        Component::Number(n) if *n == 0.0 => (0.0, "deg"),
        _ => return None,
    };
    Some(in_range(match unit {
        "deg" => value,
        "grad" => value * 360.0 / 400.0,
        "rad" => value.to_degrees(),
        "turn" => value * 360.0,
        _ => return None,
    }))
}

/// `<color>? && <length>{2,4}`, and whether its color is currentColor, for [`finish`] to fill in.
// shortcut: `inset` and a list are invalid; upgrade when `ComputedStyle` has them.
fn shadow_of(comps: &[Component], em: f32, rem: f32) -> Option<(BoxShadow, bool)> {
    let color = |c: &Component| match c {
        Component::Color(rgba) => Some(Some(*rgba)),
        _ => is_current_color(c).map(|()| None),
    };
    let (color, lengths) = match comps {
        [c, rest @ ..] if let Some(rgba) = color(c) => (rgba, rest),
        [rest @ .., c] if let Some(rgba) = color(c) => (rgba, rest),
        _ => (None, comps),
    };
    if !(2..=4).contains(&lengths.len()) || lengths.get(2).is_some_and(is_negative) {
        return None;
    }
    let mut px = [0.0; 4];
    for (slot, c) in px.iter_mut().zip(lengths) {
        let Some(Length::Px(v)) = length_pct(c, em, rem) else { return None };
        *slot = v;
    }
    let [offset_x, offset_y, blur, spread] = px;
    let shadow = BoxShadow { offset_x, offset_y, blur, spread, color: color.unwrap_or(TRANSPARENT) };
    Some((shadow, color.is_none()))
}

/// Runs after all declarations of the element.
pub(crate) fn finish(style: &mut ComputedStyle, pending: &Pending) {
    if pending.shadow_is_current_color && let Some(shadow) = &mut style.box_shadow {
        shadow.color = style.color;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shadow_without_a_color_has_the_final_one() {
        let color = Rgba { r: 1, g: 2, b: 3, a: 4 };
        let mut style = ComputedStyle::initial();
        let shadow = BoxShadow { offset_x: 1.0, offset_y: 1.0, blur: 0.0, spread: 0.0, color: style.color };
        style.box_shadow = Some(shadow);
        style.color = color;
        finish(&mut style, &Pending::default());
        assert_eq!(style.box_shadow, Some(shadow));
        finish(&mut style, &Pending { shadow_is_current_color: true });
        assert_eq!(style.box_shadow, Some(BoxShadow { color, ..shadow }));
    }
}
