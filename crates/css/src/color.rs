// Ported from starfish-rs crates/css/src/color.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! `#hex`, `rgb()`, `rgba()` and the basic color names.

use crate::model::Rgba;
use crate::tokenizer::{Token, Tokenizer};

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

/// The text between the parentheses of `rgb()` or `rgba()`: `1, 2, 3, 50%` or `1 2 3 / 50%`.
// shortcut: no `calc()` and no `from <color>`, add them when a page needs one.
pub fn parse_rgb(raw_args: &str) -> Option<Rgba> {
    let mut tokenizer = Tokenizer::new(raw_args);
    let mut toks = Vec::new();
    loop {
        match tokenizer.next_token() {
            Token::Eof => break,
            Token::Whitespace => {}
            tok => toks.push(tok),
        }
    }
    let opaque = Token::Number(1.0);
    let (r, g, b, alpha, legacy) = match toks.as_slice() {
        [r, Token::Comma, g, Token::Comma, b] => (r, g, b, &opaque, true),
        [r, Token::Comma, g, Token::Comma, b, Token::Comma, alpha] => (r, g, b, alpha, true),
        [r, g, b] => (r, g, b, &opaque, false),
        [r, g, b, Token::Delim('/'), alpha] => (r, g, b, alpha, false),
        _ => return None,
    };
    // CSS Color 4, 5.1: with commas, all numbers or all percentages, and no `none`.
    let percent = |t: &Token| matches!(t, Token::Percentage(_));
    if legacy && (percent(g) != percent(r) || percent(b) != percent(r)) {
        return None;
    }
    // `full` is what 100% stands for.
    let value = |t: &Token, full: f32| match t {
        Token::Number(n) => Some(*n),
        Token::Percentage(p) => Some(p / 100.0 * full),
        Token::Ident(name) if !legacy && name.eq_ignore_ascii_case("none") => Some(0.0),
        _ => None,
    };
    let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    Some(Rgba {
        r: byte(value(r, 255.0)?),
        g: byte(value(g, 255.0)?),
        b: byte(value(b, 255.0)?),
        a: byte(value(alpha, 1.0)? * 255.0),
    })
}

/// `"#f0f4f8"`, `"red"` or `"rgb(1, 2, 3)"`, in any case.
pub fn parse_color(s: &str) -> Option<Rgba> {
    let s = s.trim().to_ascii_lowercase();
    if let Some(body) = s.strip_prefix('#') {
        return parse_hex(body);
    }
    match s.strip_prefix("rgb(").or_else(|| s.strip_prefix("rgba(")) {
        // The end of the input closes a function.
        Some(args) => parse_rgb(args.strip_suffix(')').unwrap_or(args)),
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
        assert_eq!(parse_hex("1a7"), rgba(0x11, 0xaa, 0x77, 255));
        assert_eq!(parse_hex("1a7C"), rgba(0x11, 0xaa, 0x77, 0xcc));
        assert_eq!(parse_hex("0B16c4"), rgba(11, 22, 196, 255));
        assert_eq!(parse_hex("0b16c47f"), rgba(11, 22, 196, 127));
        for bad in [
            "",
            "a",
            "ab",
            "abcde",
            "abcdef0",
            "abcdef012",
            "abcdeg",
            "+ab",
            "é1",
            "é",
            "ééé",
        ] {
            assert_eq!(parse_hex(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn rgb_with_commas() {
        assert_eq!(parse_rgb("1, 2, 3"), rgba(1, 2, 3, 255));
        assert_eq!(parse_rgb("100%,0%,50%"), rgba(255, 0, 128, 255));
        assert_eq!(parse_rgb("7, 8, 9, 0.5"), rgba(7, 8, 9, 128));
        assert_eq!(parse_rgb("7, 8, 9, 50%"), rgba(7, 8, 9, 128));
        assert_eq!(parse_rgb("-7, 99.6, 1e9, -2"), rgba(0, 100, 255, 0));
        assert_eq!(parse_rgb("7, 80%, 9"), None);
        assert_eq!(parse_rgb("7, none, 9"), None);
        assert_eq!(parse_rgb("7, 8, 9 / 0.5"), None);
    }

    #[test]
    fn rgb_with_spaces() {
        assert_eq!(parse_rgb("1 2 3"), rgba(1, 2, 3, 255));
        assert_eq!(parse_rgb("1 2 3 / 50%"), rgba(1, 2, 3, 128));
        assert_eq!(parse_rgb("1 2 3/.25"), rgba(1, 2, 3, 64));
        assert_eq!(parse_rgb("100% 20 None / none"), rgba(255, 20, 0, 0));
        // Two numbers need no space if the second has a sign.
        assert_eq!(parse_rgb("1 2-3"), rgba(1, 2, 0, 255));
        assert_eq!(parse_rgb("1 2+3"), rgba(1, 2, 3, 255));
        for bad in [
            "1 2",
            "1 2 3 4",
            "1 2 3 /",
            "1 2 3 / 1 1",
            "/ 1 2 3",
            "1 2px 3",
            "1 2-a",
            "1 2 3 | 1",
            "1 2 3 , 1",
            "1 2 3 \\ 1",
            "1 2 3 1 /",
            "1 2 3 // 1",
        ] {
            assert_eq!(parse_rgb(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn rgb_ignores_comments() {
        assert_eq!(parse_rgb("1,/*c*/2,3/* , 4 */"), rgba(1, 2, 3, 255));
        assert_eq!(parse_rgb("1/**/2/**/3"), rgba(1, 2, 3, 255));
    }

    #[test]
    fn parse_color_dispatches() {
        assert_eq!(parse_color("#f0f4f8"), rgba(240, 244, 248, 255));
        assert_eq!(parse_color("#FFF"), rgba(255, 255, 255, 255));
        assert_eq!(parse_color("Red"), rgba(255, 0, 0, 255));
        assert_eq!(parse_color("rgb(1, 2, 3)"), rgba(1, 2, 3, 255));
        assert_eq!(parse_color(" RGBA(1 2 3 / 0) "), rgba(1, 2, 3, 0));
        assert_eq!(parse_color("rgb(1, 2, 3"), rgba(1, 2, 3, 255));
    }

    #[test]
    fn invalid_colors_are_rejected() {
        for s in [
            "",
            " ",
            "12",
            "reddish",
            "red green",
            "#",
            "#ab",
            "#12345z",
            "# abc",
            "rgb",
            "rgb(",
            "rgb()",
            "rgb (1, 2, 3)",
            "rgb(1, 2)",
            "rgb(1, 2, 3))",
            "rgb(1, 2, 3) x",
            "rgb(1,, 2)",
            "rgb(a, b, c)",
            "rgb(inf, 0, 0)",
            "hsl(1, 2%, 3%)",
            "é",
        ] {
            assert_eq!(parse_color(s), None, "{s:?}");
        }
    }
}
