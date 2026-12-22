// Ported from starfish-rs crates/css/src/parser.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Tokens to [`Stylesheet`]. It recovers from malformed input as CSS error handling asks.

use crate::color;
use crate::model::{Component, Declaration, Rule, Stylesheet, Value};
use crate::selector::{Combinator, Selector, SelectorBuilder};
use crate::tokenizer::{Token, Tokenizer};

/// A token and the bytes `start..end` it covers in the source.
struct Spanned {
    tok: Token,
    start: usize,
    end: usize,
}

pub(crate) fn parse(css: &str) -> Stylesheet {
    Stylesheet {
        rules: Parser::new(css, true).parse_rule_list(),
    }
}

pub(crate) fn parse_declarations(css: &str) -> Vec<Declaration> {
    Parser::new(css, false).parse_declaration_list()
}

pub(crate) fn parse_components(css: &str) -> Vec<Component> {
    let parser = Parser::new(css, false);
    parser.classify_components(&parser.toks[..parser.toks.len() - 1])
}

fn tokenize(css: &str) -> Vec<Spanned> {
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
}

impl<'a> Parser<'a> {
    fn new(css: &'a str, in_block: bool) -> Parser<'a> {
        Parser { css, toks: tokenize(css), pos: 0, in_block }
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

    fn parse_rule_list(&mut self) -> Vec<Rule> {
        let mut rules = Vec::new();
        loop {
            match self.peek() {
                Token::Eof => return rules,
                Token::AtKeyword(_) => self.skip_at_rule(),
                // `<!--` and `-->` are nothing here, but part of whatever they are in elsewhere.
                Token::Whitespace | Token::Cdo | Token::Cdc => self.bump(),
                // Also from a stray `}` or `;`, which costs the rule after it (CSS Syntax 3, 5.5.3).
                _ => rules.extend(self.parse_qualified_rule()),
            }
        }
    }

    /// Moves past one component value. Does not move from `Token::Eof`.
    fn skip_component(&mut self) {
        self.pos += component_len(&self.toks[self.pos..]).0;
    }

    /// Skips to the end of the at-rule's `;` or block.
    fn skip_at_rule(&mut self) {
        loop {
            match self.peek() {
                Token::Eof => return,
                Token::Semicolon => return self.bump(),
                Token::LeftBrace => return self.skip_component(),
                _ => self.skip_component(),
            }
        }
    }

    fn parse_qualified_rule(&mut self) -> Option<Rule> {
        let start = self.pos;
        while *self.peek() != Token::LeftBrace {
            if *self.peek() == Token::Eof {
                return None;
            }
            self.skip_component();
        }
        let end = self.pos;
        // Even with a bad prelude, so that the next rule starts after the block.
        self.bump();
        let declarations = self.parse_declaration_list();
        // One bad selector drops the whole rule.
        let selectors = self.toks[start..end]
            .split(|t: &Spanned| t.tok == Token::Comma)
            .map(parse_complex_selector)
            .collect::<Option<Vec<Selector>>>()?;
        Some(Rule {
            selectors,
            declarations,
        })
    }

    /// The cursor starts after the `{` of a block and ends after the matching `}`.
    fn parse_declaration_list(&mut self) -> Vec<Declaration> {
        let mut declarations = Vec::new();
        loop {
            match self.peek() {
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

        let start = self.pos;
        loop {
            match self.peek() {
                Token::Eof | Token::Semicolon => break,
                Token::RightBrace if self.in_block => break,
                // A nested rule, as in `a:hover { .. }`.
                Token::LeftBrace => {
                    self.recover_declaration();
                    return None;
                }
                _ => self.skip_component(),
            }
        }
        let (value, important) = self.build_value(&self.toks[start..self.pos]);
        if value.raw.is_empty() {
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

    /// The value and whether it ended with `!important`.
    fn build_value(&self, toks: &[Spanned]) -> (Value, bool) {
        let toks = trim_whitespace(toks);
        let (toks, important) = match strip_important(toks) {
            Some(rest) => (rest, true),
            None => (toks, false),
        };
        (
            Value {
                raw: self.raw(toks),
                components: self.classify_components(toks),
            },
            important,
        )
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

    fn classify_components(&self, toks: &[Spanned]) -> Vec<Component> {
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
                Token::Ident(name) => match color::named(&name.to_ascii_lowercase()) {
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
        out
    }

    fn function(&self, name: String, args: &[Spanned]) -> Component {
        let raw_args = self.raw(args);
        if (name == "rgb" || name == "rgba")
            && let Some(rgba) = color::parse_rgb(&raw_args)
        {
            return Component::Color(rgba);
        }
        Component::Function { name, raw_args }
    }
}

/// How many tokens the first component value has, and whether it is closed: it is one token, or a
/// block or function with all that is inside. Only its own closer ends a block, so `[ ( ] ) ]` is one.
fn component_len(toks: &[Spanned]) -> (usize, bool) {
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

fn parse_complex_selector(toks: &[Spanned]) -> Option<Selector> {
    let mut builder = SelectorBuilder::new();
    let mut toks = trim_whitespace(toks).iter();
    while let Some(t) = toks.next() {
        match &t.tok {
            Token::Whitespace => builder.push_combinator(Combinator::Descendant),
            Token::Ident(name) => builder.set_tag(name.to_ascii_lowercase()),
            Token::Hash(id) => builder.push_id(id.clone()),
            Token::Delim('*') => builder.set_universal(),
            Token::Delim('>') => builder.push_combinator(Combinator::Child),
            Token::Delim('.') => match toks.next().map(|t: &Spanned| &t.tok) {
                Some(Token::Ident(class)) => builder.push_class(class.clone()),
                _ => builder.invalidate(),
            },
            _ => builder.invalidate(),
        }
    }
    builder.finish()
}

fn trim_whitespace(mut toks: &[Spanned]) -> &[Spanned] {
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
