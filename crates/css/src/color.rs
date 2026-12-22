// Ported from starfish-rs crates/css/src/color.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! The colors of CSS 2.1 with alpha: `#hex`, `rgb()`, `rgba()` and the basic names.

use crate::model::Rgba;

/// The 3, 4, 6 or 8 hex digits after a `#`.
pub fn parse_hex(body: &str) -> Option<Rgba> {
    let mut digits = [15u8; 8];
    if body.len() > 8 {
        return None;
    }
    for (digit, c) in digits.iter_mut().zip(body.chars()) {
        *digit = c.to_digit(16)? as u8;
    }
    let [a, b, c, d, e, f, g, h] = digits;
    match body.len() {
        3 | 4 => Some(Rgba {
            r: a * 17,
            g: b * 17,
            b: c * 17,
            a: d * 17,
        }),
        6 | 8 => Some(Rgba {
            r: a * 16 + b,
            g: c * 16 + d,
            b: e * 16 + f,
            a: g * 16 + h,
        }),
        _ => None,
    }
}

/// The 16 basic color names, `grey` and `transparent`. Expects lowercase.
pub fn named(name: &str) -> Option<Rgba> {
    let (r, g, b) = match name {
        "black" => (0, 0, 0),
        "white" => (255, 255, 255),
        "red" => (255, 0, 0),
        "green" => (0, 128, 0),
        "blue" => (0, 0, 255),
        "gray" | "grey" => (128, 128, 128),
        "silver" => (192, 192, 192),
        "maroon" => (128, 0, 0),
        "yellow" => (255, 255, 0),
        "olive" => (128, 128, 0),
        "lime" => (0, 255, 0),
        "aqua" => (0, 255, 255),
        "teal" => (0, 128, 128),
        "navy" => (0, 0, 128),
        "fuchsia" => (255, 0, 255),
        "purple" => (128, 0, 128),
        "transparent" => {
            return Some(Rgba {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            });
        }
        _ => return None,
    };
    Some(Rgba { r, g, b, a: 255 })
}

/// The comma-separated text between the parentheses of `rgb()` or `rgba()`.
pub fn parse_rgb(raw_args: &str) -> Option<Rgba> {
    let parts: Vec<&str> = raw_args.split(',').map(str::trim).collect();
    let (r, g, b, alpha) = match parts[..] {
        [r, g, b] => (r, g, b, "1"),
        [r, g, b, alpha] => (r, g, b, alpha),
        _ => return None,
    };
    // CSS 2.1 4.3.6: all numbers or all percentages.
    let percent = r.ends_with('%');
    if g.ends_with('%') != percent || b.ends_with('%') != percent {
        return None;
    }
    let channel = |s: &str| -> Option<u8> {
        let v = match s.strip_suffix('%') {
            Some(pct) => pct.trim().parse::<f32>().ok()? / 100.0 * 255.0,
            None => s.parse::<f32>().ok()?,
        };
        Some(v.round().clamp(0.0, 255.0) as u8)
    };
    let a = alpha.parse::<f32>().ok()? * 255.0;
    Some(Rgba {
        r: channel(r)?,
        g: channel(g)?,
        b: channel(b)?,
        a: a.round().clamp(0.0, 255.0) as u8,
    })
}

/// `"#f0f4f8"`, `"red"` or `"rgb(1, 2, 3)"`, in any case.
pub fn parse_color(s: &str) -> Option<Rgba> {
    let s = s.trim().to_ascii_lowercase();
    if let Some(body) = s.strip_prefix('#') {
        return parse_hex(body);
    }
    match s.strip_prefix("rgb(").or_else(|| s.strip_prefix("rgba(")) {
        Some(args) => parse_rgb(args.strip_suffix(')')?),
        None => named(&s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Option<Rgba> {
        Some(Rgba { r, g, b, a })
    }

    #[test]
    fn transparent_keyword() {
        assert_eq!(parse_color("transparent"), rgba(0, 0, 0, 0));
        assert_eq!(parse_color("  TRANSPARENT  "), rgba(0, 0, 0, 0));
    }

    #[test]
    fn named_basics() {
        assert_eq!(named("red"), rgba(255, 0, 0, 255));
        assert_eq!(named("green"), rgba(0, 128, 0, 255));
        assert_eq!(named("blue"), rgba(0, 0, 255, 255));
        assert_eq!(named("gray"), named("grey"));
        assert_eq!(named("notacolor"), None);
    }

    #[test]
    fn hex_lengths() {
        assert_eq!(parse_hex("234"), rgba(0x22, 0x33, 0x44, 255));
        assert_eq!(parse_hex("2348"), rgba(0x22, 0x33, 0x44, 0x88));
        assert_eq!(parse_hex("FEDCBA"), rgba(254, 220, 186, 255));
        assert_eq!(parse_hex("fedcba98"), rgba(254, 220, 186, 152));
        for bad in [
            "",
            "1",
            "12",
            "12345",
            "1234567",
            "123456789",
            "fffffg",
            "+12",
            "é1",
            "é",
            "ééé",
        ] {
            assert_eq!(parse_hex(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn rgb_channels_and_alpha() {
        assert_eq!(parse_rgb("1, 2, 3"), rgba(1, 2, 3, 255));
        assert_eq!(parse_rgb("100%, 0%, 50%"), rgba(255, 0, 128, 255));
        assert_eq!(parse_rgb("2, 3, 4, 0.5"), rgba(2, 3, 4, 128));
        assert_eq!(parse_rgb("20, 10, 0, -10"), rgba(20, 10, 0, 0));
        assert_eq!(parse_rgb("100, 200, 300"), rgba(100, 200, 255, 255));
        assert_eq!(parse_rgb("10%, 20, 30%"), None);
    }

    #[test]
    fn parse_color_dispatches() {
        assert_eq!(parse_color("#f0f4f8"), rgba(240, 244, 248, 255));
        assert_eq!(parse_color("#FFF"), rgba(255, 255, 255, 255));
        assert_eq!(parse_color("RED"), rgba(255, 0, 0, 255));
        assert_eq!(parse_color("rgb(1, 2, 3)"), rgba(1, 2, 3, 255));
        assert_eq!(parse_color(" RGBA(1, 2, 3, 0) "), rgba(1, 2, 3, 0));
    }

    #[test]
    fn invalid_colors_are_rejected() {
        for s in [
            "",
            "4",
            "top",
            "current-Color",
            "blac\u{212A}",
            "#",
            "#12",
            "#fffffg",
            "rgb",
            "rgb(",
            "rgb()",
            "rgb(1)",
            "rgb(1, 2, 3",
            "rgb(none, none, none)",
            "rgb(10%, 50%, 0)",
            "rgb(0, 0 0)",
            "rgb(0 0, 0)",
            "rgb(,0, 0, 0)",
            "rgb(0, 0, 0,)",
            "rgb(0, 0, 0deg)",
            "rgb(257, 0, 5 / 0)",
            "srgb(0 0 0)",
            "red blue",
        ] {
            assert_eq!(parse_color(s), None, "{s:?}");
        }
    }
}
