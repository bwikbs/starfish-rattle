//! What the attributes and the properties of SVG share.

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
