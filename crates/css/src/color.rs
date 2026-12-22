// Ported from starfish-rs crates/css/src/color.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! `#hex`, `rgb()`, `rgba()` and the named colors.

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

/// The named colors of CSS Color 4, 6.1, as `0xrrggbb`. Sorted.
static NAMED: &[(&str, u32)] = &[
    ("aliceblue", 0xf0f8ff), ("antiquewhite", 0xfaebd7), ("aqua", 0x00ffff), ("aquamarine", 0x7fffd4),
    ("azure", 0xf0ffff), ("beige", 0xf5f5dc), ("bisque", 0xffe4c4), ("black", 0x000000),
    ("blanchedalmond", 0xffebcd), ("blue", 0x0000ff), ("blueviolet", 0x8a2be2), ("brown", 0xa52a2a),
    ("burlywood", 0xdeb887), ("cadetblue", 0x5f9ea0), ("chartreuse", 0x7fff00), ("chocolate", 0xd2691e),
    ("coral", 0xff7f50), ("cornflowerblue", 0x6495ed), ("cornsilk", 0xfff8dc), ("crimson", 0xdc143c),
    ("cyan", 0x00ffff), ("darkblue", 0x00008b), ("darkcyan", 0x008b8b), ("darkgoldenrod", 0xb8860b),
    ("darkgray", 0xa9a9a9), ("darkgreen", 0x006400), ("darkgrey", 0xa9a9a9), ("darkkhaki", 0xbdb76b),
    ("darkmagenta", 0x8b008b), ("darkolivegreen", 0x556b2f), ("darkorange", 0xff8c00),
    ("darkorchid", 0x9932cc), ("darkred", 0x8b0000), ("darksalmon", 0xe9967a), ("darkseagreen", 0x8fbc8f),
    ("darkslateblue", 0x483d8b), ("darkslategray", 0x2f4f4f), ("darkslategrey", 0x2f4f4f),
    ("darkturquoise", 0x00ced1), ("darkviolet", 0x9400d3), ("deeppink", 0xff1493), ("deepskyblue", 0x00bfff),
    ("dimgray", 0x696969), ("dimgrey", 0x696969), ("dodgerblue", 0x1e90ff), ("firebrick", 0xb22222),
    ("floralwhite", 0xfffaf0), ("forestgreen", 0x228b22), ("fuchsia", 0xff00ff), ("gainsboro", 0xdcdcdc),
    ("ghostwhite", 0xf8f8ff), ("gold", 0xffd700), ("goldenrod", 0xdaa520), ("gray", 0x808080),
    ("green", 0x008000), ("greenyellow", 0xadff2f), ("grey", 0x808080), ("honeydew", 0xf0fff0),
    ("hotpink", 0xff69b4), ("indianred", 0xcd5c5c), ("indigo", 0x4b0082), ("ivory", 0xfffff0),
    ("khaki", 0xf0e68c), ("lavender", 0xe6e6fa), ("lavenderblush", 0xfff0f5), ("lawngreen", 0x7cfc00),
    ("lemonchiffon", 0xfffacd), ("lightblue", 0xadd8e6), ("lightcoral", 0xf08080), ("lightcyan", 0xe0ffff),
    ("lightgoldenrodyellow", 0xfafad2), ("lightgray", 0xd3d3d3), ("lightgreen", 0x90ee90),
    ("lightgrey", 0xd3d3d3), ("lightpink", 0xffb6c1), ("lightsalmon", 0xffa07a), ("lightseagreen", 0x20b2aa),
    ("lightskyblue", 0x87cefa), ("lightslategray", 0x778899), ("lightslategrey", 0x778899),
    ("lightsteelblue", 0xb0c4de), ("lightyellow", 0xffffe0), ("lime", 0x00ff00), ("limegreen", 0x32cd32),
    ("linen", 0xfaf0e6), ("magenta", 0xff00ff), ("maroon", 0x800000), ("mediumaquamarine", 0x66cdaa),
    ("mediumblue", 0x0000cd), ("mediumorchid", 0xba55d3), ("mediumpurple", 0x9370db),
    ("mediumseagreen", 0x3cb371), ("mediumslateblue", 0x7b68ee), ("mediumspringgreen", 0x00fa9a),
    ("mediumturquoise", 0x48d1cc), ("mediumvioletred", 0xc71585), ("midnightblue", 0x191970),
    ("mintcream", 0xf5fffa), ("mistyrose", 0xffe4e1), ("moccasin", 0xffe4b5), ("navajowhite", 0xffdead),
    ("navy", 0x000080), ("oldlace", 0xfdf5e6), ("olive", 0x808000), ("olivedrab", 0x6b8e23),
    ("orange", 0xffa500), ("orangered", 0xff4500), ("orchid", 0xda70d6), ("palegoldenrod", 0xeee8aa),
    ("palegreen", 0x98fb98), ("paleturquoise", 0xafeeee), ("palevioletred", 0xdb7093),
    ("papayawhip", 0xffefd5), ("peachpuff", 0xffdab9), ("peru", 0xcd853f), ("pink", 0xffc0cb),
    ("plum", 0xdda0dd), ("powderblue", 0xb0e0e6), ("purple", 0x800080), ("rebeccapurple", 0x663399),
    ("red", 0xff0000), ("rosybrown", 0xbc8f8f), ("royalblue", 0x4169e1), ("saddlebrown", 0x8b4513),
    ("salmon", 0xfa8072), ("sandybrown", 0xf4a460), ("seagreen", 0x2e8b57), ("seashell", 0xfff5ee),
    ("sienna", 0xa0522d), ("silver", 0xc0c0c0), ("skyblue", 0x87ceeb), ("slateblue", 0x6a5acd),
    ("slategray", 0x708090), ("slategrey", 0x708090), ("snow", 0xfffafa), ("springgreen", 0x00ff7f),
    ("steelblue", 0x4682b4), ("tan", 0xd2b48c), ("teal", 0x008080), ("thistle", 0xd8bfd8),
    ("tomato", 0xff6347), ("turquoise", 0x40e0d0), ("violet", 0xee82ee), ("wheat", 0xf5deb3),
    ("white", 0xffffff), ("whitesmoke", 0xf5f5f5), ("yellow", 0xffff00), ("yellowgreen", 0x9acd32),
];

/// A named color of CSS Color 4, or `transparent`. Expects lowercase.
pub fn named(name: &str) -> Option<Rgba> {
    if name == "transparent" {
        return Some(Rgba { r: 0, g: 0, b: 0, a: 0 });
    }
    let i = NAMED.binary_search_by(|entry| entry.0.cmp(name)).ok()?;
    let [_, r, g, b] = NAMED[i].1.to_be_bytes();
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

    /// The checksum is of the table in the specification, which Chrome 159 agrees with.
    #[test]
    fn named_all() {
        assert_eq!(NAMED.len(), 148);
        assert!(NAMED.windows(2).all(|w| w[0].0 < w[1].0));
        let mut sum = 0_u32;
        for (name, _) in NAMED {
            let c = named(name).unwrap();
            for b in name.bytes().chain([c.r, c.g, c.b]) {
                sum = sum.wrapping_mul(31).wrapping_add(u32::from(b));
            }
        }
        assert_eq!(sum, 0x6e3bfc74);
        for (name, r, g, b) in [
            ("aliceblue", 240, 248, 255), ("orange", 255, 165, 0), ("rebeccapurple", 102, 51, 153),
            ("darkslategrey", 47, 79, 79), ("yellowgreen", 154, 205, 50),
        ] {
            assert_eq!(named(name), rgba(r, g, b, 255), "{name}");
        }
        assert_eq!(parse_color(" Orange "), rgba(255, 165, 0, 255));
        for bad in ["", "a", "zzz", "orang", "oranges", "Orange", "canvastext", "currentcolor"] {
            assert_eq!(named(bad), None, "{bad:?}");
        }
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
