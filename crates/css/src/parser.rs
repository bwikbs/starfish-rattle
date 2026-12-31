// Ported from starfish-rs crates/css/src/parser.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Tokens to [`Stylesheet`]. It recovers from malformed input as CSS error handling asks.

use crate::color;
use crate::font_face::font_face;
use crate::media::{Media, tokens_match};
use crate::model::{Component, Declaration, FontFace, Rule, Stylesheet, Value};
use crate::selector::{
    AttrOp, AttrTest, Combinator, Compound, Pseudo, PseudoElement, Selector, SelectorBuilder, Specificity,
};
use crate::tokenizer::{Token, Tokenizer};

/// A token and the bytes `start..end` it covers in the source.
pub(crate) struct Spanned {
    pub tok: Token,
    start: usize,
    end: usize,
}

/// `left` is how many compound selectors and declarations the rules may have, less those that they have after it. The
/// rule that goes over it leaves nothing for those after it.
pub(crate) fn parse(css: &str, media: &Media, left: &mut usize) -> Stylesheet {
    // Not even the tokens are needed.
    if *left == 0 {
        return Stylesheet { rules: Vec::new(), imports: Vec::new(), font_faces: Vec::new() };
    }
    let mut parser = Parser::new(css, true);
    parser.left = *left;
    let rules = parser.parse_rule_list(media);
    *left = parser.left;
    Stylesheet { rules, imports: parser.imports, font_faces: parser.font_faces }
}

pub(crate) fn parse_declarations(css: &str) -> Vec<Declaration> {
    Parser::new(css, false).parse_declaration_list()
}

pub(crate) fn parse_components(css: &str) -> Vec<Component> {
    let parser = Parser::new(css, false);
    parser.classify_components(&parser.toks[..parser.toks.len() - 1], true)
}

pub(crate) fn parse_words(css: &str) -> Vec<Component> {
    let parser = Parser::new(css, false);
    parser.classify_components(&parser.toks[..parser.toks.len() - 1], false)
}

pub(crate) fn tokenize(css: &str) -> Vec<Spanned> {
    let mut tokenizer = Tokenizer::new(css);
    let mut toks: Vec<Spanned> = Vec::new();
    loop {
        tokenizer.skip_comments();
        let start = tokenizer.pos();
        let tok = tokenizer.next_token();
        let eof = tok == Token::Eof;
        toks.push(Spanned {
            tok,
            start,
            end: tokenizer.pos(),
        });
        if eof {
            return toks;
        }
    }
}

struct Parser<'a> {
    css: &'a str,
    /// Ends with `Token::Eof`.
    toks: Vec<Spanned>,
    pos: usize,
    /// Whether declarations are in a `{}` block, which a `}` ends. In a list without one a `}` is only an error.
    in_block: bool,
    /// How many `@media` blocks the cursor is in.
    open: usize,
    imports: Vec<String>,
    font_faces: Vec<FontFace>,
    /// How many compound selectors and declarations there may still be.
    left: usize,
    /// Where the cursor is in the order that at-rules have to keep.
    order: Order,
}

#[derive(PartialEq)]
enum Order {
    Start,
    /// After an `@import`, where an `@layer` ends them.
    Imports,
    /// Where an `@import` is invalid.
    Rules,
}

/// The at-rules with a block that no `@import` can follow. One that Chrome does not know is as if it were not there.
// shortcut: Chrome also takes no notice of one of these that is invalid, such as `@keyframes {}`; upgrade when a page has
// one before an `@import`.
const BLOCKS: &[&str] = &[
    "media", "supports", "layer", "container", "scope", "starting-style", "font-face", "keyframes", "-webkit-keyframes",
    "page", "property", "counter-style", "font-feature-values", "font-palette-values", "position-try",
    "view-transition", "function",
];

impl<'a> Parser<'a> {
    fn new(css: &'a str, in_block: bool) -> Parser<'a> {
        Parser { css, toks: tokenize(css), pos: 0, in_block, open: 0, imports: Vec::new(), font_faces: Vec::new(), left: usize::MAX, order: Order::Start }
    }

    fn peek(&self) -> &Token {
        &self.toks[self.pos].tok
    }

    /// Moves to the next token, but never past `Token::Eof`.
    fn bump(&mut self) {
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
    }

    fn skip_whitespace(&mut self) {
        while *self.peek() == Token::Whitespace {
            self.bump();
        }
    }

    fn parse_rule_list(&mut self, media: &Media) -> Vec<Rule> {
        let mut rules = Vec::new();
        loop {
            match self.peek() {
                _ if self.left == 0 => return rules,
                Token::Eof => return rules,
                Token::AtKeyword(_) => self.at_rule(media),
                Token::RightBrace if self.open > 0 => {
                    self.open -= 1;
                    self.bump();
                }
                // `<!--` and `-->` are nothing here, but part of whatever they are in elsewhere.
                Token::Whitespace | Token::Cdo | Token::Cdc => self.bump(),
                // Also from a stray `}` or `;`, which costs the rule after it (CSS Syntax 3, 5.5.3).
                _ => {
                    if let Some(rule) = self.parse_qualified_rule() {
                        self.order = Order::Rules;
                        rules.push(rule);
                    }
                }
            }
        }
    }

    /// Moves past one component value. Does not move from `Token::Eof`.
    fn skip_component(&mut self) {
        self.pos += component_len(&self.toks[self.pos..]).0;
    }

    /// Enters the block of an `@media` that is true, and skips any other at-rule with its `;` or block. Keeps the
    /// address of an `@import`, and an `@font-face`.
    fn at_rule(&mut self, media: &Media) {
        let name = match self.peek() {
            Token::AtKeyword(name) => name.to_ascii_lowercase(),
            _ => String::new(),
        };
        self.bump();
        let start = self.pos;
        loop {
            match self.peek() {
                Token::Eof | Token::Semicolon | Token::LeftBrace => break,
                Token::RightBrace if self.open > 0 => break,
                _ => self.skip_component(),
            }
        }
        if *self.peek() == Token::LeftBrace {
            if BLOCKS.contains(&name.as_str()) {
                self.order = Order::Rules;
            }
            if name == "media" && tokens_match(&self.toks[start..self.pos], media) {
                self.open += 1;
                return self.bump();
            }
            if name == "font-face" && trim_whitespace(&self.toks[start..self.pos]).is_empty() {
                self.bump();
                let declarations = self.parse_declaration_list();
                let face = font_face(&declarations);
                let parts = declarations.len() + face.as_ref().map_or(0, |f| f.ranges.len());
                if parts > self.left {
                    self.left = 0;
                } else if let Some(face) = face {
                    self.left -= parts;
                    self.font_faces.push(face);
                }
                return;
            }
            return self.skip_component();
        }
        match name.as_str() {
            "import" if self.order != Order::Rules => {
                if let Some((address, len)) = import_address(&self.toks[start..self.pos]) {
                    self.order = Order::Imports;
                    // shortcut: `layer` and `supports()` are no media, so such a sheet is left out; upgrade with `@layer` and
                    // `@supports`.
                    if tokens_match(&self.toks[start + len..self.pos], media) {
                        self.imports.push(address);
                    }
                }
            }
            "layer" if self.order == Order::Imports => self.order = Order::Rules,
            "namespace" => self.order = Order::Rules,
            _ => {}
        }
        if *self.peek() == Token::Semicolon {
            self.bump();
        }
    }

    fn parse_qualified_rule(&mut self) -> Option<Rule> {
        let start = self.pos;
        while *self.peek() != Token::LeftBrace {
            if *self.peek() == Token::Eof || (*self.peek() == Token::RightBrace && self.open > 0) {
                return None;
            }
            self.skip_component();
        }
        let end = self.pos;
        // Before anything is built, as one selector can be as long as the sheet.
        let compounds = count_compounds(&self.toks[start..end]);
        // Even with a bad prelude, so that the next rule starts after the block.
        self.bump();
        let mut declarations = self.parse_declaration_list();
        let parts = declarations.len().saturating_add(compounds);
        if parts > self.left {
            self.left = 0;
            return None;
        }
        // One bad selector drops the whole rule.
        let mut selectors = split_commas(&self.toks[start..end])
            .into_iter()
            .map(|part: &[Spanned]| self.complex_selector(part, 0))
            .collect::<Option<Vec<Selector>>>()?;
        declarations.shrink_to_fit();
        selectors.shrink_to_fit();
        self.left -= parts;
        Some(Rule {
            selectors,
            declarations,
        })
    }

    /// The cursor starts after the `{` of a block and ends after the matching `}`. But it ends early after one declaration
    /// more than there may be.
    fn parse_declaration_list(&mut self) -> Vec<Declaration> {
        let mut declarations = Vec::new();
        loop {
            match self.peek() {
                _ if declarations.len() > self.left => return declarations,
                Token::Eof => return declarations,
                Token::RightBrace if self.in_block => {
                    self.bump();
                    return declarations;
                }
                Token::Whitespace | Token::Semicolon => self.bump(),
                _ => declarations.extend(self.parse_declaration()),
            }
        }
    }

    /// Stops on the `;` or `}` that ends the declaration, or after the block of a nested rule.
    fn parse_declaration(&mut self) -> Option<Declaration> {
        let name = match self.peek() {
            Token::Ident(name) if name.starts_with("--") => name.clone(),
            Token::Ident(name) => name.to_ascii_lowercase(),
            _ => {
                self.recover_declaration();
                return None;
            }
        };
        self.bump();
        self.skip_whitespace();
        if *self.peek() != Token::Colon {
            self.recover_declaration();
            return None;
        }
        self.bump();

        // A custom property has a name with a case, and can have any value, also none or a block.
        let custom = name.starts_with("--");
        let start = self.pos;
        loop {
            match self.peek() {
                Token::Eof | Token::Semicolon => break,
                Token::RightBrace if self.in_block => break,
                // A nested rule, as in `a:hover { .. }`.
                Token::LeftBrace if !custom => {
                    self.recover_declaration();
                    return None;
                }
                _ => self.skip_component(),
            }
        }
        let (value, important) = self.build_value(&self.toks[start..self.pos], custom)?;
        if value.raw.is_empty() && !custom {
            return None;
        }
        Some(Declaration {
            name,
            value,
            important,
        })
    }

    /// Skips a bad declaration, a nested rule or a nested at-rule. The last two end with their block.
    fn recover_declaration(&mut self) {
        loop {
            match self.peek() {
                Token::Eof | Token::Semicolon => return,
                Token::RightBrace if self.in_block => return,
                Token::LeftBrace => return self.skip_component(),
                _ => self.skip_component(),
            }
        }
    }

    /// The value and whether it ended with `!important`. `None` if it is one with a `var()` or `env()` or for one
    /// (`custom`) and malformed. All other values are checked by their properties.
    fn build_value(&self, toks: &[Spanned], custom: bool) -> Option<(Value, bool)> {
        let toks = trim_whitespace(toks);
        let (toks, important) = match strip_important(toks) {
            Some(rest) => (rest, true),
            None => (toks, false),
        };
        let mut raw = self.raw(toks);
        if custom || toks.iter().any(|t| is_var(&t.tok)) {
            raw.push_str(&missing_closers(toks)?);
        }
        Some((Value { raw, components: self.classify_components(toks, true) }, important))
    }

    fn text(&self, t: &Spanned) -> &'a str {
        &self.css[t.start..t.end]
    }

    /// The source text with a space for each run of whitespace or comments between two tokens.
    fn raw(&self, toks: &[Spanned]) -> String {
        let mut out = String::new();
        let mut end = None;
        for t in trim_whitespace(toks) {
            let blank = t.tok == Token::Whitespace;
            if (blank || end.is_some_and(|e: usize| e != t.start)) && !out.ends_with(' ') {
                out.push(' ');
            }
            if !blank {
                out.push_str(self.text(t));
            }
            // These come from before a newline, and only a newline keeps them what they are.
            if matches!(t.tok, Token::Delim('\\' | '"' | '\'')) {
                out.push('\n');
            }
            end = Some(t.end);
        }
        out
    }

    /// `colors`: whether a word can be the name of one.
    fn classify_components(&self, toks: &[Spanned], colors: bool) -> Vec<Component> {
        let mut out = Vec::new();
        let mut i = 0;
        while let Some(t) = toks.get(i) {
            i += 1;
            out.push(match &t.tok {
                Token::Whitespace => continue,
                Token::Comma => Component::Comma,
                Token::Number(n) => Component::Number(*n),
                Token::Percentage(n) => Component::Dimension {
                    value: *n,
                    unit: "%".to_string(),
                },
                Token::Dimension { value, unit } => Component::Dimension {
                    value: *value,
                    unit: unit.clone(),
                },
                Token::Str(s) => Component::Str(s.clone()),
                Token::Hash(body) => match color::parse_hex(body) {
                    Some(rgba) => Component::Color(rgba),
                    None => Component::Raw(self.text(t).to_string()),
                },
                Token::Ident(name) => match color::named(&name.to_ascii_lowercase()).filter(|_| colors) {
                    Some(rgba) => Component::Color(rgba),
                    None => Component::Keyword(name.clone()),
                },
                Token::Function(name) => {
                    let start = i;
                    let (len, closed) = component_len(&toks[i - 1..]);
                    i += len - 1;
                    let args = &toks[start..if closed { i - 1 } else { i }];
                    self.function(name.to_ascii_lowercase(), args)
                }
                _ => Component::Raw(self.text(t).to_string()),
            });
        }
        out.shrink_to_fit();
        out
    }

    fn function(&self, name: String, args: &[Spanned]) -> Component {
        let raw_args = self.raw(args);
        match color::function(&name, &raw_args) {
            Some(rgba) => Component::Color(rgba),
            None => Component::Function { name, raw_args },
        }
    }
}

/// The address that `toks`, what is after `@import`, starts with, and how many tokens it takes.
fn import_address(toks: &[Spanned]) -> Option<(String, usize)> {
    let rest = trim_whitespace(toks);
    let before = toks.iter().take_while(|t| t.tok == Token::Whitespace).count();
    match &rest.first()?.tok {
        Token::Str(address) => Some((address.clone(), before + 1)),
        _ => url_address(rest).map(|(address, len)| (address, before + len)),
    }
}

/// The address in the `url()` that `toks` start with, and how many tokens that is.
pub(crate) fn url_address(toks: &[Spanned]) -> Option<(String, usize)> {
    let Token::Function(name) = &toks.first()?.tok else { return None };
    let (len, closed) = component_len(toks);
    match trim_whitespace(&toks[1..if closed { len - 1 } else { len }]) {
        [Spanned { tok: Token::Str(address), .. }] if name.eq_ignore_ascii_case("url") => Some((address.clone(), len)),
        _ => None,
    }
}

/// How many compound selectors a list of selectors has, also in functions. What is no selector there, such as `2n + 1`,
/// can count, too.
fn count_compounds(toks: &[Spanned]) -> usize {
    let (mut count, mut inside, mut i) = (0, false, 0);
    while let Some(t) = toks.get(i) {
        let ends = matches!(t.tok, Token::Whitespace | Token::Comma | Token::Delim('>' | '+' | '~') | Token::Function(_));
        if !ends && !inside && t.tok != Token::RightParen {
            count += 1;
        }
        inside = !ends;
        i += if t.tok == Token::LeftBracket { component_len(&toks[i..]).0 } else { 1 };
    }
    count
}

fn is_var(tok: &Token) -> bool {
    matches!(tok, Token::Function(name) if name.eq_ignore_ascii_case("var")) || is_env(tok)
}

fn is_env(tok: &Token) -> bool {
    matches!(tok, Token::Function(name) if name.eq_ignore_ascii_case("env"))
}

/// What closes the blocks that `toks` leaves open at the end of the source, so that text can come after them.
/// `None` if `toks` is no `<declaration-value>` (CSS Syntax 3, 8.2) or has a malformed `var()` or `env()`.
// shortcut: a string without its end at the end of the source stays open, and a bad url passes; the
// tokenizer has to tell both.
fn missing_closers(toks: &[Spanned]) -> Option<String> {
    // The closer of each open block, and whether it is that of a `var()` or `env()`.
    let mut open: Vec<(Token, bool)> = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        match &t.tok {
            Token::Function(_) => {
                let var = is_var(&t.tok);
                if var && !starts_with_name(&toks[i + 1..], is_env(&t.tok)) {
                    return None;
                }
                open.push((Token::RightParen, var));
            }
            Token::LeftParen => open.push((Token::RightParen, false)),
            Token::LeftBracket => open.push((Token::RightBracket, false)),
            Token::LeftBrace => open.push((Token::RightBrace, false)),
            closer @ (Token::RightParen | Token::RightBracket | Token::RightBrace) => {
                if open.pop()?.0 != *closer {
                    return None;
                }
            }
            // The second is right in a fallback.
            Token::Delim('!') | Token::Semicolon if open.last().is_none_or(|(_, var)| *var) => return None,
            // A string that a newline ends.
            Token::Delim('"' | '\'') => return None,
            _ => {}
        }
    }
    let closer = |(tok, _): &(Token, bool)| match tok {
        Token::RightBracket => ']',
        Token::RightBrace => '}',
        _ => ')',
    };
    Some(open.iter().rev().map(closer).collect())
}

/// Whether the arguments of a `var()` start with a name, and only a comma follows it. Those of an `env()` can have any
/// name, and whole numbers after it.
fn starts_with_name(toks: &[Spanned], env: bool) -> bool {
    let mut toks = toks.iter().map(|t| &t.tok).filter(|tok| **tok != Token::Whitespace);
    matches!(toks.next(), Some(Token::Ident(name)) if env || (name.starts_with("--") && name.len() > 2))
        && matches!(toks.find(|tok| !matches!(tok, Token::Number(n) if env && *n >= 0.0 && n.fract() == 0.0)), None | Some(Token::Comma | Token::RightParen))
}

/// How many tokens the first component value has, and whether it is closed: it is one token, or a
/// block or function with all that is inside. Only its own closer ends a block, so `[ ( ] ) ]` is one.
pub(crate) fn component_len(toks: &[Spanned]) -> (usize, bool) {
    let mut closers: Vec<Token> = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        match &t.tok {
            Token::Eof => return (i, false),
            // `Function` includes its `(`.
            Token::LeftParen | Token::Function(_) => closers.push(Token::RightParen),
            Token::LeftBracket => closers.push(Token::RightBracket),
            Token::LeftBrace => closers.push(Token::RightBrace),
            tok if closers.last() == Some(tok) => {
                closers.pop();
            }
            _ => {}
        }
        if closers.is_empty() {
            return (i + 1, true);
        }
    }
    (toks.len(), false)
}

/// `component_len` for the many blocks in `toks`, which it reads only once.
pub(crate) struct Blocks<'a> {
    toks: &'a [Spanned],
    /// Where each block or function ends, by its first token. `usize::MAX` is for one that is not closed.
    ends: Vec<usize>,
}

impl<'a> Blocks<'a> {
    pub(crate) fn new(toks: &'a [Spanned]) -> Blocks<'a> {
        let mut ends = vec![usize::MAX; toks.len()];
        // Only where they start: each can be as many as the bytes of a sheet.
        let mut open: Vec<usize> = Vec::new();
        for (i, t) in toks.iter().enumerate() {
            if matches!(t.tok, Token::LeftParen | Token::Function(_) | Token::LeftBracket | Token::LeftBrace) {
                open.push(i);
                continue;
            }
            let closes = open.last().is_some_and(|start: &usize| match toks[*start].tok {
                Token::LeftBracket => t.tok == Token::RightBracket,
                Token::LeftBrace => t.tok == Token::RightBrace,
                _ => t.tok == Token::RightParen,
            });
            if closes && let Some(start) = open.pop() {
                ends[start] = i + 1;
            }
        }
        Blocks { toks, ends }
    }

    /// `component_len` of `part`, which is a part of `toks` that starts with a block or function.
    pub(crate) fn len(&self, part: &[Spanned]) -> (usize, bool) {
        let at = self.toks.partition_point(|t| t.start < part[0].start);
        let len = self.ends[at] - at;
        (len.min(part.len()), len <= part.len())
    }
}

/// The parts between the commas that are in no block or function.
pub(crate) fn split_commas(toks: &[Spanned]) -> Vec<&[Spanned]> {
    let mut out = Vec::new();
    let (mut start, mut i) = (0, 0);
    while i < toks.len() {
        if toks[i].tok == Token::Comma {
            out.push(&toks[start..i]);
            start = i + 1;
        }
        i += component_len(&toks[i..]).0;
    }
    out.push(&toks[start..]);
    out
}

/// How deep selectors in functions can nest.
const MAX_SELECTOR_DEPTH: usize = 8;

/// Pseudo-classes that are valid, as in Chrome 159, but true of nothing here: there is no pointer, no focus,
/// no history and no script.
// shortcut: some of these a page without all that can match, such as `:optional`, `:read-only`,
// `:required` or `:lang(en)`; give them a `Pseudo` when a page needs one.
const NEVER: &[&str] = &[
    "hover", "focus", "focus-visible", "focus-within", "active", "visited", "target", "target-current",
    "target-before", "target-after", "default", "indeterminate", "valid", "invalid", "user-valid",
    "user-invalid", "required", "optional", "read-only", "read-write", "autofill",
    "-webkit-autofill", "in-range", "out-of-range", "fullscreen", "-webkit-full-screen",
    "-webkit-full-page-media", "-webkit-full-screen-ancestor", "-webkit-drag", "modal", "popover-open", "open",
    "picture-in-picture", "playing", "paused", "muted", "seeking", "buffering", "stalled", "volume-locked",
    "future", "past", "current", "host", "active-view-transition", "window-inactive", "horizontal", "vertical",
    "increment", "decrement", "start", "end", "double-button", "single-button", "no-button", "corner-present",
    "xr-overlay", "interest-source", "interest-target",
];

/// Pseudo-elements that are valid, as in Chrome 159, but have no box here. All `-webkit-` ones are too.
const NEVER_ELEMENTS: &[&str] = &[
    "first-line", "first-letter", "selection", "placeholder", "marker", "backdrop", "cue",
    "file-selector-button", "details-content", "grammar-error", "spelling-error", "target-text",
    "view-transition", "scroll-marker", "scroll-marker-group", "column", "checkmark", "picker-icon",
    "interest-button", "search-text",
];

/// The same with arguments.
// shortcut: these are not checked; upgrade when one of them has a box.
const NEVER_FUNCTIONS: &[&str] = &[
    "cue", "highlight", "part", "picker", "scroll-button", "slotted", "view-transition-group",
    "view-transition-image-pair", "view-transition-new", "view-transition-old",
];

/// The attributes whose values have no case in an HTML document (HTML, "Case-sensitivity of selectors").
const WITHOUT_CASE: &[&str] = &[
    "accept", "accept-charset", "align", "alink", "axis", "bgcolor", "charset", "checked", "clear", "codetype",
    "color", "compact", "declare", "defer", "dir", "direction", "disabled", "enctype", "face", "frame",
    "hreflang", "http-equiv", "lang", "language", "link", "media", "method", "multiple", "nohref", "noresize",
    "noshade", "nowrap", "readonly", "rel", "rev", "rules", "scope", "scrolling", "selected", "shape", "target",
    "text", "type", "valign", "valuetype", "vlink",
];

/// Selectors.
impl Parser<'_> {
    /// `depth` is the number of functions around it, in which a pseudo-element is invalid.
    fn complex_selector(&self, toks: &[Spanned], depth: usize) -> Option<Selector> {
        let mut builder = SelectorBuilder::new();
        let mut toks = trim_whitespace(toks);
        while !toks.is_empty() {
            let len = self.simple_selector(toks, depth, &mut builder)?;
            toks = &toks[len..];
        }
        builder.finish()
    }

    /// Feeds `builder` the simple selector or combinator that `toks` starts with. Returns its length, or
    /// `None` if it is invalid.
    fn simple_selector(&self, toks: &[Spanned], depth: usize, builder: &mut SelectorBuilder) -> Option<usize> {
        let tok = |i: usize| toks.get(i).map(|t: &Spanned| &t.tok);
        // A name, or `None` for `*`.
        let name = |i: usize| match tok(i) {
            Some(Token::Ident(name)) => Some(Some(name.to_ascii_lowercase())),
            Some(Token::Delim('*')) => Some(None),
            _ => None,
        };
        Some(match &toks[0].tok {
            // In any namespace. No other prefix is declared, as at-rules are dropped.
            Token::Delim('*') if tok(1) == Some(&Token::Delim('|')) => {
                builder.set_type(name(2)?);
                3
            }
            // In no namespace, where no element of a page is.
            Token::Delim('|') => {
                builder.set_type(name(1)?);
                builder.push_pseudos("", vec![Pseudo::Never], Specificity::ZERO);
                2
            }
            Token::Ident(_) | Token::Delim('*') => {
                builder.set_type(name(0)?);
                1
            }
            Token::Hash(id) => {
                // `#1a` and `#-1` are hashes, but no names. An escaped digit is fine.
                let text = &self.text(&toks[0])[1..];
                let first = text.strip_prefix('-').unwrap_or(text).chars().next();
                if first.is_none_or(|c| c.is_ascii_digit()) {
                    return None;
                }
                builder.push_id(id.clone());
                1
            }
            Token::Delim('.') => {
                let Some(Token::Ident(class)) = tok(1) else { return None };
                builder.push_class(class.clone());
                2
            }
            Token::LeftBracket => {
                let (len, closed) = component_len(toks);
                builder.push_attr(self.attr_test(toks.get(1..len - 1).filter(|_| closed)?)?);
                len
            }
            Token::Colon => self.pseudo(toks, depth, builder)?,
            combinator => {
                builder.push_combinator(match combinator {
                    Token::Whitespace => Combinator::Descendant,
                    Token::Delim('>') => Combinator::Child,
                    Token::Delim('+') => Combinator::Next,
                    Token::Delim('~') => Combinator::Later,
                    _ => return None,
                });
                1
            }
        })
    }

    /// What is between the brackets of an attribute selector.
    fn attr_test(&self, toks: &[Spanned]) -> Option<AttrTest> {
        let toks = trim_whitespace(toks);
        let tok = |i: usize| toks.get(i).map(|t: &Spanned| &t.tok);
        // Attributes are in no namespace, so `|a` and `*|a` are `a`.
        let at = match (tok(0), tok(1)) {
            (Some(Token::Delim('*')), Some(Token::Delim('|'))) => 2,
            (Some(Token::Delim('|')), _) => 1,
            _ => 0,
        };
        let Some(Token::Ident(name)) = tok(at) else { return None };
        let name = name.to_ascii_lowercase();
        let toks = trim_whitespace(&toks[at + 1..]);
        let tok = |i: usize| toks.get(i).map(|t: &Spanned| &t.tok);
        let (op, len) = match (tok(0), tok(1)) {
            (None, _) => return Some(AttrTest { name, op: AttrOp::Exists, value: String::new(), ignore_case: false }),
            (Some(Token::Delim('=')), _) => (AttrOp::Equals, 1),
            (Some(Token::Delim(c)), Some(Token::Delim('='))) if toks[0].end == toks[1].start => {
                let op = match c {
                    '~' => AttrOp::Word,
                    '|' => AttrOp::Dash,
                    '^' => AttrOp::Prefix,
                    '$' => AttrOp::Suffix,
                    '*' => AttrOp::Contains,
                    _ => return None,
                };
                (op, 2)
            }
            _ => return None,
        };
        let toks = trim_whitespace(&toks[len..]);
        let Some(Token::Ident(value) | Token::Str(value)) = toks.first().map(|t: &Spanned| &t.tok) else {
            return None;
        };
        let ignore_case = match trim_whitespace(&toks[1..]) {
            [] => WITHOUT_CASE.contains(&name.as_str()),
            [Spanned { tok: Token::Ident(flag), .. }] if flag.eq_ignore_ascii_case("i") => true,
            // Not in Chrome 159, but in Selectors 4.
            [Spanned { tok: Token::Ident(flag), .. }] if flag.eq_ignore_ascii_case("s") => false,
            _ => return None,
        };
        Some(AttrTest { name, op, value: value.clone(), ignore_case })
    }

    /// A pseudo-class or a pseudo-element. Returns its length.
    fn pseudo(&self, toks: &[Spanned], depth: usize, builder: &mut SelectorBuilder) -> Option<usize> {
        let double = toks.get(1)?.tok == Token::Colon;
        let start = if double { 2 } else { 1 };
        let (name, args, end) = match &toks.get(start)?.tok {
            Token::Ident(name) => (name, None, start + 1),
            Token::Function(name) => {
                let (len, closed) = component_len(&toks[start..]);
                if !closed {
                    return None;
                }
                (name, Some(&toks[start + 1..start + len - 1]), start + len)
            }
            _ => return None,
        };
        let name = name.to_ascii_lowercase();
        // These four are older than the second colon.
        let old = args.is_none() && matches!(name.as_str(), "before" | "after" | "first-line" | "first-letter");
        if !double && !old {
            let (pseudos, specificity) = match args {
                Some(args) => self.functional_pseudo_class(&name, args, depth)?,
                None => (pseudo_class(&name)?, Specificity::CLASS),
            };
            builder.push_pseudos(&name, pseudos, specificity);
            return Some(end);
        }
        let known = match args {
            Some(args) => NEVER_FUNCTIONS.contains(&name.as_str()) && !trim_whitespace(args).is_empty(),
            None => old || NEVER_ELEMENTS.contains(&name.as_str()) || name.starts_with("-webkit-"),
        };
        if !known || depth > 0 {
            return None;
        }
        let pseudo = match name.as_str() {
            "before" => Some(PseudoElement::Before),
            "after" => Some(PseudoElement::After),
            "marker" => Some(PseudoElement::Marker),
            _ => None,
        };
        builder.set_element(name, pseudo);
        Some(end)
    }

    fn functional_pseudo_class(&self, name: &str, args: &[Spanned], depth: usize) -> Option<(Vec<Pseudo>, Specificity)> {
        // The strongest of a list.
        let max = |list: &[Selector]| list.iter().map(|s| s.specificity).max().unwrap_or(Specificity::ZERO);
        // One bad selector makes the whole list bad.
        let all = |args: &[Spanned]| -> Option<Vec<Selector>> {
            split_commas(args).into_iter().map(|part: &[Spanned]| self.inner_selector(part, depth)).collect()
        };
        Some(match name {
            "nth-child" | "nth-last-child" | "nth-of-type" | "nth-last-of-type" => {
                let of_type = name.ends_with("of-type");
                let from_end = name.starts_with("nth-last");
                let of = args.iter().position(|t| matches!(&t.tok, Token::Ident(w) if w.eq_ignore_ascii_case("of")));
                let (a, b) = an_plus_b(&self.raw(&args[..of.unwrap_or(args.len())]))?;
                match of {
                    None => (vec![Pseudo::Nth { a, b, of_type, from_end }], Specificity::CLASS),
                    Some(_) if of_type => return None,
                    // shortcut: counting only what a selector matches; add it to `Nth` when a page needs it.
                    Some(of) => (vec![Pseudo::Never], Specificity::CLASS.plus(max(&all(&args[of + 1..])?))),
                }
            }
            "not" => {
                let list = all(args)?;
                let specificity = max(&list);
                let compounds = list.into_iter().filter_map(Selector::into_compound).collect();
                (vec![Pseudo::Not(compounds)], specificity)
            }
            "is" | "where" => {
                let parts = split_commas(args).into_iter();
                let list: Vec<Selector> = parts.filter_map(|part: &[Spanned]| self.inner_selector(part, depth)).collect();
                let specificity = if name == "is" { max(&list) } else { Specificity::ZERO };
                let compounds = list.into_iter().filter_map(Selector::into_compound).collect();
                (vec![Pseudo::Is(compounds)], specificity)
            }
            "-webkit-any" => {
                let compounds: Option<Vec<Compound>> = all(args)?.into_iter().map(Selector::into_compound).collect();
                (vec![Pseudo::Is(compounds?)], Specificity::CLASS)
            }
            "has" => {
                let mut specificity = Specificity::ZERO;
                for part in split_commas(args) {
                    // It may start with a combinator.
                    let part = match trim_whitespace(part) {
                        [Spanned { tok: Token::Delim('>' | '+' | '~'), .. }, rest @ ..] => rest,
                        part => part,
                    };
                    specificity = specificity.max(self.inner_selector(part, depth)?.specificity);
                }
                (vec![Pseudo::Never], specificity)
            }
            "host" | "host-context" => {
                let selector = self.inner_selector(args, depth)?;
                let specificity = Specificity::CLASS.plus(selector.specificity);
                selector.into_compound()?;
                (vec![Pseudo::Never], specificity)
            }
            "lang" | "dir" | "state" | "active-view-transition-type" => {
                let [Spanned { tok: Token::Ident(_), .. }] = trim_whitespace(args) else { return None };
                (vec![Pseudo::Never], Specificity::CLASS)
            }
            _ => return None,
        })
    }

    /// A selector in a function that has `depth` others around it.
    fn inner_selector(&self, toks: &[Spanned], depth: usize) -> Option<Selector> {
        if depth >= MAX_SELECTOR_DEPTH {
            return None;
        }
        self.complex_selector(toks, depth + 1)
    }
}

/// A pseudo-class without arguments. `name` is lowercase.
fn pseudo_class(name: &str) -> Option<Vec<Pseudo>> {
    let nth = |of_type: bool, from_end: bool| Pseudo::Nth { a: 0, b: 1, of_type, from_end };
    Some(match name {
        "root" | "scope" => vec![Pseudo::Root],
        "empty" => vec![Pseudo::Empty],
        "first-child" => vec![nth(false, false)],
        "last-child" => vec![nth(false, true)],
        "only-child" => vec![nth(false, false), nth(false, true)],
        "first-of-type" => vec![nth(true, false)],
        "last-of-type" => vec![nth(true, true)],
        "only-of-type" => vec![nth(true, false), nth(true, true)],
        "link" | "any-link" | "-webkit-any-link" => vec![Pseudo::Link],
        "checked" => vec![Pseudo::Checked],
        "disabled" => vec![Pseudo::Disabled],
        "enabled" => vec![Pseudo::Enabled],
        "placeholder-shown" => vec![Pseudo::PlaceholderShown],
        // True of all, custom elements too: pages hide them by `:not(:defined)` until a script comes.
        "defined" => vec![Pseudo::Is(vec![Compound::new()])],
        _ if NEVER.contains(&name) => vec![Pseudo::Never],
        _ => return None,
    })
}

/// The `an+b` of CSS Syntax 3, 6. A number too large becomes the largest.
fn an_plus_b(raw: &str) -> Option<(i32, i32)> {
    let digits = |s: &str, sign: i64| {
        let ok = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        let value = s.bytes().fold(0_i64, |v, b| (v * 10 + i64::from(b.wrapping_sub(b'0'))).min(1 << 32));
        ok.then_some((sign * value).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32)
    };
    let integer = |s: &str| match s.as_bytes().first() {
        Some(b'+') => digits(&s[1..], 1),
        Some(b'-') => digits(&s[1..], -1),
        _ => digits(s, 1),
    };
    let raw = raw.to_ascii_lowercase();
    match raw.as_str() {
        "even" => return Some((2, 0)),
        "odd" => return Some((2, 1)),
        _ => {}
    }
    let Some((a, b)) = raw.split_once('n') else {
        return Some((0, integer(&raw)?));
    };
    let a = match a {
        "" | "+" => 1,
        "-" => -1,
        _ => integer(a)?,
    };
    let b = b.trim();
    let b = match b.as_bytes().first() {
        None => 0,
        Some(b'+') => digits(b[1..].trim_start(), 1)?,
        Some(b'-') => digits(b[1..].trim_start(), -1)?,
        _ => return None,
    };
    Some((a, b))
}

pub(crate) fn trim_whitespace(mut toks: &[Spanned]) -> &[Spanned] {
    while let [
        Spanned {
            tok: Token::Whitespace,
            ..
        },
        rest @ ..,
    ] = toks
    {
        toks = rest;
    }
    while let [
        rest @ ..,
        Spanned {
            tok: Token::Whitespace,
            ..
        },
    ] = toks
    {
        toks = rest;
    }
    toks
}

/// What is left of `!important`, or `None` if the value does not end with it.
fn strip_important(toks: &[Spanned]) -> Option<&[Spanned]> {
    let [
        rest @ ..,
        Spanned {
            tok: Token::Ident(name),
            ..
        },
    ] = toks
    else {
        return None;
    };
    if !name.eq_ignore_ascii_case("important") {
        return None;
    }
    let [
        rest @ ..,
        Spanned {
            tok: Token::Delim('!'),
            ..
        },
    ] = trim_whitespace(rest)
    else {
        return None;
    };
    Some(trim_whitespace(rest))
}
