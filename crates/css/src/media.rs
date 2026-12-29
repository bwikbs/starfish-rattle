// Ported from starfish-rs crates/css/src/parser.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! Media queries (Media Queries 4), judged as they are read.

use crate::absolute_unit;
use crate::parser::{Blocks, Spanned, split_commas, tokenize, trim_whitespace};
use crate::tokenizer::Token;

/// What `@media` asks about, in px. It is a screen of one device pixel per px, which is light and has
/// nothing to point with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Media {
    pub width: f32,
    pub height: f32,
}

impl Default for Media {
    fn default() -> Media {
        Media { width: 800.0, height: 600.0 }
    }
}

/// How deep parentheses can nest. What is deeper is unknown.
const MAX_DEPTH: usize = 32;

/// Whether one of the queries in the comma list `query` is true. Those that can't be read are false, and
/// an empty text is true.
pub fn media_matches(query: &str, media: &Media) -> bool {
    let toks = tokenize(query);
    tokens_match(&toks[..toks.len() - 1], media)
}

/// [`media_matches`] for text that has been cut into tokens.
pub(crate) fn tokens_match(toks: &[Spanned], media: &Media) -> bool {
    let toks = trim_whitespace(toks);
    let blocks = Blocks::new(toks);
    toks.is_empty() || split_commas(toks).into_iter().any(|part: &[Spanned]| media.query(part, &blocks) == Some(true))
}

fn tok(toks: &[Spanned], i: usize) -> Option<&Token> {
    toks.get(i).map(|t: &Spanned| &t.tok)
}

/// What is after `word` and whitespace, if `toks` starts with it.
fn after_word<'a>(toks: &'a [Spanned], word: &str) -> Option<&'a [Spanned]> {
    match toks {
        [Spanned { tok: Token::Ident(name), .. }, rest @ ..] if name.eq_ignore_ascii_case(word) => {
            Some(trim_whitespace(rest))
        }
        _ => None,
    }
}

/// The value of a query or a condition. `None` is unknown (Media Queries 4, 3.1), which ends as false.
type Truth = Option<bool>;

/// A query or a condition that is no condition at all.
struct Invalid;

impl Media {
    /// `<media-condition> | [not | only]? <type> [and <media-condition-without-or>]?`. Invalid is as unknown.
    fn query(&self, toks: &[Spanned], blocks: &Blocks) -> Truth {
        let toks = trim_whitespace(toks);
        let not = after_word(toks, "not");
        let rest = not.or_else(|| after_word(toks, "only")).unwrap_or(toks);
        let Some(Token::Ident(kind)) = tok(rest, 0) else {
            // It reads its own `not`, and has no `only`.
            return self.condition(toks, blocks, true, 0).ok().flatten();
        };
        let kind = kind.to_ascii_lowercase();
        if matches!(kind.as_str(), "and" | "or" | "not" | "only" | "layer") {
            return None;
        }
        let is_type = matches!(kind.as_str(), "all" | "screen");
        let rest = trim_whitespace(&rest[1..]);
        let result = if rest.is_empty() {
            Some(is_type)
        } else {
            let condition = self.condition(after_word(rest, "and")?, blocks, false, 0).ok()?;
            if is_type { condition } else { Some(false) }
        };
        result.map(|r| r != not.is_some())
    }

    /// `not <in-parens>`, or some of them with `and` or, if `with_or`, `or` between them.
    fn condition(&self, toks: &[Spanned], blocks: &Blocks, with_or: bool, depth: usize) -> Result<Truth, Invalid> {
        if let Some(rest) = after_word(toks, "not") {
            let (result, rest) = self.in_parens(rest, blocks, depth)?;
            return if rest.is_empty() { Ok(result.map(|r: bool| !r)) } else { Err(Invalid) };
        }
        let (mut result, mut rest) = self.in_parens(toks, blocks, depth)?;
        // One that is true decides for `or`, and one that is false for `and`.
        let decides = with_or && after_word(rest, "or").is_some();
        while !rest.is_empty() {
            let next;
            let after = after_word(rest, if decides { "or" } else { "and" }).ok_or(Invalid)?;
            (next, rest) = self.in_parens(after, blocks, depth)?;
            result = if result == Some(decides) || next == Some(decides) {
                Some(decides)
            } else {
                result.and(next)
            };
        }
        Ok(result)
    }

    /// `( <condition> )`, `( <feature> )` or anything else in parentheses, which is unknown, at the start of
    /// `toks`, and what is after it.
    fn in_parens<'a>(&self, toks: &'a [Spanned], blocks: &Blocks, depth: usize) -> Result<(Truth, &'a [Spanned]), Invalid> {
        let Some(Token::LeftParen | Token::Function(_)) = tok(toks, 0) else { return Err(Invalid) };
        let (len, closed) = blocks.len(toks);
        let result = if depth >= MAX_DEPTH || tok(toks, 0) != Some(&Token::LeftParen) {
            None
        } else {
            let inner = trim_whitespace(&toks[1..if closed { len - 1 } else { len }]);
            self.condition(inner, blocks, true, depth + 1).unwrap_or_else(|_: Invalid| self.feature(inner))
        };
        Ok((result, trim_whitespace(&toks[len..])))
    }

    /// `width`, `min-width: 1px`, `width >= 1px` or `1px <= width < 2px`.
    fn feature(&self, toks: &[Spanned]) -> Truth {
        // The longest value before one is `1 / 1` and a space. All conditions around a long text would look through it.
        let Some(at) = toks.iter().take(7).position(|t: &Spanned| matches!(t.tok, Token::Colon | Token::Delim('<' | '>' | '='))) else {
            let name = name_of(toks)?;
            return match self.words(&name) {
                Some((actual, _)) => Some(!matches!(actual, "none" | "no-preference")),
                None => self.range(&name).map(|(actual, _)| actual != 0.0),
            };
        };
        let first = trim_whitespace(&toks[..at]);
        if toks[at].tok == Token::Colon {
            return self.plain(&name_of(first)?, trim_whitespace(&toks[at + 1..]));
        }
        let (op, rest) = comparison(&toks[at..])?;
        if let Some((actual, unit)) = name_of(first).and_then(|name| self.range(&name)) {
            return Some(op.holds(actual, self.value(rest, unit)?, unit));
        }
        // The value is first, and a second one may be last.
        let name = name_of(&rest[..rest.len().min(1)])?;
        let (actual, unit) = self.range(&name)?;
        let holds = Comparison { order: -op.order, ..op }.holds(actual, self.value(first, unit)?, unit);
        let rest = trim_whitespace(&rest[1..]);
        if rest.is_empty() {
            return Some(holds);
        }
        let (second, rest) = comparison(rest)?;
        if op.order == 0 || op.order != second.order {
            return None;
        }
        Some(second.holds(actual, self.value(rest, unit)?, unit) && holds)
    }

    /// `name: value`.
    fn plain(&self, name: &str, value: &[Spanned]) -> Truth {
        if let Some((actual, words)) = self.words(name) {
            let word = name_of(value)?;
            return words.contains(&word.as_str()).then_some(word == actual);
        }
        let prefixes = [("min-", 1, ""), ("max-", -1, ""), ("-webkit-min-", 1, "-webkit-"), ("-webkit-max-", -1, "-webkit-")];
        let ordered = prefixes.iter().find_map(|(prefix, order, kept)| {
            name.strip_prefix(prefix).map(|rest: &str| (*order, format!("{kept}{rest}")))
        });
        let (order, name) = ordered.unwrap_or_else(|| (0, name.to_string()));
        let (actual, unit) = self.range(&name)?;
        Some(Comparison { order, or_equal: true }.holds(actual, self.value(value, unit)?, unit))
    }

    /// The value here and all values of a feature whose values are words.
    // shortcut: what is neither here nor in `range`, such as `scan`, is unknown, so it is false even
    // after `not`; add one when a page needs it.
    fn words(&self, name: &str) -> Option<(&'static str, &'static [&'static str])> {
        Some(match name {
            "orientation" => {
                let portrait = self.height >= self.width;
                (if portrait { "portrait" } else { "landscape" }, &["portrait", "landscape"])
            }
            "hover" | "any-hover" => ("none", &["none", "hover"]),
            "pointer" | "any-pointer" => ("none", &["none", "coarse", "fine"]),
            "prefers-color-scheme" => ("light", &["light", "dark"]),
            "prefers-reduced-motion" | "prefers-reduced-transparency" => {
                ("no-preference", &["no-preference", "reduce"])
            }
            "prefers-contrast" => ("no-preference", &["no-preference", "more", "less", "custom"]),
            "forced-colors" => ("none", &["none", "active"]),
            "color-gamut" => ("srgb", &["srgb", "p3", "rec2020"]),
            "update" => ("fast", &["none", "slow", "fast"]),
            "display-mode" => {
                let modes = &["browser", "standalone", "fullscreen", "minimal-ui", "window-controls-overlay",
                    "picture-in-picture", "tabbed"];
                ("browser", modes)
            }
            // Unlike in Chrome, as no script runs here.
            "scripting" => ("none", &["none", "initial-only", "enabled"]),
            _ => return None,
        })
    }

    /// The value here of a feature whose values have an order.
    fn range(&self, name: &str) -> Option<(f32, Unit)> {
        Some(match name {
            "width" | "device-width" => (self.width, Unit::Px),
            "height" | "device-height" => (self.height, Unit::Px),
            "aspect-ratio" | "device-aspect-ratio" => (self.width / self.height, Unit::Ratio),
            "resolution" => (1.0, Unit::Dppx),
            "-webkit-device-pixel-ratio" => (1.0, Unit::Number),
            "color" => (8.0, Unit::Number),
            "monochrome" | "grid" => (0.0, Unit::Number),
            _ => return None,
        })
    }

    // shortcut: no `calc()`, whose reader is in starfish_style; move it here if a page has one in a query.
    fn value(&self, toks: &[Spanned], unit: Unit) -> Option<f32> {
        let (first, rest) = toks.split_first()?;
        let more = trim_whitespace(rest);
        match (unit, &first.tok) {
            (Unit::Px, Token::Dimension { value, unit }) if more.is_empty() => Some(value * match unit.as_str() {
                // The initial font size, whatever that of the page is.
                "em" | "rem" => 16.0,
                "vw" => self.width / 100.0,
                "vh" => self.height / 100.0,
                unit => absolute_unit(unit)?,
            }),
            (Unit::Px, Token::Number(n)) if more.is_empty() && *n == 0.0 => Some(0.0),
            (Unit::Dppx, Token::Dimension { value, unit }) if more.is_empty() && *value >= 0.0 => match unit.as_str() {
                "dppx" | "x" => Some(*value),
                "dpi" => Some(value / 96.0),
                "dpcm" => Some(value * 2.54 / 96.0),
                _ => None,
            },
            (Unit::Number | Unit::Ratio, Token::Number(n)) if more.is_empty() && *n >= 0.0 => Some(*n),
            (Unit::Ratio, Token::Number(a)) if *a >= 0.0 && tok(more, 0) == Some(&Token::Delim('/')) => {
                Some(a / self.value(trim_whitespace(&more[1..]), Unit::Number)?)
            }
            _ => None,
        }
    }
}

/// The only word of `toks`, in lowercase.
fn name_of(toks: &[Spanned]) -> Option<String> {
    match toks {
        [Spanned { tok: Token::Ident(name), .. }] => Some(name.to_ascii_lowercase()),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Unit {
    Px,
    Ratio,
    Dppx,
    Number,
}

#[derive(Clone, Copy)]
struct Comparison {
    /// -1 for `<`, 0 for `=` and 1 for `>`.
    order: i32,
    or_equal: bool,
}

/// The `<`, `<=`, `>`, `>=` or `=` that `toks` starts with, and what is after it.
fn comparison(toks: &[Spanned]) -> Option<(Comparison, &[Spanned])> {
    let order = match tok(toks, 0)? {
        Token::Delim('<') => -1,
        Token::Delim('>') => 1,
        Token::Delim('=') => 0,
        _ => return None,
    };
    let two = order != 0 && tok(toks, 1) == Some(&Token::Delim('='));
    Some((Comparison { order, or_equal: order == 0 || two }, trim_whitespace(&toks[if two { 2 } else { 1 }..])))
}

impl Comparison {
    fn holds(self, actual: f32, value: f32, unit: Unit) -> bool {
        // As in Chrome, so that 18.7501em is 300px.
        let near = if unit == Unit::Px { 1.0 / 64.0 } else { 0.0 };
        (self.or_equal && (actual - value).abs() <= near)
            || (self.order < 0 && actual < value)
            || (self.order > 0 && actual > value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::component_len;

    /// What Chrome 159 says in a frame of 300 x 200.
    fn check(want: bool, queries: &[&str]) {
        let media = Media { width: 300.0, height: 200.0 };
        for query in queries {
            assert_eq!(media_matches(query, &media), want, "{query:?}");
        }
    }

    #[test]
    fn media_max_width_captured() {
        check(true, &["(min-width:300px)", "(max-width:300px)", "(width:300px)", "( WIDTH : 300PX )", "(min-width:-1px)"]);
        check(false, &["(min-width:301px)", "(max-width:299px)", "(width:299px)", "(min-width:1)", "(min-width)"]);
        check(true, &["(min-height:200px) and (max-height:200px)", "(height)", "(min-width:0)", "(min-width:18.75rem)"]);
        // Two lengths up to 1/64px from each other are equal, but not for `<`.
        check(true, &["(max-width:299.99px)", "(min-width:300.01px)", "(width:300.01px)", "(width<300.01px)"]);
        check(false, &["(max-width:299.98px)", "(min-width:300.02px)", "(width<299.99px)", "(width>300.01px)"]);
    }

    #[test]
    fn media_lengths_in_em_are_sixteen_px() {
        check(true, &["(min-width:18.75em)", "(min-width:18.75rem)", "(18em < width)", "(min-width:100vw)", "(min-width:3in)"]);
        check(false, &["(min-width:19em)", "(19rem < width)", "(min-width:101vw)", "(max-width:149vh)", "(max-width:3in) and (min-width:80mm)"]);
        check(false, &["not (min-width:50%)", "not (min-width:1foo)"]);
    }

    #[test]
    fn media_screen_and_min_width() {
        check(true, &["screen and (min-width:300px)", "only SCREEN and (width) and (height)", "all", "(width)and (height)"]);
        check(false, &["screen and (min-width:301px)", "print and (width)", "screen and (width:1px) and (height)"]);
        check(false, &["screen and(width)", "(width) and(height)", "screen (width)", "screen and", "(width) and", "and (width)"]);
        check(false, &["screen and (width) or (height)", "(width) and (height) or (width)", "(width) or (height) and (width)"]);
        check(false, &["only (width)", "(only screen)", "(screen)", "screen screen", "and", "or", "not", "only", "layer", "[width]"]);
    }

    #[test]
    fn media_comma_is_or() {
        check(true, &["print,screen", "screen,,print", "foo bar,screen", "screen,", " , screen", "", "  ", "/**/"]);
        check(false, &["print,tv", ",", "(width:1px),print", "(width,height)"]);
        check(true, &["(width:1px) or (height)", "(width) or (width:1px)", "((width,height)) or (width)"]);
    }

    #[test]
    fn media_not_screen() {
        check(false, &["not screen", "not all", "not all and (width)", "not (width)", "not (width:1px) and (height)"]);
        check(true, &["not print", "not foo", "not print and (width:1px)", "not all and (width:1px)", "not (width:1px)"]);
        check(true, &["(height) and (not (width:1px))", "screen and not (width:1px)", "not ((width) and (width:1px))"]);
        check(false, &["(height) and not (width:1px)", "screen and not (width:1px) and (height)", "not(width:1px)"]);
        check(false, &["not not screen", "not only screen", "(not screen)", "not and", "not or", "not layer"]);
        // What is not on this medium is false, whether the rest is known or not.
        check(true, &["not print and (foo)", "not foo and foo(1)"]);
        check(false, &["not all and (foo)"]);
    }

    #[test]
    fn media_orientation_portrait() {
        check(true, &["(orientation:landscape)", "(orientation)"]);
        check(false, &["(orientation:portrait)", "(min-orientation:landscape)", "(orientation=landscape)"]);
        assert!(media_matches("(orientation:portrait)", &Media { width: 5.0, height: 5.0 }));
    }

    #[test]
    fn media_malformed_no_panic() {
        check(false, &["(", ")", "()", "(((", "(min-width:", "(min-width:)", "(<", "(1px<", "(1px<width<", "(:)", "(1px:width)"]);
        check(true, &["(width:300px", "((width", "screen, ("]);
        let nested = |n: usize| "(".repeat(n) + "(width)" + &")".repeat(n);
        check(true, &[&nested(MAX_DEPTH - 1)]);
        check(false, &[&nested(MAX_DEPTH), &nested(100_000), &"(".repeat(100_000), &"not ".repeat(100_000)]);
        // A size that is no number compares as nothing does.
        let odd = Media { width: f32::NAN, height: 0.0 };
        assert!(!media_matches("(min-width:0), (max-width:0), (min-aspect-ratio:1)", &odd));
    }

    /// Of a few, as other programs run beside this one.
    fn least_time(f: impl Fn()) -> std::time::Duration {
        let once = |_| {
            let start = std::time::Instant::now();
            f();
            start.elapsed()
        };
        (0..5).map(once).min().unwrap()
    }

    /// However deep the parentheses are, their text is read a few times. It was read twice for each of 32 levels.
    #[test]
    fn media_reads_nested_parentheses_once() {
        let nested = |inner: &str, after: &str| "(".repeat(MAX_DEPTH) + &inner.repeat(100_000) + &after.repeat(MAX_DEPTH);
        for text in ["(".repeat(200_000), nested("x ", " x)"), nested("()", "()")] {
            let toks = tokenize(&text);
            let toks = &toks[..toks.len() - 1];
            let read = least_time(|| assert_eq!(component_len(toks).0, toks.len()));
            let judged = least_time(|| assert!(!tokens_match(toks, &Media::default())));
            // It was 64 times, and is 3. On a busy computer it was seen at 10.
            assert!(judged < 24 * read, "{judged:?}, and {read:?} to read it");
        }
    }

    #[test]
    fn media_unknown_feature() {
        // Neither they nor their opposites are true.
        check(false, &["(scan:progressive)", "not (scan:progressive)", "foo(1)", "not foo(1)", "(foo bar)", "not (foo bar)"]);
        check(false, &["not (hover:foo)", "not (orientation:foo)", "not (min-width:foo)", "(unknown) and (width)"]);
        check(false, &["not ((unknown) or (width))", "not ((unknown) or (width:1px))", "(width:1px) or (unknown)"]);
        check(true, &["(unknown) or (width)", "(width) or foo(1)", "not ((unknown) and (width:1px))", "not ((width:1px) and ())"]);
    }

    #[test]
    fn media_features_parse() {
        check(true, &["(hover:none)", "(any-hover:none)", "(pointer:none)", "(prefers-color-scheme)", "(prefers-color-scheme:Light)"]);
        check(false, &["(hover)", "(hover:hover)", "(pointer)", "(pointer:fine)", "(prefers-color-scheme:dark)", "(hover:none none)"]);
        check(true, &["(prefers-reduced-motion:no-preference)", "(prefers-contrast:no-preference)", "(forced-colors:none)"]);
        check(false, &["(prefers-reduced-motion)", "(prefers-reduced-motion:reduce)", "(prefers-contrast:more)", "(forced-colors)"]);
        check(false, &["not (prefers-color-scheme:no-preference)", "not (prefers-contrast:high)"]);

        check(true, &["(aspect-ratio:3/2)", "(aspect-ratio: 1.5)", "(min-aspect-ratio:1)", "(1/1<aspect-ratio<2/1)", "(1 / 1 < aspect-ratio)", "(device-width)"]);
        check(false, &["(max-aspect-ratio:1/1)", "(aspect-ratio:1px)", "not (min-aspect-ratio:-1/1)", "(min-aspect-ratio:-1/1)", "(min-aspect-ratio:-1)", "(aspect-ratio:1.4999)"]);
        check(true, &["(resolution:1dppx)", "(resolution:96dpi)", "(max-resolution:1.5x)", "(-webkit-min-device-pixel-ratio:1)"]);
        check(false, &["(min-resolution:192dpi)", "(-webkit-min-device-pixel-ratio:2)", "(37dpcm > resolution)", "(resolution:1)"]);
        check(false, &["not (max-resolution:-1dppx)", "(-webkit-min-width:1px)", "(min-min-width:1px)", "(-webkit-device-pixel-ratio:1/1)"]);
        check(true, &["(-webkit-max-device-pixel-ratio:1.5)", "(-webkit-device-pixel-ratio)"]);
    }

    #[test]
    fn media_of_a_color_screen() {
        check(true, &["screen and (color)", "(color:8)", "(min-color:1)", "(max-color:8)", "(1<=color<9)", "(monochrome:0)"]);
        check(false, &["not (color)", "(color:1)", "(min-color:9)", "(max-color:7)", "(monochrome)", "(min-monochrome:1)"]);
        check(true, &["not (monochrome)", "not (grid)", "(grid:0)", "(update)", "(update:fast)", "not (update:slow)"]);
        check(false, &["(grid)", "(grid:1)", "(update:none)", "not (update:x)", "(color:1px)"]);
        check(true, &["(display-mode:browser)", "not (display-mode:standalone)", "(color-gamut:srgb)", "not (color-gamut:p3)"]);
        check(false, &["(display-mode:fullscreen)", "not (display-mode:x)", "(color-gamut:rec2020)", "not (color-gamut:x)"]);
        // Chrome runs scripts, so there it is the other way round.
        check(true, &["(scripting:none)", "not (scripting)"]);
        check(false, &["(scripting)", "(scripting:enabled)", "(scripting:initial-only)", "not (scripting:x)"]);
    }

    #[test]
    fn media_ranges() {
        check(true, &["(width=300px)", "(width<=300px)", "(300px>=width)", "(200px<width<400px)", "(400px>width>=300px)", "(299px < width)"]);
        check(false, &["(width<300px)", "(300px<width)", "(200px<width>100px)", "(300px=width=300px)", "(200px<=width<=300)"]);
        check(false, &["(200px<width<300px)", "(300px<width<400px)", "(400px>width>300px)", "(300px>width>200px)"]);
        check(false, &["(width < = 400px)", "(width =< 400px)", "(min-width>1px)", "(hover=none)", "(1px<hover)", "(width<400px<500px)"]);
    }
}
