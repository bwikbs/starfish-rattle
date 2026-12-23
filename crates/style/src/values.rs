//! Lengths and numbers of the specified values.

use starfish_css::Component;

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
}

impl Units {
    // shortcut: always a viewport of 800 x 600; upgrade when the cascade gets the real one.
    pub(crate) fn new(em: f32, rem: f32) -> Units {
        Units { em, rem, vw: 8.0, vh: 6.0 }
    }
}

/// `<length-percentage>`. Only 0 may lack a unit.
pub(crate) fn length(c: &Component, units: &Units) -> Option<Length> {
    let (value, unit) = match c {
        Component::Dimension { value, unit } => (in_range(*value), unit.as_str()),
        Component::Number(n) if *n == 0.0 => return Some(Length::Px(0.0)),
        _ => return None,
    };
    let unit_px = match unit {
        "px" => return Some(Length::Px(value)),
        "%" => return Some(Length::Percent(value)),
        "em" => units.em,
        "rem" => units.rem,
        "vw" => units.vw,
        "vh" => units.vh,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        "q" => 96.0 / 101.6,
        "pt" => 96.0 / 72.0,
        "pc" => 16.0,
        _ => return None,
    };
    Some(Length::Px(in_range(value * unit_px)))
}

/// `<number>`.
pub(crate) fn number(c: &Component) -> Option<f32> {
    match c {
        Component::Number(n) => Some(in_range(*n)),
        _ => None,
    }
}
