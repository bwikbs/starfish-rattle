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
            break;
        }
    }
    let mut parser = Parser { css, toks, pos: 0 };
    Stylesheet {
        rules: parser.parse_rule_list(),
    }
}

struct Parser<'a> {
    css: &'a str,
    /// Ends with `Token::Eof`.
    toks: Vec<Spanned>,
    pos: usize,
}

impl<'a> Parser<'a> {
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
                Token::Whitespace | Token::RightBrace | Token::Semicolon => self.bump(),
                _ => rules.extend(self.parse_qualified_rule()),
            }
        }
    }

    /// Skips to the end of the at-rule's `;` or block.
    fn skip_at_rule(&mut self) {
        loop {
            match self.peek() {
                Token::Eof => return,
                Token::Semicolon => return self.bump(),
                Token::LeftBrace => return self.skip_block(),
                _ => self.bump(),
            }
        }
    }

    /// Skips a balanced block. The cursor is on its `{`.
    fn skip_block(&mut self) {
        let mut depth = 0usize;
        loop {
            match self.peek() {
                Token::Eof => return,
                Token::LeftBrace => depth += 1,
                Token::RightBrace => depth -= 1,
                _ => {}
            }
            self.bump();
            if depth == 0 {
                return;
            }
        }
    }

    fn parse_qualified_rule(&mut self) -> Option<Rule> {
        let start = self.pos;
        let mut depth = 0usize;
        loop {
            match self.peek() {
                Token::Eof => return None,
                Token::LeftBrace if depth == 0 => break,
                // `Function` includes its `(`.
                Token::LeftParen | Token::LeftBracket | Token::Function(_) => depth += 1,
                Token::RightParen | Token::RightBracket => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.bump();
        }
        let end = self.pos;
        // Even with a bad prelude, so that the next rule starts after the block.
        let declarations = self.parse_declaration_block();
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

    /// The cursor starts on the `{` and ends after the matching `}`.
    fn parse_declaration_block(&mut self) -> Vec<Declaration> {
        self.bump();
        let mut declarations = Vec::new();
        loop {
            match self.peek() {
                Token::Eof => return declarations,
                Token::RightBrace => {
                    self.bump();
                    return declarations;
                }
                Token::Whitespace | Token::Semicolon => self.bump(),
                _ => declarations.extend(self.parse_declaration()),
            }
        }
    }

    /// Stops on the `;` or `}` that ends the declaration, also when it is bad.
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
        let mut depth = 0usize;
        loop {
            match self.peek() {
                Token::Eof => break,
                Token::RightBrace | Token::Semicolon if depth == 0 => break,
                // `Function` includes its `(`.
                Token::LeftParen | Token::Function(_) => depth += 1,
                Token::RightParen => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.bump();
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

    fn recover_declaration(&mut self) {
        while !matches!(
            self.peek(),
            Token::Eof | Token::Semicolon | Token::RightBrace
        ) {
            self.bump();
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

    /// Joins the token texts, because a slice of the source would still have the comments.
    fn raw(&self, toks: &[Spanned]) -> String {
        let mut out = String::new();
        for t in toks {
            out.push_str(if t.tok == Token::Whitespace {
                " "
            } else {
                self.text(t)
            });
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
                    let (component, used) =
                        self.parse_function(name.to_ascii_lowercase(), t.end, &toks[i..]);
                    i += used;
                    component
                }
                _ => Component::Raw(self.text(t).to_string()),
            });
        }
        out
    }

    /// `toks` follow the function's `(`, which ends at byte `open`. Returns how many of them it used.
    fn parse_function(&self, name: String, open: usize, toks: &[Spanned]) -> (Component, usize) {
        let mut depth = 1usize;
        let mut used = 0;
        let mut args_end = open;
        for t in toks {
            used += 1;
            match t.tok {
                Token::LeftParen | Token::Function(_) => depth += 1,
                Token::RightParen => depth -= 1,
                _ => {}
            }
            // A `}` here means that the function was never closed.
            if depth == 0 || t.tok == Token::RightBrace {
                break;
            }
            args_end = t.end;
        }
        let raw_args = self.css[open..args_end].trim().to_string();
        if (name == "rgb" || name == "rgba")
            && let Some(rgba) = color::parse_rgb(&raw_args)
        {
            return (Component::Color(rgba), used);
        }
        (Component::Function { name, raw_args }, used)
    }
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
