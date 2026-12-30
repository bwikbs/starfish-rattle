//! The properties of SVG, and what its attributes share with them.

use std::rc::Rc;

use starfish_css::{Component, Rgba, Value, parse_components};

use crate::computed::{ComputedStyle, Length};
use crate::effects::angle_of;
use crate::hints::MAX_SVG_VALUE;
use crate::properties::{color_or_current, in_range, is_word, one_of, opacity_of, set, single};
use crate::values::{Units, length, number, positive_length, positive_number};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SvgPaint {
    None,
    /// The `color` of the shape, not of the element that says so.
    CurrentColor,
    Color(Rgba),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineCap {
    Butt,
    Round,
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineJoin {
    Miter,
    Round,
    Bevel,
}

/// `a b c d e f` of `matrix()`.
pub type Matrix = [f32; 6];

/// What an element itself declares. `None` is what it inherits, which hangs on the `<use>` it is shown by.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SvgStyle {
    pub fill: Option<SvgPaint>,
    pub fill_opacity: Option<f32>,
    /// `fill-rule`.
    pub even_odd: Option<bool>,
    pub stroke: Option<SvgPaint>,
    pub stroke_opacity: Option<f32>,
    /// In user units.
    pub stroke_width: Option<f32>,
    pub cap: Option<LineCap>,
    pub join: Option<LineJoin>,
    pub miter_limit: Option<f32>,
    /// Not inherited.
    pub transform: Option<Matrix>,
    /// `ComputedStyle::translate`. Here, as few elements have one, and a style is to be small.
    pub(crate) translate: Option<[Length; 2]>,
}

impl SvgStyle {
    pub fn initial() -> SvgStyle {
        let black = Rgba { r: 0, g: 0, b: 0, a: 255 };
        SvgStyle {
            fill: Some(SvgPaint::Color(black)),
            fill_opacity: Some(1.0),
            even_odd: Some(false),
            stroke: Some(SvgPaint::None),
            stroke_opacity: Some(1.0),
            stroke_width: Some(1.0),
            cap: Some(LineCap::Butt),
            join: Some(LineJoin::Miter),
            miter_limit: Some(4.0),
            transform: None,
            translate: None,
        }
    }
}

/// Those that are inherited.
pub(crate) const INHERITED: [&str; 9] = [
    "fill",
    "fill-opacity",
    "fill-rule",
    "stroke",
    "stroke-opacity",
    "stroke-width",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
];

/// Applies one of these properties. Returns whether it took the value.
pub(crate) fn apply(style: &mut ComputedStyle, name: &str, value: &Value, units: &Units) -> bool {
    let comps = &value.components[..];
    let mut own = style.svg.as_deref().copied().unwrap_or_default();
    let taken = match name {
        "fill" => set(&mut own.fill, paint_of(comps).map(Some)),
        "fill-opacity" => set(&mut own.fill_opacity, single(comps, |c| opacity_of(c, units)).map(Some)),
        "fill-rule" => set(&mut own.even_odd, one_of(comps, &[("nonzero", false), ("evenodd", true)]).map(Some)),
        "stroke" => set(&mut own.stroke, paint_of(comps).map(Some)),
        "stroke-opacity" => set(&mut own.stroke_opacity, single(comps, |c| opacity_of(c, units)).map(Some)),
        "stroke-width" => set(&mut own.stroke_width, single(comps, |c| width_of(c, units)).map(Some)),
        "stroke-linecap" => {
            let words = [("butt", LineCap::Butt), ("round", LineCap::Round), ("square", LineCap::Square)];
            set(&mut own.cap, one_of(comps, &words).map(Some))
        }
        "stroke-linejoin" => {
            let words = [("miter", LineJoin::Miter), ("round", LineJoin::Round), ("bevel", LineJoin::Bevel)];
            set(&mut own.join, one_of(comps, &words).map(Some))
        }
        "stroke-miterlimit" => set(&mut own.miter_limit, single(comps, positive_number).map(Some)),
        "transform" | "-webkit-transform" => {
            let Some((translate, matrix)) = transform_of(value, units) else { return false };
            own.translate = translate;
            // shortcut: an `<svg>` and what is in it do not heed the one with the prefix; upgrade if a page needs it.
            own.transform = matrix.filter(|_| name == "transform").unwrap_or(own.transform);
            true
        }
        _ => false,
    };
    if taken {
        style.svg = Some(Rc::new(own));
    }
    taken
}

/// Copies one of these properties from the parent, or from a style with initial values.
pub(crate) fn copy(style: &mut ComputedStyle, from: &ComputedStyle, name: &str, is_parent: bool) {
    let mut from = from.svg.as_deref().copied().unwrap_or_default();
    if is_parent {
        // Who draws knows what the others are there.
        from = SvgStyle { transform: from.transform, translate: from.translate, ..SvgStyle::default() };
    }
    let mut own = style.svg.as_deref().copied().unwrap_or_default();
    match name {
        "fill" => own.fill = from.fill,
        "fill-opacity" => own.fill_opacity = from.fill_opacity,
        "fill-rule" => own.even_odd = from.even_odd,
        "stroke" => own.stroke = from.stroke,
        "stroke-opacity" => own.stroke_opacity = from.stroke_opacity,
        "stroke-width" => own.stroke_width = from.stroke_width,
        "stroke-linecap" => own.cap = from.cap,
        "stroke-linejoin" => own.join = from.join,
        "stroke-miterlimit" => own.miter_limit = from.miter_limit,
        "transform" => (own.transform, own.translate) = (from.transform, from.translate),
        _ => own.translate = from.translate,
    }
    style.svg = (own != SvgStyle::default()).then(|| Rc::new(own));
}

/// `stroke-width`, for which a number is in user units, as a px is.
// shortcut: a percentage is invalid, as only who draws knows the `viewBox`; carry a `Length` when a page needs it.
fn width_of(c: &Component, units: &Units) -> Option<f32> {
    positive_number(c).or_else(|| match positive_length(c, units)? {
        Length::Px(px) => Some(px),
        _ => None,
    })
}

/// Those of `fill` and `stroke`.
fn paint_of(comps: &[Component]) -> Option<SvgPaint> {
    let plain = |c: &Component| match color_or_current(c) {
        Some(color) => Some(color.map_or(SvgPaint::CurrentColor, SvgPaint::Color)),
        None => ["none", "context-fill", "context-stroke"].iter().any(|w| is_word(c, w)).then_some(SvgPaint::None),
    };
    // shortcut: a gradient or a pattern is not drawn, so it is its fallback or nothing; add them with their elements.
    match comps {
        [Component::Function { name, .. }] if name == "url" => Some(SvgPaint::None),
        [Component::Function { name, .. }, c] if name == "url" => plain(c),
        [c] => plain(c),
        _ => None,
    }
}

const IDENTITY: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// What first `b` and then `a` does.
pub fn multiply(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

fn translation(x: f64, y: f64) -> [f64; 6] {
    [1.0, 0.0, 0.0, 1.0, x, y]
}

fn rotation(degrees: f32) -> [f64; 6] {
    let (sin, cos) = sin_cos(degrees);
    [cos, sin, -sin, cos, 0.0, 0.0]
}

/// The most functions of a `transform` of a sheet.
const MAX_FUNCTIONS: usize = 16;

/// What one function of a `transform` does: how far it moves an HTML box if it does nothing else, and its matrix if an
/// `<svg>` heeds it.
type Step = (Option<[Length; 2]>, Option<[f64; 6]>);

const ZERO: Length = Length::Px(0.0);

/// The property `transform`: `ComputedStyle::translate`, and what an `<svg>` has of it, `None` if it does not heed it.
/// `None` inside these is that of `none`.
// shortcut: a percentage and the functions without a matrix in `step_of` are not for an `<svg>`; add them when a page
// needs it.
#[allow(clippy::type_complexity)]
fn transform_of(value: &Value, units: &Units) -> Option<(Option<[Length; 2]>, Option<Option<Matrix>>)> {
    let comps = &value.components[..];
    if single(comps, |c| is_word(c, "none").then_some(())).is_some() {
        return Some((None, Some(None)));
    }
    // Each element that the declaration applies to reads it again.
    // shortcut: a longer list is not read; raise it if a page needs more.
    if comps.is_empty() || comps.len() > MAX_FUNCTIONS || value.raw.len() > MAX_SVG_VALUE {
        return None;
    }
    let mut all = Some(IDENTITY);
    // The percentages and the px, across and down.
    let mut sum = [(0.0, 0.0); 2];
    let mut only_moves = true;
    for c in comps {
        let (by, matrix) = step_of(c, units)?;
        all = all.zip(matrix).map(|(all, next)| multiply(all, next));
        let by = by.or_else(|| match matrix? {
            [1.0, 0.0, 0.0, 1.0, x, y] => Some([x, y].map(|v| Length::Px(v as f32))),
            _ => None,
        });
        // shortcut: it stops at the first that turns or scales the box; that needs a layer in paint.
        only_moves &= by.is_some();
        for (sum, by) in sum.iter_mut().zip(by.filter(|_| only_moves).into_iter().flatten()) {
            let (percent, px) = match by {
                Length::Px(px) => (0.0, px),
                Length::Percent(percent) => (percent, 0.0),
                Length::Calc { percent, px } => (percent, px),
                Length::Auto => (0.0, 0.0),
            };
            *sum = (in_range(sum.0 + percent), in_range(sum.1 + px));
        }
    }
    let translate = sum.map(|sum| match sum {
        (0.0, px) => Length::Px(px),
        (percent, 0.0) => Length::Percent(percent),
        (percent, px) => Length::Calc { percent, px },
    });
    Some((Some(translate), all.map(|m| Some(m.map(|v| v as f32)))))
}

fn step_of(c: &Component, units: &Units) -> Option<Step> {
    let Component::Function { name, raw_args } = c else { return None };
    let args = parse_components(raw_args);
    let args: Option<Vec<&Component>> = args.split(|c| *c == Component::Comma).map(|arg| single(arg, |_| arg.first())).collect();
    let factor = |c: &Component| match c {
        Component::Dimension { value, unit } if unit == "%" => Some(in_range(*value) as f64 / 100.0),
        _ => number(c).map(f64::from),
    };
    let px = |l: Length| match l {
        Length::Px(px) => Some(px as f64),
        _ => None,
    };
    let moves = |x: Length, y: Length| (Some([x, y]), px(x).zip(px(y)).map(|(x, y)| translation(x, y)));
    let still = |is_still: bool| (is_still.then_some([ZERO; 2]), None);
    Some(match (name.as_str(), &args?[..]) {
        ("matrix", [a, b, c, d, e, f]) => {
            let of = |c: &Component| number(c).map(f64::from);
            (None, Some([of(a)?, of(b)?, of(c)?, of(d)?, of(e)?, of(f)?]))
        }
        ("translate" | "translatex", [x]) => moves(length(x, units)?, ZERO),
        ("translatey", [y]) => moves(ZERO, length(y, units)?),
        ("translate", [x, y]) => moves(length(x, units)?, length(y, units)?),
        ("translate3d", [x, y, z]) => {
            px(length(z, units)?)?;
            (Some([length(x, units)?, length(y, units)?]), None)
        }
        ("translatez", [z]) => {
            px(length(z, units)?)?;
            still(true)
        }
        ("scale", [s]) => (None, Some([factor(s)?, 0.0, 0.0, factor(s)?, 0.0, 0.0])),
        ("scale", [x, y]) => (None, Some([factor(x)?, 0.0, 0.0, factor(y)?, 0.0, 0.0])),
        ("scalex" | "scaley" | "scalez", [s]) => still(factor(s)? == 1.0),
        ("scale3d", [x, y, z]) => still([factor(x)?, factor(y)?, factor(z)?] == [1.0; 3]),
        ("rotate", [a]) => (None, Some(rotation(angle_of(a)?))),
        ("rotatex" | "rotatey" | "rotatez" | "skew" | "skewx" | "skewy", [a]) => still(angle_of(a)? == 0.0),
        ("skew", [a, b]) => still([angle_of(a)?, angle_of(b)?] == [0.0; 2]),
        ("rotate3d", [x, y, z, a]) => {
            (number(x)?, number(y)?, number(z)?);
            still(angle_of(a)? == 0.0)
        }
        ("matrix3d", all) if all.len() == 16 && all.iter().all(|c| number(c).is_some()) => still(false),
        // It does nothing to a box that is not turned.
        ("perspective", [c]) if is_word(c, "none") => still(true),
        ("perspective", [c]) => {
            px(positive_length(c, units)?)?;
            still(true)
        }
        _ => return None,
    })
}

/// The attribute `transform`, whose grammar is another one: numbers without units, and commas that can be left out.
/// `None` if any of it is invalid.
pub(crate) fn transform_attribute(value: &str) -> Option<Matrix> {
    let skip_space = |s: &'_ str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_whitespace()).len();
    // Past the space, and one comma with what is after it.
    let skip_comma = |s: &'_ str| {
        let at = skip_space(s);
        if s[at..].starts_with(',') { at + 1 + skip_space(&s[at + 1..]) } else { at }
    };
    if value.len() > MAX_SVG_VALUE {
        return None;
    }
    let mut all = IDENTITY;
    let mut rest = &value[skip_space(value)..];
    loop {
        let (name, args) = rest.split_once('(')?;
        rest = &args[skip_space(args)..];
        let mut numbers = Vec::new();
        loop {
            let (number, after) = svg_number(rest)?;
            numbers.push(number as f64);
            rest = &after[skip_space(after)..];
            if let Some(after) = rest.strip_prefix(')') {
                rest = &after[skip_space(after)..];
                break;
            }
            rest = &rest[skip_comma(rest)..];
        }
        let next = match (name.trim_end_matches(|c: char| c.is_ascii_whitespace()), &numbers[..]) {
            ("matrix", &[a, b, c, d, e, f]) => [a, b, c, d, e, f],
            ("translate", &[x]) => translation(x, 0.0),
            ("translate", &[x, y]) => translation(x, y),
            ("scale", &[s]) => [s, 0.0, 0.0, s, 0.0, 0.0],
            ("scale", &[x, y]) => [x, 0.0, 0.0, y, 0.0, 0.0],
            ("rotate", &[angle]) => rotation(angle as f32),
            ("rotate", &[angle, x, y]) => {
                multiply(multiply(translation(x, y), rotation(angle as f32)), translation(-x, -y))
            }
            _ => return None,
        };
        all = multiply(all, next);
        if rest.is_empty() {
            return Some(all.map(|v| v as f32));
        }
        rest = &rest[skip_comma(rest)..];
    }
}

/// The sine and the cosine of an angle in degrees: `f32::sin` has other last bits in Rattle than in rustc.
pub fn sin_cos(degrees: f32) -> (f64, f64) {
    // Taylor series, within 45 degrees of a multiple of 90. The error is below 3e-8.
    let turn = (degrees as f64).rem_euclid(360.0);
    let quarter = (turn / 90.0).round();
    let x = (turn - quarter * 90.0) * (std::f64::consts::PI / 180.0);
    let series = |from: u32, first: f64| {
        let (mut term, mut sum) = (first, first);
        for n in [from, from + 2, from + 4, from + 6, from + 8] {
            term *= -x * x / (n * (n + 1)) as f64;
            sum += term;
        }
        sum
    };
    let (sin, cos) = (series(2, x), series(1, 1.0));
    match quarter as u32 {
        1 => (cos, -sin),
        2 => (-sin, -cos),
        3 => (-cos, sin),
        _ => (sin, cos),
    }
}

/// The number that `s` starts with, and what follows it. `None` also for one that is too large.
pub fn svg_number(s: &str) -> Option<(f32, &str)> {
    let (number, rest) = s.split_at(number_len(s));
    Some((number.parse().ok().filter(|n: &f32| n.is_finite())?, rest))
}

/// How many bytes of a number `s` starts with. Unlike in CSS and in `f32::from_str`, no point ends it (SVG 1.1 §4.2).
fn number_len(s: &str) -> usize {
    let b = s.as_bytes();
    let sign = |i: usize| i + usize::from(matches!(b.get(i), Some(b'+' | b'-')));
    let digits = |i: usize| i + b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    let mut len = digits(sign(0));
    if b.get(len) == Some(&b'.') {
        // Without digits it is no number, as it should be, and neither is one with an `e` without them.
        let end = digits(len + 1);
        if end == len + 1 {
            return 0;
        }
        len = end;
    }
    // As in Chrome, that of `em` and `ex` is not of the number.
    if matches!(b.get(len), Some(b'e' | b'E')) && !matches!(b.get(len + 1), Some(b'm' | b'x')) {
        len = digits(sign(len + 1));
    }
    len
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style_tree;
    use starfish_css::parse_stylesheet;
    use starfish_dom::NodeId;

    const RED: SvgPaint = SvgPaint::Color(Rgba { r: 255, g: 0, b: 0, a: 255 });
    const LIME: SvgPaint = SvgPaint::Color(Rgba { r: 0, g: 255, b: 0, a: 255 });

    /// The style of the last element of the page.
    fn of(html: &str, css: &str) -> ComputedStyle {
        let doc = starfish_html::parse(&format!("<!DOCTYPE html>{html}"));
        let styled = style_tree(&doc, &[parse_stylesheet(css)]);
        let last = (0..doc.len()).rev().map(NodeId::from_index).find(|n| doc.tag_name(*n).is_some());
        styled.computed(last.unwrap()).clone()
    }

    fn own(html: &str, css: &str) -> SvgStyle {
        of(html, css).svg.as_deref().copied().unwrap_or_default()
    }

    /// The `fill` of a <rect> in a red <g>, by its attribute and by a sheet. All as in Chrome.
    #[test]
    fn fills() {
        for (value, want) in [
            ("lime", Some(LIME)),
            (" LIME ", Some(LIME)),
            ("#0f0", Some(LIME)),
            ("rgb(0, 255, 0)", Some(LIME)),
            ("None", Some(SvgPaint::None)),
            ("currentColor", Some(SvgPaint::CurrentColor)),
            ("context-fill", Some(SvgPaint::None)),
            ("url(#x)", Some(SvgPaint::None)),
            ("url('#x') lime", Some(LIME)),
            ("url(#x) currentcolor", Some(SvgPaint::CurrentColor)),
            ("url(#x) none", Some(SvgPaint::None)),
            ("var(--lime)", Some(LIME)),
            ("var(--no, lime)", Some(LIME)),
            ("initial", Some(SvgPaint::Color(Rgba { r: 0, g: 0, b: 0, a: 255 }))),
            // That of the <g>, which only who draws knows.
            ("inherit", None),
            ("unset", None),
            ("var(--no)", None),
            ("", None),
            ("bogus", None),
            ("lime lime", None),
            ("url(#x) lime blue", None),
            ("lime lime;", None),
        ] {
            let css = "* { --lime: lime }";
            let by_attribute = own(&format!("<svg><g fill=red><rect fill=\"{value}\">"), css);
            let by_sheet = own("<svg><g fill=red><rect>", &format!("{css} rect {{ fill: {value} }}"));
            assert_eq!([by_attribute.fill, by_sheet.fill], [want; 2], "{value}");
        }
        // Nothing else gets in by an attribute.
        for value in ["lime;color:red", "lime !important"] {
            assert_eq!(own(&format!("<svg><rect fill='{value}'>"), ""), SvgStyle::default(), "{value}");
        }
        assert_eq!(own(&format!("<svg><rect fill='{}lime'>", " ".repeat(1021)), ""), SvgStyle::default());
    }

    #[test]
    fn any_rule_wins_over_an_attribute() {
        assert_eq!(own("<svg><rect fill=red>", "* { fill: lime }").fill, Some(LIME));
        assert_eq!(own("<svg><rect fill=red style='fill: lime'>", "rect { fill: blue }").fill, Some(LIME));
        assert_eq!(own("<svg><rect fill=red>", "rect { fill: bogus }").fill, Some(RED));
        // On any element, as its shapes inherit it, but as an attribute only on those of SVG.
        assert_eq!(own("<div>", "div { fill: lime }").fill, Some(LIME));
        assert!(of("<div fill=lime>", "").svg.is_none());
    }

    #[test]
    fn opacities_and_rules() {
        let of = |attributes: &str| own(&format!("<svg><path {attributes}>"), "");
        for (value, want) in [("1", 1.0), ("2", 1.0), ("-1", 0.0), ("25%", 0.25), (".5", 0.5), ("calc(1 / 4)", 0.25)] {
            assert_eq!(of(&format!("fill-opacity='{value}'")).fill_opacity, Some(want), "{value}");
        }
        assert_eq!(of("fill-opacity=x").fill_opacity, None);
        let rule = |value: &str| of(&format!("fill-rule='{value}'")).even_odd;
        assert_eq!([rule("EvenOdd"), rule("nonzero"), rule("x")], [Some(true), Some(false), None]);
    }

    /// By an attribute and by a sheet, on a <line> in a <g> that has others. All as in Chrome.
    #[test]
    fn strokes() {
        type Of = fn(&SvgStyle) -> String;
        let rows: [(&str, Of, &str, &[(&str, &str)]); 6] = [
            ("stroke", |s| format!("{:?}", s.stroke), "red", &[
                ("lime", "Some(Color(Rgba { r: 0, g: 255, b: 0, a: 255 }))"),
                ("currentColor", "Some(CurrentColor)"),
                ("url(#x)", "Some(None)"),
                ("context-stroke", "Some(None)"),
                ("initial", "Some(None)"),
                ("bogus", "None"),
            ]),
            ("stroke-opacity", |s| format!("{:?}", s.stroke_opacity), ".5", &[
                ("25%", "Some(0.25)"),
                ("2", "Some(1.0)"),
                ("initial", "Some(1.0)"),
                ("x", "None"),
            ]),
            ("stroke-width", |s| format!("{:?}", s.stroke_width), "9", &[
                ("2", "Some(2.0)"),
                ("2.5px", "Some(2.5)"),
                ("0", "Some(0.0)"),
                (".5em", "Some(8.0)"),
                ("calc(2 + 4)", "Some(6.0)"),
                ("calc(2px + 4px)", "Some(6.0)"),
                ("calc(2px - 4px)", "Some(0.0)"),
                ("var(--w)", "Some(7.0)"),
                ("initial", "Some(1.0)"),
                ("-1", "None"),
                ("-1px", "None"),
                ("thin", "None"),
                ("2 2", "None"),
                ("", "None"),
                // Unlike in Chrome.
                ("15%", "None"),
            ]),
            ("stroke-linecap", |s| format!("{:?}", s.cap), "square", &[
                ("butt", "Some(Butt)"),
                ("ROUND", "Some(Round)"),
                ("square", "Some(Square)"),
                ("initial", "Some(Butt)"),
                ("x", "None"),
            ]),
            ("stroke-linejoin", |s| format!("{:?}", s.join), "bevel", &[
                ("Miter", "Some(Miter)"),
                ("round", "Some(Round)"),
                ("bevel", "Some(Bevel)"),
                ("initial", "Some(Miter)"),
                ("miter-clip", "None"),
                ("arcs", "None"),
            ]),
            ("stroke-miterlimit", |s| format!("{:?}", s.miter_limit), "9", &[
                ("2", "Some(2.0)"),
                ("0", "Some(0.0)"),
                ("calc(2 * 2)", "Some(4.0)"),
                ("initial", "Some(4.0)"),
                ("-1", "None"),
                ("4px", "None"),
                ("400%", "None"),
            ]),
        ];
        for (name, of, around, cases) in rows {
            for (value, want) in cases.iter().chain([&("inherit", "None"), &("unset", "None"), &("var(--no)", "None")]) {
                let css = "* { --w: 7 }";
                let by_attribute = own(&format!("<svg><g {name}={around}><line {name}='{value}'>"), css);
                let by_sheet = own(&format!("<svg><g {name}={around}><line>"), &format!("{css} line {{ {name}: {value} }}"));
                assert_eq!([of(&by_attribute), of(&by_sheet)], [*want; 2], "{name}: {value}");
            }
        }
        assert_eq!(own("<svg stroke=red>", "").stroke, Some(RED));
    }

    /// Those that are also there for HTML.
    #[test]
    fn other_attributes_of_svg() {
        let style = of("<svg><g display=none visibility=hidden opacity=.5 color=red>", "");
        let red = Rgba { r: 255, g: 0, b: 0, a: 255 };
        assert_eq!((style.display, style.visible, style.opacity, style.color), (crate::Display::None, false, 0.5, red));
        assert_eq!(of("<svg display=none>", "").display, crate::Display::None);
        assert_eq!(of("<svg display=none>", "svg { display: block }").display, crate::Display::Block);
        assert_eq!(of("<svg display=bogus>", "").display, crate::Display::Inline);
        // The color of a <font> is another kind of value.
        assert_eq!(of("<font color=#f>", "").color, Rgba { r: 15, g: 0, b: 0, a: 255 });
        assert_eq!(of("<svg><g color=#f>", "").color, Rgba { r: 0, g: 0, b: 0, a: 255 });
        // As in Chrome, `hidden` is of HTML, and links are blue only there.
        assert_eq!(of("<svg><g hidden>", "").display, crate::Display::Inline);
        assert_eq!(of("<svg><g color=red><a href=x>", "").color, red);
    }

    /// Whether `color` and `visibility` are of the element itself.
    #[test]
    fn what_an_element_says_itself() {
        let of = |css: &str| {
            let style = of("<svg color=red visibility=hidden><g>", &format!("g {{ {css} }}"));
            (style.own_color, style.own_visible)
        };
        for (css, want) in [
            ("", (false, false)),
            ("color: red", (true, false)),
            ("visibility: hidden", (false, true)),
            ("color: currentColor; visibility: bogus", (false, false)),
            ("color: blue; visibility: visible; color: inherit; visibility: inherit", (false, false)),
            ("color: blue; visibility: visible; color: unset; visibility: unset", (false, false)),
            ("color: blue; visibility: visible; color: var(--x); visibility: var(--x)", (false, false)),
            ("color: initial; visibility: initial", (true, true)),
            ("color: blue; visibility: visible; all: unset", (false, false)),
            ("color: blue; visibility: visible; all: inherit", (false, false)),
            ("all: initial", (true, true)),
            ("all: unset; color: red; visibility: hidden", (true, true)),
            ("--x: 5px; color: blue; color: var(--x)", (false, false)),
        ] {
            assert_eq!(of(css), want, "{css}");
        }
        // What its parent says is not of it.
        assert!(!super::tests::of("<svg><g color=red visibility=hidden><path style='all: inherit'>", "").own_visible);
    }

    #[test]
    fn transform_of_a_sheet() {
        let of = |value: &str| own("<svg><g>", &format!("g {{ font-size: 10px; transform: {value} }}")).transform;
        for (value, want) in [
            ("matrix(1, 2, 3, 4, 5, 6)", [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]),
            ("translate(2px)", [1.0, 0.0, 0.0, 1.0, 2.0, 0.0]),
            ("translate(2px, 1em)", [1.0, 0.0, 0.0, 1.0, 2.0, 10.0]),
            ("translateX(2px) translatey(3px)", [1.0, 0.0, 0.0, 1.0, 2.0, 3.0]),
            ("scale(2) translate(1px, 0)", [2.0, 0.0, 0.0, 2.0, 2.0, 0.0]),
            ("translate(1px, 0) scale(200%, 3)", [2.0, 0.0, 0.0, 3.0, 1.0, 0.0]),
            ("rotate(90deg)", [0.0, 1.0, -1.0, 0.0, 0.0, 0.0]),
            ("ROTATE(-.25turn)", [0.0, -1.0, 1.0, 0.0, 0.0, 0.0]),
        ] {
            assert_eq!(of(value), Some(want), "{value}");
        }
        for value in [
            "none",
            "translate(2, 2)",
            "translate(1px 1px)",
            "translate(1px), scale(2)",
            "translate(1px,)",
            "translate()",
            "translate(1px, 1px, 1px)",
            "matrix(1, 2, 3, 4, 5)",
            "matrix(1, 2, 3, 4, 5, 6px)",
            "rotate(90)",
            "rotate(1px)",
            "scale(1px)",
            "scale(2) none",
            "scale(2) 3",
            "scale(2) skewX(20deg)",
            &"scale(1) ".repeat(17),
            &format!("scale({}2)", "0".repeat(1017)),
        ] {
            assert_eq!(of(value), None, "{value}");
        }
        assert!(of(&"scale(1) ".repeat(16)).is_some());
        // It wins over the attribute, even with nothing, but not if it is invalid.
        let both = |css: &str| own("<svg><g transform=scale(2)>", css).transform;
        assert_eq!(both("g { transform: none }"), None);
        assert_eq!(both("g { transform: scale(3) }"), Some([3.0, 0.0, 0.0, 3.0, 0.0, 0.0]));
        assert_eq!(both("g { transform: scale(3) bogus }"), Some([2.0, 0.0, 0.0, 2.0, 0.0, 0.0]));
        // Unlike the others, this is not inherited, so `inherit` is known here.
        let css = "svg { transform: scale(3); fill: red } g { transform: inherit; fill: inherit }";
        assert_eq!(own("<svg><g>", css), SvgStyle { transform: Some([3.0, 0.0, 0.0, 3.0, 0.0, 0.0]), translate: Some([ZERO; 2]), ..SvgStyle::default() });
        assert_eq!(own("<svg><g>", "svg { transform: scale(3) }"), SvgStyle::default());
    }

    #[test]
    fn transform_as_an_attribute() {
        let of = |value: &str| own(&format!("<svg><g transform=\"{value}\">"), "").transform;
        for (value, want) in [
            ("matrix(1 2,3 , 4 5-6)", [1.0, 2.0, 3.0, 4.0, 5.0, -6.0]),
            (" translate ( 2 ) ", [1.0, 0.0, 0.0, 1.0, 2.0, 0.0]),
            ("translate(2.5.5)scale(2,4)", [2.0, 0.0, 0.0, 4.0, 2.5, 0.5]),
            ("scale(2) , translate(1,1)", [2.0, 0.0, 0.0, 2.0, 2.0, 2.0]),
            ("rotate(90)", [0.0, 1.0, -1.0, 0.0, 0.0, 0.0]),
            ("rotate(90 10 20)", [0.0, 1.0, -1.0, 0.0, 30.0, 10.0]),
            ("rotate(180,1e-3,0)", [-1.0, 0.0, 0.0, -1.0, 0.002, 0.0]),
        ] {
            assert_eq!(of(value), Some(want), "{value}");
        }
        for value in [
            "",
            "none",
            "scale(2",
            "scale(2) x",
            "scale(2),",
            ", scale(2)",
            "scale(2),,scale(2)",
            "scale(,2)",
            "scale(2,)",
            "scale(2,,2)",
            "scale()",
            "scale(1 2 3)",
            "Scale(2)",
            "translate(2px)",
            "translateX(2)",
            "matrix(1 2 3 4 5)",
            "rotate(90 10)",
            "rotate(90deg)",
            "scale(1e39)",
            "scale(2.)",
            "skewX(20)",
            &"scale(2) ".repeat(114),
        ] {
            assert_eq!(of(value), None, "{value}");
        }
    }

    #[test]
    fn numbers() {
        for (s, want) in [
            ("1", Some((1.0, ""))),
            ("+1.5-2", Some((1.5, "-2"))),
            ("-.5.5", Some((-0.5, ".5"))),
            ("1e2e", Some((100.0, "e"))),
            ("2E-1,3", Some((0.2, ",3"))),
            ("20em", Some((20.0, "em"))),
            ("20ex", Some((20.0, "ex"))),
            ("1e-60\u{e9}", Some((0.0, "\u{e9}"))),
            ("40.", None),
            ("40.e1", None),
            (".", None),
            ("-", None),
            ("e1", None),
            ("1e", None),
            ("1e+", None),
            ("1e39", None),
            ("inf", None),
            ("nan", None),
            ("", None),
            (" 1", None),
            ("\u{e9}", None),
        ] {
            assert_eq!(svg_number(s), want, "{s}");
        }
    }

    #[test]
    fn sines_and_cosines() {
        let half = 0.5f64.sqrt();
        for (degrees, want) in [
            (0.0, (0.0, 1.0)),
            (90.0, (1.0, 0.0)),
            (180.0, (0.0, -1.0)),
            (270.0, (-1.0, 0.0)),
            (360.0, (0.0, 1.0)),
            (-90.0, (-1.0, 0.0)),
            (450.0, (1.0, 0.0)),
        ] {
            assert_eq!(sin_cos(degrees), want, "{degrees}");
        }
        for (degrees, sin, cos) in [
            (45.0, half, half),
            (135.0, half, -half),
            (-45.0, -half, half),
            (30.0, 0.5, 0.75f64.sqrt()),
            (240.0, -(0.75f64.sqrt()), -0.5),
            // 1e9 = 360 * 2777777 + 280.
            (1e9, -0.984807753012208, 0.17364817766693),
        ] {
            let got = sin_cos(degrees);
            assert!((got.0 - sin).abs() < 3e-8 && (got.1 - cos).abs() < 3e-8, "{degrees}: {got:?}");
        }
    }
}
