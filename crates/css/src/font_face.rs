// Ported from starfish-rs crates/css/src/parser.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
// As in Chrome, but not there: ranges of weights, `unicode-range`, and what an invalid descriptor leaves.
//! The descriptors of an `@font-face`.

use crate::model::{Component, Declaration, FontFace};
use crate::parser::{Spanned, component_len, split_commas, tokenize, trim_whitespace, url_address};
use crate::tokenizer::Token;

/// How many of the addresses in a `src` are looked at.
const MAX_SOURCES: usize = 8;
/// The longest name of a family, in bytes. It is looked for with each word of a page.
pub const MAX_NAME: usize = 128;

/// `None` without a valid `font-family` and `src`. An invalid descriptor is as if it were not there, so that one before it
/// counts.
pub(crate) fn font_face(declarations: &[Declaration]) -> Option<FontFace> {
    let mut face = FontFace { family: String::new(), weight: (400, 400), italic: false, ranges: Vec::new(), sources: Vec::new() };
    for d in declarations.iter().filter(|d| !d.important) {
        match d.name.as_str() {
            "font-family" => face.family = family(&d.value.raw).unwrap_or(face.family),
            "font-weight" => face.weight = weight(&d.value.components).unwrap_or(face.weight),
            "font-style" => face.italic = is_italic(&d.value.components).unwrap_or(face.italic),
            "unicode-range" => {
                face.ranges = d.value.raw.split(',').map(range).collect::<Option<_>>().unwrap_or(face.ranges);
            }
            "src" => {
                let toks = tokenize(&d.value.raw);
                let sources: Vec<String> =
                    split_commas(&toks[..toks.len() - 1]).into_iter().filter_map(source).take(MAX_SOURCES).collect();
                if !sources.is_empty() {
                    face.sources = sources;
                }
            }
            _ => {}
        }
    }
    (!face.family.is_empty() && !face.sources.is_empty()).then_some(face)
}

/// One name, which is a string or words.
fn family(raw: &str) -> Option<String> {
    let toks = tokenize(raw);
    let toks: Vec<&Token> = toks.iter().map(|t| &t.tok).filter(|tok| !matches!(tok, Token::Whitespace | Token::Eof)).collect();
    let name = match toks[..] {
        [Token::Str(name)] => name.clone(),
        _ => {
            let words = toks.iter().map(|tok| if let Token::Ident(word) = tok { Some(word.as_str()) } else { None });
            let name = words.collect::<Option<Vec<&str>>>()?.join(" ");
            let reserved = ["inherit", "initial", "unset", "revert", "revert-layer", "default"];
            Some(name).filter(|name| !reserved.iter().any(|word| name.eq_ignore_ascii_case(word)))?
        }
    };
    (name.len() <= MAX_NAME).then_some(name)
}

/// From and to.
fn weight(value: &[Component]) -> Option<(u16, u16)> {
    let is_weight = |n: f32| (1.0..=1000.0).contains(&n);
    match value {
        [Component::Keyword(word)] if word.eq_ignore_ascii_case("normal") => Some((400, 400)),
        [Component::Keyword(word)] if word.eq_ignore_ascii_case("bold") => Some((700, 700)),
        [Component::Number(n)] if is_weight(*n) => Some((*n as u16, *n as u16)),
        [Component::Number(a), Component::Number(b)] if is_weight(*a) && is_weight(*b) => {
            Some((a.min(*b) as u16, a.max(*b) as u16))
        }
        _ => None,
    }
}

fn is_italic(value: &[Component]) -> Option<bool> {
    let (Component::Keyword(word), angles) = value.split_first()? else { return None };
    let is_angle = |c: &Component| matches!(c, Component::Dimension { unit, .. } if ["deg", "grad", "rad", "turn"].contains(&unit.as_str()));
    match word.to_ascii_lowercase().as_str() {
        "normal" if angles.is_empty() => Some(false),
        "italic" if angles.is_empty() => Some(true),
        "oblique" if angles.is_empty() => Some(true),
        "oblique" if angles.len() <= 2 && angles.iter().all(is_angle) => {
            Some(angles.iter().any(|c| !matches!(c, Component::Dimension { value: 0.0, .. })))
        }
        _ => None,
    }
}

/// `U+26`, `U+0-7F` or `U+4??`.
fn range(text: &str) -> Option<(u32, u32)> {
    let text = text.trim().strip_prefix(['U', 'u'])?.strip_prefix('+')?;
    // `from_str_radix` takes a sign, too.
    let hex = |digits: &str| {
        let is_hex = (1..=6).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_hexdigit());
        if is_hex { u32::from_str_radix(digits, 16).ok() } else { None }
    };
    let (from, to) = match text.split_once('-') {
        Some((from, to)) => (hex(from)?, hex(to)?),
        None => {
            let digits = text.trim_end_matches('?');
            let rest = text.len() - digits.len();
            (hex(&(digits.to_string() + &"0".repeat(rest)))?, hex(&(digits.to_string() + &"F".repeat(rest)))?)
        }
    };
    (from <= to && to <= 0x10_FFFF).then_some((from, to))
}

/// The address in one part of a `src`, if its `format()` can be read.
// shortcut: any `tech()` will do; look at its words when a page has a font of a kind that is not read.
fn source(part: &[Spanned]) -> Option<String> {
    let part = trim_whitespace(part);
    let (address, len) = url_address(part)?;
    let mut rest = trim_whitespace(&part[len..]);
    if is_function(rest, "format") {
        let (len, is_closed) = component_len(rest);
        let [Spanned { tok: Token::Str(name) | Token::Ident(name), .. }] = trim_whitespace(&rest[1..len - usize::from(is_closed)]) else {
            return None;
        };
        // What the file is tells its bytes.
        let known = [
            "truetype", "opentype", "collection", "woff", "woff2", "truetype-variations", "opentype-variations", "woff-variations",
            "woff2-variations",
        ];
        if !known.iter().any(|k| k.eq_ignore_ascii_case(name)) {
            return None;
        }
        rest = trim_whitespace(&rest[len..]);
    }
    let is_end = rest.is_empty() || (is_function(rest, "tech") && component_len(rest).0 == rest.len());
    is_end.then_some(address)
}

fn is_function(toks: &[Spanned], name: &str) -> bool {
    matches!(toks.first(), Some(Spanned { tok: Token::Function(f), .. }) if f.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Stylesheet, parse_stylesheet, parse_stylesheet_within};

    fn faces(css: &str) -> Vec<FontFace> {
        parse_stylesheet(css).font_faces
    }

    /// The only face, whose block has these descriptors after a family and a `src`.
    fn with(descriptors: &str) -> FontFace {
        let mut found = faces(&format!("@font-face {{ font-family: F; src: url(f.ttf); {descriptors} }}"));
        assert_eq!(found.len(), 1, "{descriptors}");
        found.remove(0)
    }

    // From starfish-rs crates/css/src/parser.rs @ 8866dd1.

    #[test]
    fn font_face_basic_url() {
        let want = FontFace { family: "MyFont".to_string(), weight: (400, 400), italic: false, ranges: vec![], sources: vec!["x.ttf".to_string()] };
        assert_eq!(faces("@font-face { font-family: \"MyFont\"; src: url(x.ttf); }"), [want]);
    }

    #[test]
    fn font_face_format_hint() {
        assert_eq!(with("src: url('a.woff') format(\"woff\")").sources, ["a.woff"]);
    }

    #[test]
    fn font_face_multiple_src_entries() {
        assert_eq!(with("src: local('Foo'), url(x.woff2) format('woff2'), url(\"x.ttf\") format(\"truetype\")").sources, ["x.woff2", "x.ttf"]);
    }

    #[test]
    fn font_face_weight_and_style() {
        let face = with("font-weight: 700; font-style: italic");
        assert_eq!((face.weight, face.italic), ((700, 700), true));
    }

    #[test]
    fn font_face_weight_keyword_bold() {
        assert_eq!(with("font-weight: bold").weight, (700, 700));
    }

    #[test]
    fn font_face_missing_family_dropped() {
        assert!(faces("@font-face { src: url(x.ttf) }").is_empty());
    }

    #[test]
    fn font_face_missing_src_dropped() {
        assert!(faces("@font-face { font-family: X }").is_empty());
    }

    #[test]
    fn font_face_alongside_rules_and_other_at_rules() {
        let css = "p { color: red } @font-face { font-family: X; src: url(x.ttf) } @keyframes k { from { top: 0 } } \
                   @media screen { @font-face { font-family: Y; src: url(y.ttf) } b { color: red } }
                   @media print { @font-face { font-family: Z; src: url(z.ttf) } } a { color: blue }";
        let Stylesheet { rules, font_faces, .. } = parse_stylesheet(css);
        assert_eq!((rules.len(), font_faces.iter().map(|f| f.family.as_str()).collect::<Vec<_>>()), (3, vec!["X", "Y"]));
    }

    #[test]
    fn font_face_blockless_recovers() {
        for start in ["@font-face;", "@font-face x { font-family: X; src: url(x.ttf) }"] {
            let sheet = parse_stylesheet(&format!("{start} p {{ color: red }}"));
            assert_eq!((sheet.font_faces.len(), sheet.rules.len()), (0, 1), "{start}");
        }
    }

    // Not from there. Each as in Chrome.

    #[test]
    fn names_of_families() {
        for (css, want) in [("'A, b'", "A, b"), ("Two   Words", "Two Words"), ("a\\62 c", "abc"), ("'inherit'", "inherit"), ("serif", "serif")] {
            assert_eq!(with(&format!("font-family: {css}")).family, want);
        }
        // The one before it counts.
        for css in ["A, B", "inherit", "'a' b", "1a", "''x", "G !important", &"x".repeat(MAX_NAME + 1)] {
            assert_eq!(with(&format!("font-family: {css}")).family, "F", "{css}");
        }
        assert_eq!(with(&format!("font-family: {}", "x".repeat(MAX_NAME))).family.len(), MAX_NAME);
        assert!(faces("@font-face { font-family: ''; src: url(x.ttf) }").is_empty());
    }

    #[test]
    fn weights_and_styles() {
        for (css, want) in [
            ("normal", (400, 400)), ("1", (1, 1)), ("1000", (1000, 1000)), ("100 900", (100, 900)), ("900 100", (100, 900)),
            ("bold; font-weight: 0", (700, 700)), ("bold; font-weight: 1001", (700, 700)), ("bold; font-weight: 1 2 3", (700, 700)),
            ("bold; font-weight: bolder", (700, 700)), ("500; font-weight: normal bold", (500, 500)),
        ] {
            assert_eq!(with(&format!("font-weight: {css}")).weight, want, "{css}");
        }
        for (css, want) in [
            ("italic", true), ("OBLIQUE", true), ("oblique 10deg", true), ("oblique 0deg 10deg", true), ("oblique 0deg", false), ("normal", false),
            ("italic; font-style: normal x", true), ("italic; font-style: italic 1deg", true), ("italic; font-style: oblique 1px", true),
            ("italic; font-style: oblique 0deg 0deg 0deg", true), ("italic; font-style: 0deg", true), ("italic; font-style: foo", true),
        ] {
            assert_eq!(with(&format!("font-style: {css}")).italic, want, "{css}");
        }
    }

    #[test]
    fn ranges_of_characters() {
        for (css, want) in [
            ("U+26", vec![(0x26, 0x26)]), ("u+0062", vec![(0x62, 0x62)]), ("U+0-7f, U+4??", vec![(0, 0x7f), (0x400, 0x4ff)]),
            ("U+????", vec![(0, 0xffff)]), ("U+0-10FFFF", vec![(0, 0x10ffff)]),
        ] {
            assert_eq!(with(&format!("unicode-range: {css}")).ranges, want, "{css}");
        }
        for css in [
            "U+61-60, U+62", "U+62, foo", "U+62 U+63", "U+110000", "U+62-110000", "U+7?-7f", "U+0000062", "U+", "U+?1", "U+-7", "U+62,", "U++62",
        ] {
            assert_eq!(with(&format!("unicode-range: {css}")).ranges, [], "{css}");
            assert_eq!(with(&format!("unicode-range: U+61; unicode-range: {css}")).ranges, [(0x61, 0x61)], "{css}");
        }
    }

    #[test]
    fn sources_that_can_be_read() {
        for css in [
            "url(a) format(truetype)", "url(a) format('TrueType')", "url(a) format('opentype')", "url(a) tech(variations)",
            "url(a) format('truetype') tech(features-opentype)", "url(a) format('truetype-variations')", "url(a) format(WOFF2)", "url(a) format('woff2-variations')", "url(a),", "'b', url(a)",
            "local(b), url( 'a' )", "url(b) format('nope'), url(a)", "url(b) format('woff', 'truetype'), url(a)", "url(b) format(), url(a)",
            "url(b) x, url(a)", "url(b) format(''), url(a)", "url(a); src: foo", "url(a); src: url(b) format('nope')", "url(b); src: url(a)",
            "url(a); src: url(b) !important", "url(b) format('truetype') format('truetype'), url(a)", "url(b) tech(x) tech(x), url(a)",
        ] {
            assert_eq!(with(&format!("src: {css}")).sources, ["a"], "{css}");
        }
        // Only the first ones count.
        let many = |n: usize| (0..n).map(|i| format!("url({i})")).collect::<Vec<_>>().join(",");
        assert_eq!([8, 9].map(|n| with(&format!("src: {}", many(n))).sources.len()), [8, 8]);
    }

    #[test]
    fn faces_count_for_the_page() {
        // Three descriptors and two ranges, and what is after them.
        let css = "@font-face{font-family:F;src:url(a);unicode-range:U+1,U+2}a{}";
        for (left, want) in [(6, (1, 1, 0)), (5, (1, 0, 0)), (4, (0, 0, 0)), (2, (0, 0, 0))] {
            let mut rest = left;
            let sheet = parse_stylesheet_within(css, &crate::Media::default(), &mut rest);
            assert_eq!((sheet.font_faces.len(), sheet.rules.len(), rest), want, "{left}");
        }
    }
}
