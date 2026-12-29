// Ported from starfish-rs crates/html/src/tokenizer.rs @ 31d09d3, raw text modes @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! Character-driven HTML tokenizer (pragmatic subset of the WHATWG spec).
//!
//! Tokens are pulled one at a time via [`Tokenizer::next_token`]. Tag and
//! attribute names are lowercased before emission; `Character` is emitted per
//! character (the tree builder coalesces runs into Text nodes).

use crate::references;
use starfish_dom::{Attr, Mode};
use std::collections::BTreeSet;

#[derive(Debug, PartialEq, Eq)]
pub enum Token {
    Doctype {
        name: String,
    },
    StartTag {
        name: String,
        attrs: Vec<Attr>,
        self_closing: bool,
    },
    EndTag {
        name: String,
    },
    Character(char),
    Comment(String),
    Eof,
}

/// What the text after a start tag is. `RawText` (script/style/iframe/noembed/noframes) is literal;
/// `RcData` (textarea/title) also decodes character references. In both, `<`
/// is text except in the matching end tag.
#[derive(PartialEq, Eq)]
enum TokenizerMode {
    Data,
    RawText,
    RcData,
    /// `<![CDATA[..]]>`, which only SVG has. All of it is text.
    CData,
}

pub struct Tokenizer<'a> {
    input: &'a str,
    pos: usize,
    mode: TokenizerMode,
    /// Lowercased name of the end tag that leaves `RawText`/`RcData`.
    mode_end_tag: String,
    /// The second char of a character reference that stands for two.
    pending: Option<char>,
    /// Whether the tree builder reads tags by the rules of SVG, where no element is raw text.
    pub(crate) in_svg: bool,
    /// Whether the innermost open element is one of SVG, which has `<![CDATA[..]]>`.
    pub(crate) has_cdata: bool,
    /// What the last doctype asks for.
    pub(crate) doctype: Mode,
}

/// Drop every attribute whose name an earlier one has.
pub(crate) fn keep_first_of_each_name(attrs: &mut Vec<Attr>) {
    // A set, as input can put any number of attributes on one element.
    let mut seen = BTreeSet::new();
    attrs.retain(|a| seen.insert(a.name.clone()));
}

/// What the standard puts in the place of a NUL.
fn no_nul(c: char) -> char {
    if c == '\0' {
        char::REPLACEMENT_CHARACTER
    } else {
        c
    }
}

/// What a doctype with this after its name asks for (HTML 13.2.6.4.1).
// shortcut: the standard lists each old public identifier; these are what the ids of each group begin
// with, so an id that was never in use may count too.
fn mode_of(rest: &str) -> Mode {
    const OLD: &[&str] = &[
        "-//ietf//dtd html",
        "-//w3c//dtd html 3",
        "-//w3c//dtd html 4.0 ",
        "-//w3c//dtd html experimental",
        "-//w3c//dtd w3 html//",
        "-//w3o//dtd w3 html",
        "-/w3c/dtd html 4.0 transitional/en",
        "-//microsoft//dtd internet explorer",
        "-//netscape comm. corp.//dtd",
        "-//o'reilly and associates//dtd html",
        "-//softquad",
        "-//sq//dtd html 2.0",
        "-//sun microsystems corp.//dtd hotjava",
        "-//webtechs//dtd mozilla html",
        "-//spyglass//dtd html",
        "-//metrius//dtd",
        "-//as//dtd html",
        "-//advasoft ltd//dtd html",
        "+//silmaril//dtd html",
    ];
    let quoted = |s: &str| {
        let quote = s.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (id, rest) = s[1..].split_once(quote)?;
        Some((id.to_ascii_lowercase(), rest.trim().to_string()))
    };
    let rest = rest.trim();
    if rest.is_empty() {
        return Mode::Standards;
    }
    let quirks_if = |quirks: bool| {
        if quirks {
            Mode::Quirks
        } else {
            Mode::Standards
        }
    };
    let (word, ids) = (
        rest.get(..6).unwrap_or(""),
        rest.get(6..).unwrap_or("").trim(),
    );
    if word.eq_ignore_ascii_case("system") {
        return quirks_if(quoted(ids).is_none_or(|(id, _)| id == IBM));
    }
    let Some((public, rest)) = quoted(ids).filter(|_| word.eq_ignore_ascii_case("public")) else {
        return Mode::Quirks;
    };
    let old = public == "html" || OLD.iter().any(|old| public.starts_with(old));
    let is_one_of = |ids: [&str; 2]| ids.iter().any(|id| public.starts_with(id));
    let html = is_one_of([
        "-//w3c//dtd html 4.01 frameset//",
        "-//w3c//dtd html 4.01 transitional//",
    ]);
    let xhtml = is_one_of([
        "-//w3c//dtd xhtml 1.0 frameset//",
        "-//w3c//dtd xhtml 1.0 transitional//",
    ]);
    let quirks = match quoted(&rest) {
        // As in Chrome, an empty one is none.
        Some((id, _)) => old || id == IBM || html && id.is_empty(),
        None => old || !rest.is_empty() || html,
    };
    if !quirks && (html || xhtml) {
        return Mode::Limited;
    }
    quirks_if(quirks)
}

const IBM: &str = "http://www.ibm.com/data/dtd/v11/ibmxhtml1-transitional.dtd";

impl<'a> Tokenizer<'a> {
    pub fn new(input: &'a str) -> Tokenizer<'a> {
        Tokenizer {
            input,
            pos: 0,
            mode: TokenizerMode::Data,
            mode_end_tag: String::new(),
            pending: None,
            in_svg: false,
            has_cdata: false,
            doctype: Mode::Standards,
        }
    }

    fn peek(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    /// Consume and return the next char, advancing `pos` by its UTF-8 length.
    fn next_char(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    /// Pull the next token. Returns `Token::Eof` at end (idempotent).
    pub fn next_token(&mut self) -> Token {
        if let Some(c) = self.pending.take() {
            return Token::Character(c);
        }
        // What gives no token is skipped in a loop, as input can hold any number of it.
        loop {
            let rest = &self.input[self.pos..];
            let data = self.mode == TokenizerMode::Data;
            if data && rest.starts_with("</>") {
                self.pos += 3;
            } else if data && self.has_cdata && rest.starts_with("<![CDATA[") {
                self.pos += 9;
                self.mode = TokenizerMode::CData;
            } else if self.mode == TokenizerMode::CData && rest.starts_with("]]>") {
                self.pos += 3;
                self.mode = TokenizerMode::Data;
            } else {
                break;
            }
        }
        if matches!(self.mode, TokenizerMode::RawText | TokenizerMode::RcData)
            && self.at_close_tag()
        {
            self.mode = TokenizerMode::Data;
        }

        let Some(c) = self.next_char() else {
            return Token::Eof;
        };
        if c == '<' && self.mode == TokenizerMode::Data {
            self.tag_open()
        } else if c == '&' && matches!(self.mode, TokenizerMode::Data | TokenizerMode::RcData) {
            let (c, second) = self.consume_char_reference(false);
            self.pending = second;
            Token::Character(c)
        } else if matches!(self.mode, TokenizerMode::RawText | TokenizerMode::RcData) {
            Token::Character(no_nul(c))
        } else {
            // The tree builder knows what to do with a NUL in the rest.
            Token::Character(c)
        }
    }

    /// True if the text at `pos` is `</` + `mode_end_tag` (ASCII
    /// case-insensitive) followed by a name boundary (whitespace, `/`, `>`, EOF).
    fn at_close_tag(&self) -> bool {
        let Some(after) = self.input[self.pos..].strip_prefix("</") else {
            return false;
        };
        // `get` fails where a multibyte char straddles the name's length.
        let len = self.mode_end_tag.len();
        let (Some(name), Some(rest)) = (after.get(..len), after.get(len..)) else {
            return false;
        };
        name.eq_ignore_ascii_case(&self.mode_end_tag)
            && match rest.chars().next() {
                None => true,
                Some(c) => c.is_ascii_whitespace() || c == '/' || c == '>',
            }
    }

    /// After `<`.
    fn tag_open(&mut self) -> Token {
        match self.peek() {
            Some('/') => {
                self.next_char();
                self.end_tag_open()
            }
            Some('!') => {
                self.next_char();
                self.markup_declaration_open()
            }
            Some(c) if c.is_ascii_alphabetic() => self.tag_name(false),
            // An XML declaration, for one. The comment starts with the `?`.
            Some('?') => self.bogus_comment(),
            _ => Token::Character('<'),
        }
    }

    /// After `</`.
    fn end_tag_open(&mut self) -> Token {
        match self.peek() {
            Some(c) if c.is_ascii_alphabetic() => self.tag_name(true),
            _ => self.bogus_comment(),
        }
    }

    /// Accumulate a tag name and any attributes; emit the start/end tag.
    fn tag_name(&mut self, end: bool) -> Token {
        let mut name = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_whitespace() || c == '/' || c == '>' {
                break;
            }
            name.push(no_nul(c).to_ascii_lowercase());
            self.next_char();
        }

        let mut attrs: Vec<Attr> = Vec::new();
        let mut self_closing = false;

        loop {
            self.skip_whitespace();
            match self.peek() {
                None => break,
                Some('>') => {
                    self.next_char();
                    break;
                }
                Some('/') => {
                    self.next_char();
                    // self-closing if followed by '>'
                    self.skip_whitespace();
                    if self.peek() == Some('>') {
                        self.next_char();
                        self_closing = true;
                        break;
                    }
                    // stray '/': reconsume as before-attribute-name
                    continue;
                }
                Some(_) => {
                    let attr = self.attribute();
                    if !attr.name.is_empty() {
                        attrs.push(attr);
                    }
                }
            }
        }

        keep_first_of_each_name(&mut attrs);

        if end {
            Token::EndTag { name }
        } else {
            // By name and also for `<script/>`, but in SVG all elements are alike.
            if !self.in_svg {
                match name.as_str() {
                    "iframe" | "noembed" | "noframes" | "script" | "style" => {
                        self.mode = TokenizerMode::RawText;
                        self.mode_end_tag = name.clone();
                    }
                    "textarea" | "title" => {
                        self.mode = TokenizerMode::RcData;
                        self.mode_end_tag = name.clone();
                    }
                    _ => {}
                }
            }
            Token::StartTag {
                name,
                attrs,
                self_closing,
            }
        }
    }

    /// Parse a single attribute starting at a name char. Leaves `pos` at the
    /// char after the value (or after the name for valueless attrs).
    fn attribute(&mut self) -> Attr {
        let mut name = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_whitespace() || c == '=' || c == '/' || c == '>' {
                break;
            }
            name.push(no_nul(c).to_ascii_lowercase());
            self.next_char();
        }

        self.skip_whitespace();
        if self.peek() != Some('=') {
            // valueless attribute
            return Attr {
                name,
                value: String::new(),
            };
        }
        self.next_char(); // consume '='
        self.skip_whitespace();

        let value = match self.peek() {
            Some('"') => {
                self.next_char();
                self.attribute_value_quoted('"')
            }
            Some('\'') => {
                self.next_char();
                self.attribute_value_quoted('\'')
            }
            Some('>') | None => String::new(),
            Some(_) => self.attribute_value_unquoted(),
        };

        Attr { name, value }
    }

    fn attribute_value_quoted(&mut self, quote: char) -> String {
        let mut value = String::new();
        while let Some(c) = self.peek() {
            if c == quote {
                self.next_char();
                break;
            }
            if c == '&' {
                self.next_char();
                let (c, second) = self.consume_char_reference(true);
                value.push(c);
                value.extend(second);
            } else {
                value.push(no_nul(c));
                self.next_char();
            }
        }
        value
    }

    fn attribute_value_unquoted(&mut self) -> String {
        let mut value = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_whitespace() || c == '>' {
                break;
            }
            if c == '&' {
                self.next_char();
                let (c, second) = self.consume_char_reference(true);
                value.push(c);
                value.extend(second);
            } else {
                value.push(no_nul(c));
                self.next_char();
            }
        }
        value
    }

    /// After `<!`: dispatch to comment, doctype, or bogus comment.
    fn markup_declaration_open(&mut self) -> Token {
        if self.input[self.pos..].starts_with("--") {
            self.pos += 2;
            self.comment()
        } else if self.input[self.pos..]
            .get(..7)
            .map(|s| s.eq_ignore_ascii_case("doctype"))
            .unwrap_or(false)
        {
            self.pos += 7;
            self.doctype()
        } else {
            self.bogus_comment()
        }
    }

    /// `<!-- ... -->`; accumulate until `-->` (or EOF).
    fn comment(&mut self) -> Token {
        let mut data = String::new();
        loop {
            if self.input[self.pos..].starts_with("-->") {
                self.pos += 3;
                break;
            }
            match self.next_char() {
                Some(c) => data.push(no_nul(c)),
                None => break, // unterminated at EOF
            }
        }
        Token::Comment(data)
    }

    /// Accumulate until `>` (or EOF); used for `<!`-junk and `</`-junk.
    fn bogus_comment(&mut self) -> Token {
        let mut data = String::new();
        while let Some(c) = self.peek() {
            if c == '>' {
                self.next_char();
                break;
            }
            data.push(no_nul(c));
            self.next_char();
        }
        Token::Comment(data)
    }

    /// After `<!doctype`: read a name, discard the rest until `>`.
    fn doctype(&mut self) -> Token {
        self.skip_whitespace();
        let mut name = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_whitespace() || c == '>' {
                break;
            }
            name.push(no_nul(c).to_ascii_lowercase());
            self.next_char();
        }
        let rest = &self.input[self.pos..];
        let len = rest.find('>').unwrap_or(rest.len());
        self.doctype = if name == "html" {
            mode_of(&rest[..len])
        } else {
            Mode::Quirks
        };
        self.pos = (self.pos + len + 1).min(self.input.len());
        Token::Doctype { name }
    }

    fn skip_whitespace(&mut self) {
        while let Some(c) = self.peek() {
            if c.is_ascii_whitespace() {
                self.next_char();
            } else {
                break;
            }
        }
    }

    /// Consume a character reference, the `&` already having been consumed.
    /// Returns the decoded char, and a second one that few names have; on no
    /// match, returns a literal `&` and leaves the scan position unchanged
    /// (lenient). In an attribute value, `&copy=` and `&copyx` are text.
    fn consume_char_reference(&mut self, in_attribute: bool) -> (char, Option<char>) {
        let rest = &self.input[self.pos..];

        if let Some(after) = rest.strip_prefix('#') {
            // numeric reference
            let (is_hex, digits_start) = if after.starts_with(['x', 'X']) {
                (true, 1)
            } else {
                (false, 0)
            };
            let body = &after[digits_start..];
            let end = if is_hex {
                body.find(|c: char| !c.is_ascii_hexdigit())
            } else {
                body.find(|c: char| !c.is_ascii_digit())
            }
            .unwrap_or(body.len());

            if end == 0 || !body[end..].starts_with(';') {
                return ('&', None); // malformed: literal '&'
            }
            let radix = if is_hex { 16 } else { 10 };
            let code = u32::from_str_radix(&body[..end], radix).ok();
            // advance past `#`, optional x, digits, and `;`
            self.pos += 1 + digits_start + end + 1;
            let ch = code
                .and_then(char::from_u32)
                .filter(|c| *c != '\0')
                .unwrap_or('\u{FFFD}');
            return (ch, None);
        }

        let len = rest
            .bytes()
            .take_while(|b: &u8| b.is_ascii_alphanumeric())
            .count();
        if rest[len..].starts_with(';')
            && let Some(chars) = references::named(&rest[..len])
        {
            self.pos += len + 1;
            return chars;
        }
        // The longest of the old names that `rest` starts with.
        for end in (2..=len.min(6)).rev() {
            if !references::WITHOUT_SEMICOLON.contains(&&rest[..end]) {
                continue;
            }
            if in_attribute && (end < len || rest[end..].starts_with('=')) {
                break;
            }
            if let Some(chars) = references::named(&rest[..end]) {
                self.pos += end;
                return chars;
            }
        }

        ('&', None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(s: &str) -> Vec<Token> {
        let mut t = Tokenizer::new(s);
        let mut out = Vec::new();
        loop {
            let tok = t.next_token();
            let done = tok == Token::Eof;
            out.push(tok);
            if done {
                break;
            }
        }
        out
    }

    fn attr(name: &str, value: &str) -> Attr {
        Attr {
            name: name.into(),
            value: value.into(),
        }
    }

    #[test]
    fn plain_text() {
        assert_eq!(
            tokens("Hi"),
            vec![Token::Character('H'), Token::Character('i'), Token::Eof]
        );
    }

    #[test]
    fn start_tag_with_attr() {
        assert_eq!(
            tokens(r#"<div class="a">"#),
            vec![
                Token::StartTag {
                    name: "div".into(),
                    attrs: vec![attr("class", "a")],
                    self_closing: false,
                },
                Token::Eof
            ]
        );
    }

    #[test]
    fn self_closing() {
        assert_eq!(
            tokens("<br/>"),
            vec![
                Token::StartTag {
                    name: "br".into(),
                    attrs: vec![],
                    self_closing: true,
                },
                Token::Eof
            ]
        );
    }

    #[test]
    fn single_quoted_and_valueless() {
        assert_eq!(
            tokens("<a href='x' disabled>"),
            vec![
                Token::StartTag {
                    name: "a".into(),
                    attrs: vec![attr("href", "x"), attr("disabled", "")],
                    self_closing: false,
                },
                Token::Eof
            ]
        );
    }

    #[test]
    fn end_tag() {
        assert_eq!(
            tokens("</p>"),
            vec![Token::EndTag { name: "p".into() }, Token::Eof]
        );
    }

    #[test]
    fn comment() {
        assert_eq!(
            tokens("<!-- hi -->"),
            vec![Token::Comment(" hi ".into()), Token::Eof]
        );
    }

    #[test]
    fn doctype() {
        assert_eq!(
            tokens("<!DOCTYPE html>"),
            vec![
                Token::Doctype {
                    name: "html".into()
                },
                Token::Eof
            ]
        );
    }

    #[test]
    fn char_references() {
        let toks = tokens("a&amp;b&lt;c&#65;&#x42;");
        let chars: String = toks
            .iter()
            .filter_map(|t| match t {
                Token::Character(c) => Some(*c),
                _ => None,
            })
            .collect();
        assert_eq!(chars, "a&b<cAB");
    }

    #[test]
    fn uppercase_normalization() {
        assert_eq!(
            tokens("<DIV CLASS=X>"),
            vec![
                Token::StartTag {
                    name: "div".into(),
                    attrs: vec![attr("class", "X")],
                    self_closing: false,
                },
                Token::Eof
            ]
        );
    }

    #[test]
    fn unterminated_comment_at_eof() {
        assert_eq!(
            tokens("<!-- oops"),
            vec![Token::Comment(" oops".into()), Token::Eof]
        );
    }

    #[test]
    fn nbsp_and_invalid_ref() {
        // &nbsp; -> U+00A0 ; bare & with no match stays literal
        let toks = tokens("&nbsp;&zzz");
        let chars: String = toks
            .iter()
            .filter_map(|t| match t {
                Token::Character(c) => Some(*c),
                _ => None,
            })
            .collect();
        assert_eq!(chars, "\u{00A0}&zzz");
    }

    // --- raw text modes ---

    /// All Character tokens as one string.
    fn rawtext_body(toks: &[Token]) -> String {
        toks.iter()
            .filter_map(|t| match t {
                Token::Character(c) => Some(*c),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn rawtext_close_tag_multibyte_no_panic() {
        // A near-miss close tag with a multibyte char must not panic on a
        // mid-UTF-8 slice; content runs to EOF.
        let toks = tokens("<script>x</abc\u{1F600}>");
        let text: String = toks
            .iter()
            .filter_map(|t| match t {
                Token::Character(c) => Some(*c),
                _ => None,
            })
            .collect();
        assert!(text.starts_with('x'));
    }

    #[test]
    fn rawtext_script_keeps_lt_and_amp_literal() {
        let toks = tokens("<script>if(a<b){x&y}</script>");
        assert_eq!(
            toks[0],
            Token::StartTag {
                name: "script".into(),
                attrs: vec![],
                self_closing: false,
            }
        );
        // `<b` is NOT a tag and `&` is NOT decoded: one literal run.
        assert_eq!(rawtext_body(&toks), "if(a<b){x&y}");
        assert_eq!(
            toks[toks.len() - 2],
            Token::EndTag {
                name: "script".into(),
            }
        );
    }

    #[test]
    fn rawtext_style_keeps_lt_and_amp_literal() {
        let toks = tokens("<style>a<b & c</style>");
        assert_eq!(rawtext_body(&toks), "a<b & c");
        assert_eq!(
            toks[toks.len() - 2],
            Token::EndTag {
                name: "style".into(),
            }
        );
    }

    #[test]
    fn rcdata_textarea_decodes_entities_but_not_tags() {
        let toks = tokens("<textarea>a&amp;b<c></textarea>");
        // &amp; decodes to &, but `<c>` is plain text (not a tag), `>` included.
        assert_eq!(rawtext_body(&toks), "a&b<c>");
        assert_eq!(
            toks[toks.len() - 2],
            Token::EndTag {
                name: "textarea".into(),
            }
        );
    }

    #[test]
    fn rcdata_title_decodes_entity() {
        let toks = tokens("<title>x &amp; y</title>");
        assert_eq!(rawtext_body(&toks), "x & y");
    }

    #[test]
    fn rawtext_close_tag_case_insensitive() {
        let toks = tokens("<script>x</SCRIPT>");
        assert_eq!(rawtext_body(&toks), "x");
        assert_eq!(
            toks[toks.len() - 2],
            Token::EndTag {
                name: "script".into(),
            }
        );
    }

    #[test]
    fn rawtext_near_miss_close_tag_is_text() {
        // `</scriptx>` is not the close tag (no name boundary after "script");
        // `</scripty` and the rest stay literal until the real </script>.
        let toks = tokens("<script>a</scriptx>b</script>");
        assert_eq!(rawtext_body(&toks), "a</scriptx>b");
    }

    #[test]
    fn rawtext_of_elements_that_are_never_shown() {
        for name in ["iframe", "noembed", "noframes"] {
            let toks = tokens(&format!("<{name}><!-- <title><p></{name}><b>"));
            assert_eq!(rawtext_body(&toks), "<!-- <title><p>");
            assert!(
                matches!(toks[toks.len() - 2], Token::StartTag { ref name, .. } if name == "b")
            );
        }
    }

    #[test]
    fn nul_is_replaced_but_in_plain_text() {
        assert_eq!(
            tokens("a\0<b\0 c\0='\0' d=\0></b\0><!--\0--><!\0>"),
            vec![
                Token::Character('a'),
                Token::Character('\0'),
                Token::StartTag {
                    name: "b\u{fffd}".into(),
                    attrs: vec![attr("c\u{fffd}", "\u{fffd}"), attr("d", "\u{fffd}")],
                    self_closing: false,
                },
                Token::EndTag {
                    name: "b\u{fffd}".into()
                },
                Token::Comment("\u{fffd}".into()),
                Token::Comment("\u{fffd}".into()),
                Token::Eof
            ]
        );
        for name in ["style", "title"] {
            assert_eq!(
                rawtext_body(&tokens(&format!("<{name}>a\0</{name}>"))),
                "a\u{fffd}"
            );
        }
    }

    #[test]
    fn rawtext_eof_without_close_tag() {
        let toks = tokens("<script>abc");
        assert_eq!(rawtext_body(&toks), "abc");
        assert_eq!(toks.last(), Some(&Token::Eof));
    }

    // Differs from starfish-rs, where the slash ends the script. HTML ignores it
    // (13.2.6.1: only void and foreign elements can be self-closing).
    #[test]
    fn self_closing_slash_on_script_is_ignored() {
        let toks = tokens("<script/><b>x</script><i>");
        assert_eq!(rawtext_body(&toks), "<b>x");
        assert!(matches!(toks[toks.len() - 2], Token::StartTag { ref name, .. } if name == "i"));
    }

    #[test]
    fn named_references() {
        for (html, text) in [
            ("a&shy;b", "a\u{ad}b"),
            ("&copy;&euro;&hellip;&rarr;", "©€…→"),
            ("&NotEqualTilde;x", "≂\u{338}x"),
            // Without a `;`, only the old names, and the longest of them.
            ("&copy 1&copyx&AMP", "© 1©x&"),
            ("&notit;&notin;&not", "¬it;∉¬"),
            ("&frac12x&Agrave&yacute.", "½xÀý."), // the longest have 6 letters
            ("&euro &hellipx &", "&euro &hellipx &"),
            ("&bogus;&;&é;&a", "&bogus;&;&é;&a"),
        ] {
            assert_eq!(rawtext_body(&tokens(html)), text, "{html}");
            assert_eq!(
                rawtext_body(&tokens(&format!("<title>{html}"))),
                text,
                "{html}"
            );
        }
        for (value, want) in [
            ("?a=1&copy=2&lt;", "?a=1&copy=2<"),
            ("&copyx&notit;&copy;x&copy", "&copyx&notit;©x©"),
            ("&NotEqualTilde;&amp;", "≂\u{338}&"),
        ] {
            for html in [format!("<a b={value}>"), format!("<a b='{value}'>")] {
                match &tokens(&html)[0] {
                    Token::StartTag { attrs, .. } => assert_eq!(attrs[0].value, want, "{html}"),
                    other => panic!("expected a start tag, got {other:?}"),
                }
            }
        }
    }

    #[test]
    fn duplicate_attr_first_wins() {
        assert_eq!(
            tokens("<a x=1 y=2 X=3 y>")[0],
            Token::StartTag {
                name: "a".into(),
                attrs: vec![attr("x", "1"), attr("y", "2")],
                self_closing: false,
            }
        );
    }

    // Comparing each attribute with all others would take minutes.
    #[test]
    fn many_attributes() {
        let mut html = String::from("<a");
        for i in 0..300_000 {
            html.push_str(&format!(" a{i}"));
        }
        html.push_str(" a0=again>");
        match &tokens(&html)[0] {
            Token::StartTag { attrs, .. } => {
                assert_eq!(attrs.len(), 300_000);
                assert_eq!(attrs[0], attr("a0", ""));
                assert_eq!(attrs[299_999], attr("a299999", ""));
            }
            other => panic!("expected a start tag, got {other:?}"),
        }
    }

    #[test]
    fn question_mark_starts_a_bogus_comment() {
        assert_eq!(
            tokens("<?xml version='1.0'?><?"),
            vec![
                Token::Comment("?xml version='1.0'?".into()),
                Token::Comment("?".into()),
                Token::Eof
            ]
        );
    }

    #[test]
    fn many_empty_end_tags() {
        assert_eq!(tokens(&"</>".repeat(200_000)), vec![Token::Eof]);
        // They are text inside raw text.
        assert_eq!(rawtext_body(&tokens("<style></></style>")), "</>");
    }

    #[test]
    fn raw_text_ends_at_a_close_tag_cut_off_by_eof() {
        assert_eq!(
            tokens("<style>a</style")[1..],
            [
                Token::Character('a'),
                Token::EndTag {
                    name: "style".into()
                },
                Token::Eof
            ]
        );
    }

    #[test]
    fn numeric_reference_out_of_range() {
        assert_eq!(
            rawtext_body(&tokens("&#0;&#xD800;&#x110000;&#99999999999;&#;&#x;")),
            "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}&#;&#x;"
        );
    }
}
