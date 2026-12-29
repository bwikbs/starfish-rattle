// Ported from starfish-rs crates/style/src/calc.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! Lengths and numbers of the specified values, and the math functions that give them.

use starfish_css::tokenizer::{Token, Tokenizer};
use starfish_css::{Component, Media, absolute_unit};

use crate::computed::Length;
use crate::properties::in_range;

/// What the relative units are in px. For `font-size` itself `em` is that of the parent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Units {
    pub em: f32,
    pub rem: f32,
    /// 1% of the viewport.
    pub vw: f32,
    pub vh: f32,
    /// Whether a number is a length in px.
    pub unitless: bool,
    /// Whether the value is from the UA sheet, which alone has `QUIRKY_EM`.
    pub is_ua: bool,
}

impl Units {
    pub(crate) fn new(em: f32, rem: f32, media: &Media) -> Units {
        Units { em, rem, vw: media.width / 100.0, vh: media.height / 100.0, unitless: false, is_ua: false }
    }

    /// `unit` is lowercase.
    fn px(&self, unit: &str) -> Option<f32> {
        // No bars come and go, so the small, the large and the dynamic viewport are one.
        let viewport = unit.strip_prefix(['s', 'l', 'd']).unwrap_or(unit);
        Some(match (unit, viewport) {
            ("em", _) => self.em,
            (QUIRKY_EM, _) if self.is_ua => self.em,
            ("rem", _) => self.rem,
            // shortcut: those of DejaVu Sans, whatever the font; upgrade with a look at the font. Hinting makes
            // `ex` whole px in Chrome, which this gives for 8px to 38px but 33px, and is 1px off at some above.
            ("ex", _) => {
                let ex = self.em * 1120.0 / 2048.0;
                if (8.0..=52.0).contains(&self.em) { (ex + 0.89).floor() } else { ex }
            }
            ("ch", _) => self.em * 1303.0 / 2048.0,
            (_, "vw" | "vi") => self.vw,
            (_, "vh" | "vb") => self.vh,
            (_, "vmin") => self.vw.min(self.vh),
            (_, "vmax") => self.vw.max(self.vh),
            _ => return absolute_unit(unit),
        })
    }
}

/// The `em` of the margins in the UA sheet that quirks mode ignores in some places.
pub(crate) const QUIRKY_EM: &str = "__qem";

/// `<length-percentage>`. Only 0 may lack a unit, but for `unitless`.
pub(crate) fn length(c: &Component, units: &Units) -> Option<Length> {
    match c {
        Component::Dimension { value, unit } if unit == "%" => Some(Length::Percent(in_range(*value))),
        Component::Dimension { value, unit } => Some(Length::Px(in_range(in_range(*value) * units.px(unit)?))),
        Component::Number(n) if *n == 0.0 || units.unitless => Some(Length::Px(in_range(*n))),
        Component::Function { name, raw_args } => match math(name, raw_args, units)? {
            Math::Number(_) => None,
            Math::Length { px, percent: None } => Some(Length::Px(fit(px?))),
            Math::Length { px: None, percent: Some(percent) } => Some(Length::Percent(fit(percent))),
            Math::Length { px: Some(px), percent: Some(percent) } => {
                Some(Length::Calc { percent: fit(percent), px: fit(px) })
            }
        },
        _ => None,
    }
}

/// [`length`] where a negative one is invalid. But a math function that gives one gives 0.
// A sum with a percentage can still be negative: layout sees to that.
pub(crate) fn positive_length(c: &Component, units: &Units) -> Option<Length> {
    if is_negative(c) {
        return None;
    }
    Some(match length(c, units)? {
        Length::Px(px) if px < 0.0 => Length::Px(0.0),
        Length::Percent(percent) if percent < 0.0 => Length::Percent(0.0),
        length => length,
    })
}

/// `<number>`.
pub(crate) fn number(c: &Component) -> Option<f32> {
    match c {
        Component::Number(n) => Some(in_range(*n)),
        // No unit makes a number, so what they are does not matter.
        Component::Function { name, raw_args } => match math(name, raw_args, &Units { em: 0.0, rem: 0.0, vw: 0.0, vh: 0.0, unitless: false, is_ua: false })? {
            Math::Number(n) => Some(fit(n)),
            Math::Length { .. } => None,
        },
        _ => None,
    }
}

/// [`number`] where a negative one is invalid. But a math function that gives one gives 0.
pub(crate) fn positive_number(c: &Component) -> Option<f32> {
    let n = number(c).filter(|_| !is_negative(c))?;
    Some(if n < 0.0 { 0.0 } else { n })
}

/// Judged on the specified value: `-1em` is invalid even where an `em` is 0.
pub(crate) fn is_negative(c: &Component) -> bool {
    matches!(c, Component::Dimension { value, .. } | Component::Number(value) if *value < 0.0)
}

fn fit(v: f64) -> f32 {
    in_range(v as f32)
}

// --- math functions ---

/// The longest arguments of a math function, in bytes. Each element that a declaration applies to reads
/// them again.
// shortcut: longer ones are not read; raise it, or read once as for `font-family`, if a page needs more.
const MAX_MATH: usize = 1024;

/// How deep parentheses and functions can nest.
const MAX_DEPTH: usize = 32;

#[derive(Clone, Copy)]
enum Math {
    Number(f64),
    /// The sum of the two that are there. Even a 0% makes it depend on the size around.
    Length { px: Option<f64>, percent: Option<f64> },
}

impl Math {
    fn map(self, f: impl Fn(f64) -> f64) -> Math {
        match self {
            Math::Number(n) => Math::Number(f(n)),
            Math::Length { px, percent } => Math::Length { px: px.map(&f), percent: percent.map(&f) },
        }
    }

    fn plus(self, other: Math) -> Option<Math> {
        let sum = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(a), Some(b)) => Some(a + b),
            _ => a.or(b),
        };
        match (self, other) {
            (Math::Number(a), Math::Number(b)) => Some(Math::Number(a + b)),
            (Math::Length { px: a, percent: b }, Math::Length { px: c, percent: d }) => {
                Some(Math::Length { px: sum(a, c), percent: sum(b, d) })
            }
            _ => None,
        }
    }

    /// The smaller or the larger of the two.
    // shortcut: `None` for px and a percentage, as only layout knows which it is; upgrade with a `Length`
    // that holds both.
    fn pick(self, other: Math, smaller: bool) -> Option<Math> {
        let of = |a: f64, b: f64| match smaller {
            // Not `min`, which leaves a NaN out.
            _ if a.is_nan() || b.is_nan() => f64::NAN,
            true => a.min(b),
            false => a.max(b),
        };
        match (self, other) {
            (Math::Number(a), Math::Number(b)) => Some(Math::Number(of(a, b))),
            (Math::Length { px: Some(a), percent: None }, Math::Length { px: Some(b), percent: None }) => {
                Some(Math::Length { px: Some(of(a, b)), percent: None })
            }
            (Math::Length { px: None, percent: Some(a) }, Math::Length { px: None, percent: Some(b) }) => {
                Some(Math::Length { px: None, percent: Some(of(a, b)) })
            }
            _ => None,
        }
    }
}

/// The value of a function. `None` if it is none of `calc()`, `min()`, `max()` and `clamp()`, or invalid.
fn math(name: &str, raw_args: &str, units: &Units) -> Option<Math> {
    if raw_args.len() > MAX_MATH {
        return None;
    }
    let mut tokens = Tokenizer::new(raw_args);
    let next = tokens.next_token();
    MathReader { tokens, next, units }.function(name, 0)
}

struct MathReader<'a> {
    tokens: Tokenizer<'a>,
    next: Token,
    units: &'a Units,
}

impl MathReader<'_> {
    fn bump(&mut self) -> Token {
        let next = self.tokens.next_token();
        std::mem::replace(&mut self.next, next)
    }

    /// Whether there was some.
    fn skip_whitespace(&mut self) -> bool {
        let is_there = self.next == Token::Whitespace;
        while self.next == Token::Whitespace {
            self.bump();
        }
        is_there
    }

    /// The arguments of `name` and its `)`, which can be missing at the end. `depth` is how many are around it.
    fn function(&mut self, name: &str, depth: usize) -> Option<Math> {
        if depth >= MAX_DEPTH {
            return None;
        }
        let first = self.sum(depth)?;
        let mut args = vec![first];
        while self.next == Token::Comma {
            self.bump();
            args.push(self.sum(depth)?);
        }
        if !matches!(self.bump(), Token::RightParen | Token::Eof) {
            return None;
        }
        match (name, &args[..]) {
            ("" | "calc" | "-webkit-calc", [value]) => Some(*value),
            ("min" | "max", [first, rest @ ..]) => {
                rest.iter().try_fold(*first, |a: Math, b: &Math| a.pick(*b, name == "min"))
            }
            ("clamp", [least, value, most]) => least.pick(value.pick(*most, true)?, false),
            _ => None,
        }
    }

    fn sum(&mut self, depth: usize) -> Option<Math> {
        let (mut total, mut spaced) = self.product(depth)?;
        loop {
            let sign = match self.next {
                Token::Delim('+') => 1.0,
                Token::Delim('-') => -1.0,
                _ => return Some(total),
            };
            self.bump();
            // Whitespace on both sides, as `1px -2px` could be two values.
            if !spaced || self.next != Token::Whitespace {
                return None;
            }
            let value;
            (value, spaced) = self.product(depth)?;
            total = total.plus(value.map(|v: f64| v * sign))?;
        }
    }

    /// Also whether there was whitespace after it.
    fn product(&mut self, depth: usize) -> Option<(Math, bool)> {
        let mut total = self.value(depth)?;
        loop {
            let spaced = self.skip_whitespace();
            let divides = match self.next {
                Token::Delim('*') => false,
                Token::Delim('/') => true,
                _ => return Some((total, spaced)),
            };
            self.bump();
            // shortcut: no length divided by a length, which is a number; add it when a page needs it.
            total = match (total, self.value(depth)?) {
                (a, Math::Number(n)) if divides => a.map(|v: f64| v / n),
                (a, Math::Number(n)) | (Math::Number(n), a) if !divides => a.map(|v: f64| v * n),
                _ => return None,
            };
        }
    }

    fn value(&mut self, depth: usize) -> Option<Math> {
        self.skip_whitespace();
        Some(match self.bump() {
            Token::Number(n) => Math::Number(f64::from(n)),
            Token::Percentage(percent) => Math::Length { px: None, percent: Some(f64::from(percent)) },
            Token::Dimension { value, unit } => {
                let px = f64::from(value) * f64::from(self.units.px(&unit)?);
                Math::Length { px: Some(px), percent: None }
            }
            Token::LeftParen => self.function("", depth + 1)?,
            Token::Function(name) => self.function(&name.to_ascii_lowercase(), depth + 1)?,
            Token::Ident(word) => Math::Number(match word.to_ascii_lowercase().as_str() {
                "pi" => std::f64::consts::PI,
                "e" => std::f64::consts::E,
                "infinity" => f64::INFINITY,
                "-infinity" => f64::NEG_INFINITY,
                "nan" => f64::NAN,
                _ => return None,
            }),
            _ => return None,
        })
    }
}
