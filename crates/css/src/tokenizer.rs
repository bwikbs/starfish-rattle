// Ported from starfish-rs crates/css/src/tokenizer.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! A tokenizer for the useful part of CSS Syntax 3. It drops comments.

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    /// Keeps its source case.
    Ident(String),
    /// `rgb(` is `Function("rgb")`: the token includes the parenthesis.
    Function(String),
    /// Without the `@`.
    AtKeyword(String),
    /// Without the `#`.
    Hash(String),
    /// Without the quotes, and with escapes resolved.
    Str(String),
    Number(f32),
    /// `50%` is `Percentage(50.0)`.
    Percentage(f32),
    /// The unit is lowercase.
    Dimension {
        value: f32,
        unit: String,
    },
    /// Any other single character.
    Delim(char),
    /// A whole run of whitespace, with the comments inside it.
    Whitespace,
    Colon,
    Semicolon,
    Comma,
    /// `<!--`
    Cdo,
    /// `-->`
    Cdc,
    LeftBrace,
    RightBrace,
    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,
    Eof,
}

pub struct Tokenizer<'a> {
    input: &'a str,
    /// Always on a char boundary between tokens.
    pos: usize,
    /// Between an unquoted `url(` and its `)`, where brackets, quotes and `/*` are text.
    in_url: bool,
}

impl<'a> Tokenizer<'a> {
    pub fn new(input: &'a str) -> Tokenizer<'a> {
        Tokenizer {
            input,
            pos: 0,
            in_url: false,
        }
    }

    /// The byte offset where the next token starts, or the comments before it.
    pub fn pos(&self) -> usize {
        self.pos
    }

    /// Skips comments and returns the next token. At the end it keeps returning `Token::Eof`.
    pub fn next_token(&mut self) -> Token {
        self.skip_comments();
        let Some(b) = self.peek() else {
            return Token::Eof;
        };
        match b {
            _ if is_whitespace(b) => self.consume_whitespace(),
            _ if self.in_url => self.consume_url(),
            b'{' => self.single(Token::LeftBrace),
            b'}' => self.single(Token::RightBrace),
            b'(' => self.single(Token::LeftParen),
            b')' => self.single(Token::RightParen),
            b'[' => self.single(Token::LeftBracket),
            b']' => self.single(Token::RightBracket),
            b':' => self.single(Token::Colon),
            b';' => self.single(Token::Semicolon),
            b',' => self.single(Token::Comma),
            b'"' | b'\'' => self.consume_string(b as char),
            b'#' => self.consume_hash(),
            b'@' => self.consume_at(),
            b'+' | b'-' | b'.' if self.is_number_start() => self.consume_numeric(),
            b'0'..=b'9' => self.consume_numeric(),
            b'<' if self.input[self.pos..].starts_with("<!--") => {
                self.pos += 4;
                Token::Cdo
            }
            b'-' if self.input[self.pos..].starts_with("-->") => {
                self.pos += 3;
                Token::Cdc
            }
            _ if self.starts_ident() => self.consume_ident_like(),
            // ASCII, because every other byte starts an identifier.
            _ => self.single(Token::Delim(b as char)),
        }
    }

    /// Lets the parser take the span of a token without the comments before it.
    pub(crate) fn skip_comments(&mut self) {
        while !self.in_url && self.peek() == Some(b'/') && self.peek_at(1) == Some(b'*') {
            self.pos += 2;
            loop {
                match self.peek() {
                    // An unclosed comment runs to the end.
                    None => return,
                    Some(b'*') if self.peek_at(1) == Some(b'/') => {
                        self.pos += 2;
                        break;
                    }
                    Some(_) => self.pos += 1,
                }
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.peek_at(0)
    }

    fn peek_at(&self, offset: usize) -> Option<u8> {
        self.input.as_bytes().get(self.pos + offset).copied()
    }

    fn bump_char(&mut self) -> Option<char> {
        let c = self.input[self.pos..].chars().next()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn single(&mut self, token: Token) -> Token {
        self.pos += 1;
        token
    }

    fn consume_whitespace(&mut self) -> Token {
        while matches!(self.peek(), Some(b) if is_whitespace(b)) {
            self.pos += 1;
            self.skip_comments();
        }
        Token::Whitespace
    }

    fn consume_string(&mut self, quote: char) -> Token {
        self.pos += 1;
        let mut s = String::new();
        // An unclosed string runs to the end.
        while let Some(c) = self.bump_char() {
            if c == quote {
                break;
            }
            if matches!(c, '\n' | '\r' | '\u{c}') {
                // Without a quote the line is no string, and no value takes this token.
                self.pos -= 1;
                return Token::Delim(quote);
            }
            if c != '\\' {
                s.push(c);
            } else if self.input[self.pos..].starts_with("\r\n") {
                self.pos += 2;
            } else if matches!(self.peek(), Some(b) if is_newline(b)) {
                self.pos += 1;
            } else if self.peek().is_some() {
                s.push(self.consume_escape());
            }
        }
        Token::Str(s)
    }

    fn consume_hash(&mut self) -> Token {
        self.pos += 1;
        let name = self.consume_name();
        if name.is_empty() {
            Token::Delim('#')
        } else {
            Token::Hash(name)
        }
    }

    fn consume_at(&mut self) -> Token {
        self.pos += 1;
        if self.starts_ident() {
            Token::AtKeyword(self.consume_name())
        } else {
            Token::Delim('@')
        }
    }

    fn consume_ident_like(&mut self) -> Token {
        let name = self.consume_name();
        if self.peek() != Some(b'(') {
            return Token::Ident(name);
        }
        self.pos += 1;
        if name.eq_ignore_ascii_case("url") {
            let mut rest = self.input[self.pos..].bytes();
            let first = rest.find(|b: &u8| !is_whitespace(*b));
            self.in_url = !matches!(first, Some(b'"' | b'\''));
        }
        Token::Function(name)
    }

    /// The `)` of an unquoted `url(`, or the text before it as a `Str`, so that it looks like
    /// `url("..")` to the parser. Whitespace splits the text, which only a bad url has inside.
    // shortcut: a bad url, such as `url(a"b)`, ends where it should but does not make its
    // declaration invalid; `Token` needs a variant for that.
    fn consume_url(&mut self) -> Token {
        if self.peek() == Some(b')') {
            self.in_url = false;
            return self.single(Token::RightParen);
        }
        let mut s = String::new();
        while let Some(b) = self.peek() {
            if b == b')' || is_whitespace(b) {
                break;
            }
            if self.is_escape(0) {
                self.pos += 1;
                s.push(self.consume_escape());
            } else if let Some(c) = self.bump_char() {
                s.push(c);
            }
        }
        Token::Str(s)
    }

    fn consume_name(&mut self) -> String {
        let mut name = String::new();
        loop {
            let start = self.pos;
            while matches!(self.peek(), Some(b) if is_ident_start(b) || b.is_ascii_digit()) {
                self.pos += 1;
            }
            name.push_str(&self.input[start..self.pos]);
            if !self.is_escape(0) {
                return name;
            }
            self.pos += 1;
            name.push(self.consume_escape());
        }
    }

    /// Whether an identifier starts here. A `-` starts one only before a letter, an escape or another `-`,
    /// so that `2-3` is two numbers.
    fn starts_ident(&self) -> bool {
        let letter = usize::from(self.peek() == Some(b'-'));
        self.is_escape(letter) || matches!(self.peek_at(letter), Some(b) if is_ident_start(b))
    }

    /// Whether the byte at `offset` is a `\` that escapes something: before a newline it does not.
    fn is_escape(&self, offset: usize) -> bool {
        self.peek_at(offset) == Some(b'\\')
            && !matches!(self.peek_at(offset + 1), Some(b) if is_newline(b))
    }

    /// What the text after a `\` stands for: 1 to 6 hex digits and one whitespace, or any char.
    fn consume_escape(&mut self) -> char {
        let rest = &self.input[self.pos..];
        let digits = rest
            .bytes()
            .take(6)
            .take_while(|b: &u8| b.is_ascii_hexdigit())
            .count();
        if digits == 0 {
            return self.bump_char().unwrap_or(char::REPLACEMENT_CHARACTER);
        }
        let code = u32::from_str_radix(&rest[..digits], 16).unwrap_or(0);
        self.pos += digits;
        if self.input[self.pos..].starts_with("\r\n") {
            self.pos += 2;
        } else if matches!(self.peek(), Some(b) if is_whitespace(b)) {
            self.pos += 1;
        }
        // Not a surrogate and not above U+10FFFF.
        let c = char::from_u32(code).filter(|c| *c != '\0');
        c.unwrap_or(char::REPLACEMENT_CHARACTER)
    }

    /// Whether a `+`, `-` or `.` here starts a number.
    fn is_number_start(&self) -> bool {
        let digits = if self.peek() == Some(b'.') || self.peek_at(1) != Some(b'.') {
            1
        } else {
            2
        };
        matches!(self.peek_at(digits), Some(b'0'..=b'9'))
    }

    fn consume_numeric(&mut self) -> Token {
        let start = self.pos;
        if matches!(self.peek(), Some(b'+' | b'-')) {
            self.pos += 1;
        }
        self.consume_digits();
        if self.peek() == Some(b'.') && matches!(self.peek_at(1), Some(b'0'..=b'9')) {
            self.pos += 1;
            self.consume_digits();
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            let digits = if matches!(self.peek_at(1), Some(b'+' | b'-')) {
                2
            } else {
                1
            };
            // Otherwise the `e` starts a unit, as in `.67em`.
            if matches!(self.peek_at(digits), Some(b'0'..=b'9')) {
                self.pos += digits;
                self.consume_digits();
            }
        }
        let value: f32 = self.input[start..self.pos].parse().unwrap_or(0.0);

        match self.peek() {
            Some(b'%') => self.single(Token::Percentage(value)),
            _ if self.starts_ident() => Token::Dimension {
                value,
                unit: self.consume_name().to_ascii_lowercase(),
            },
            _ => Token::Number(value),
        }
    }

    fn consume_digits(&mut self) {
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
    }
}

fn is_newline(b: u8) -> bool {
    matches!(b, b'\n' | b'\r' | 0x0c)
}

fn is_whitespace(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0c)
}

/// Every byte of a non-ASCII char counts, so a name ends on a char boundary.
fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b == b'-' || b >= 0x80
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lex(s: &str) -> Vec<Token> {
        let mut t = Tokenizer::new(s);
        let mut out = Vec::new();
        loop {
            let tok = t.next_token();
            let eof = tok == Token::Eof;
            out.push(tok);
            if eof {
                break;
            }
        }
        out
    }

    #[test]
    fn ident() {
        assert_eq!(lex("div"), vec![Token::Ident("div".into()), Token::Eof]);
    }

    #[test]
    fn class_delim() {
        assert_eq!(
            lex(".foo"),
            vec![Token::Delim('.'), Token::Ident("foo".into()), Token::Eof]
        );
    }

    #[test]
    fn hash() {
        assert_eq!(lex("#bar"), vec![Token::Hash("bar".into()), Token::Eof]);
    }

    #[test]
    fn numbers() {
        assert_eq!(
            lex("12px"),
            vec![
                Token::Dimension {
                    value: 12.0,
                    unit: "px".into()
                },
                Token::Eof
            ]
        );
        assert_eq!(lex("50%"), vec![Token::Percentage(50.0), Token::Eof]);
        assert_eq!(lex("1.5"), vec![Token::Number(1.5), Token::Eof]);
        assert_eq!(lex("-3"), vec![Token::Number(-3.0), Token::Eof]);
    }

    #[test]
    fn function_and_args() {
        assert_eq!(
            lex("rgb(0,0,0)"),
            vec![
                Token::Function("rgb".into()),
                Token::Number(0.0),
                Token::Comma,
                Token::Number(0.0),
                Token::Comma,
                Token::Number(0.0),
                Token::RightParen,
                Token::Eof,
            ]
        );
    }

    #[test]
    fn string_with_space() {
        assert_eq!(
            lex("\"Helvetica Neue\""),
            vec![Token::Str("Helvetica Neue".into()), Token::Eof]
        );
    }

    #[test]
    fn comment_dropped() {
        assert_eq!(
            lex("a /* c */ b"),
            vec![
                Token::Ident("a".into()),
                Token::Whitespace,
                Token::Ident("b".into()),
                Token::Eof,
            ]
        );
    }

    #[test]
    fn assorted_delims() {
        assert_eq!(
            lex(">+~*!"),
            vec![
                Token::Delim('>'),
                Token::Delim('+'),
                Token::Delim('~'),
                Token::Delim('*'),
                Token::Delim('!'),
                Token::Eof,
            ]
        );
    }

    #[test]
    fn structural_tokens() {
        assert_eq!(
            lex("{}();:,"),
            vec![
                Token::LeftBrace,
                Token::RightBrace,
                Token::LeftParen,
                Token::RightParen,
                Token::Semicolon,
                Token::Colon,
                Token::Comma,
                Token::Eof,
            ]
        );
    }

    #[test]
    fn unterminated_string() {
        assert_eq!(lex("\"abc"), vec![Token::Str("abc".into()), Token::Eof]);
    }

    #[test]
    fn unterminated_comment() {
        assert_eq!(lex("/* abc"), vec![Token::Eof]);
    }

    #[test]
    fn exponent_or_unit() {
        assert_eq!(
            lex(".67em")[0],
            Token::Dimension {
                value: 0.67,
                unit: "em".into()
            }
        );
        assert_eq!(lex("1e3")[0], Token::Number(1000.0));
        assert_eq!(
            lex("1e-2PX")[0],
            Token::Dimension {
                value: 0.01,
                unit: "px".into()
            }
        );
        assert_eq!(
            lex("+.5e")[0],
            Token::Dimension {
                value: 0.5,
                unit: "e".into()
            }
        );
    }

    #[test]
    fn a_minus_is_a_sign_a_name_or_a_delim() {
        let unit = |value: f32, unit: &str| Token::Dimension {
            value,
            unit: unit.into(),
        };
        for (css, want) in [
            ("2-3", vec![Token::Number(2.0), Token::Number(-3.0)]),
            ("2-.5", vec![Token::Number(2.0), Token::Number(-0.5)]),
            ("2-a", vec![unit(2.0, "-a")]),
            ("2--3", vec![unit(2.0, "--3")]),
            ("2px-3", vec![unit(2.0, "px-3")]),
            ("2-", vec![Token::Number(2.0), Token::Delim('-')]),
            (
                "2-%",
                vec![Token::Number(2.0), Token::Delim('-'), Token::Delim('%')],
            ),
            ("-a", vec![Token::Ident("-a".into())]),
            ("--", vec![Token::Ident("--".into())]),
            ("-é", vec![Token::Ident("-é".into())]),
            (
                "- a",
                vec![
                    Token::Delim('-'),
                    Token::Whitespace,
                    Token::Ident("a".into()),
                ],
            ),
            ("@-a", vec![Token::AtKeyword("-a".into())]),
            ("@-1", vec![Token::Delim('@'), Token::Number(-1.0)]),
        ] {
            let mut toks = lex(css);
            toks.pop();
            assert_eq!(toks, want, "{css}");
        }
    }

    #[test]
    fn escapes() {
        for (css, want) in [
            ("\\72 ed", "red"),
            ("\\72\ned", "red"),
            ("\\72\r\ned", "red"),
            ("\\72\ted", "red"),
            ("r\\65 d", "red"),
            ("\\000072ed", "red"),
            ("\\72\\65\\64", "red"),
            ("\\72 \\65 \\64 ", "red"),
            ("\\rx\\;\\}\\ \\\"", "rx;} \""),
            ("\\1F600", "\u{1F600}"),
            ("\\0000611", "a1"),
            ("-\\61", "-a"),
            ("\\-1", "-1"),
            ("\\é", "é"),
            (
                "\\0 \\000000\\d800\\DFFF\\110000\\ffffff",
                "\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd}",
            ),
            ("a\\", "a\u{fffd}"),
        ] {
            assert_eq!(lex(css), [Token::Ident(want.into()), Token::Eof], "{css:?}");
            assert_eq!(
                lex(&format!("#{css}"))[0],
                Token::Hash(want.into()),
                "{css:?}"
            );
            assert_eq!(
                lex(&format!("@{css}"))[0],
                Token::AtKeyword(want.into()),
                "{css:?}"
            );
            assert_eq!(
                lex(&format!("url({css}"))[1],
                Token::Str(want.into()),
                "{css:?}"
            );
            let unit = Token::Dimension {
                value: 1.0,
                unit: want.to_lowercase(),
            };
            assert_eq!(lex(&format!("1{css}"))[0], unit, "{css:?}");
        }
        assert_eq!(lex("\\72 gb(")[0], Token::Function("rgb".into()));
        assert_eq!(lex("u\\72l([)")[1], Token::Str("[".into()));
        // One whitespace belongs to the escape, and only after hex digits.
        assert_eq!(lex("\\61  b")[1], Token::Whitespace);
        assert_eq!(lex("\\g b")[1], Token::Whitespace);
        for newline in ["\n", "\r", "\u{c}"] {
            assert_eq!(
                lex(&format!("\\{newline}a"))[0],
                Token::Delim('\\'),
                "{newline:?}"
            );
            assert_eq!(
                lex(&format!("#\\{newline}a"))[0],
                Token::Delim('#'),
                "{newline:?}"
            );
            assert_eq!(
                lex(&format!("1-\\{newline}a"))[1],
                Token::Delim('-'),
                "{newline:?}"
            );
        }
    }

    #[test]
    fn escapes_and_newlines_in_strings() {
        for (css, want) in [
            ("'\\61  b\\'c'", "a b'c"),
            ("'a\\\nb\\\r\nc\\\rd\\\u{c}e'", "abcde"),
            ("'\\0'", "\u{fffd}"),
            ("'a\\", "a"),
            ("'\\22 \"'", "\"\""),
        ] {
            assert_eq!(lex(css), [Token::Str(want.into()), Token::Eof], "{css:?}");
        }
        for newline in ["\n", "\r\n", "\u{c}"] {
            assert_eq!(
                lex(&format!("'a{newline}b")),
                [
                    Token::Delim('\''),
                    Token::Whitespace,
                    Token::Ident("b".into()),
                    Token::Eof
                ]
            );
        }
    }

    #[test]
    fn whole_non_ascii_chars() {
        assert_eq!(lex("tést")[0], Token::Ident("tést".into()));
        assert_eq!(lex("#平和")[0], Token::Hash("平和".into()));
        assert_eq!(lex("'\\é平'")[0], Token::Str("é平".into()));
    }

    #[test]
    fn unquoted_url_is_text_up_to_its_parenthesis() {
        let url = |name: &str, text: &str| {
            let mut toks = vec![Token::Function(name.into())];
            if !text.is_empty() {
                toks.push(Token::Str(text.into()));
            }
            toks.extend([Token::RightParen, Token::Ident("x".into()), Token::Eof]);
            toks
        };
        for (css, text) in [
            ("url()x", ""),
            ("url(a.png)x", "a.png"),
            ("url(a[1{(.png)x", "a[1{(.png"),
            ("url(a;b}c]d)x", "a;b}c]d"),
            ("url(//h/*a)x", "//h/*a"),
            ("url(/*a*/)x", "/*a*/"),
            ("url(a'b\"c)x", "a'b\"c"),
            ("url(a\\)b\\\\)x", "a)b\\"),
            ("url(평\\화)x", "평화"),
        ] {
            assert_eq!(lex(css), url("url", text), "{css}");
            let upper = css.replacen("url", "URL", 1);
            assert_eq!(lex(&upper), url("URL", text), "{upper}");
        }
        assert_eq!(lex("url( \n a )").len(), 6); // with two `Whitespace`
        // Only `url` is special, and only without quotes.
        assert_eq!(lex("curl([)")[1], Token::LeftBracket);
        assert_eq!(lex("url (/**/[)")[3], Token::LeftBracket);
        assert_eq!(
            lex("url( \n\")\" [/**/)"),
            vec![
                Token::Function("url".into()),
                Token::Whitespace,
                Token::Str(")".into()),
                Token::Whitespace,
                Token::LeftBracket,
                Token::RightParen,
                Token::Eof
            ]
        );
        let quoted = |s: &str| {
            vec![
                Token::Function("url".into()),
                Token::Str(s.into()),
                Token::RightParen,
                Token::Eof,
            ]
        };
        assert_eq!(lex("url('a[)/*b')"), quoted("a[)/*b"));
        // A backslash before a newline is no escape, so it is text and the newline whitespace.
        for newline in ["\n", "\r\n", "\u{c}"] {
            assert_eq!(
                lex(&format!("url(a\\{newline}b)")),
                vec![
                    Token::Function("url".into()),
                    Token::Str("a\\".into()),
                    Token::Whitespace,
                    Token::Str("b".into()),
                    Token::RightParen,
                    Token::Eof
                ]
            );
        }
        // The end of the input closes it.
        for css in ["url(", "url( ", "url(a[", "url(a\\", "url(a\\)", "url(/*"] {
            assert!(!lex(css).contains(&Token::RightParen), "{css}");
        }
    }

    /// Joins pseudorandom pieces that matter to the tokenizer.
    #[test]
    fn any_input_ends_and_every_token_advances() {
        let pieces = [
            "/*",
            "*/",
            "/",
            "\"",
            "'",
            "\\",
            "#",
            "@",
            "+",
            "-",
            ".",
            "0",
            "9",
            "e",
            "E",
            "%",
            "a",
            "_",
            "(",
            ")",
            "{",
            "}",
            "[",
            "]",
            ":",
            ";",
            ",",
            " ",
            "\n",
            "\0",
            "!",
            "é",
            "平",
            "url(",
            "\u{1F600}",
            "\u{FFFD}",
        ];
        let mut state = 1u32;
        for _ in 0..2_000 {
            let mut css = String::new();
            for _ in 0..40 {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                css.push_str(pieces[(state >> 16) as usize % pieces.len()]);
            }
            let mut tokenizer = Tokenizer::new(&css);
            loop {
                let before = tokenizer.pos();
                if tokenizer.next_token() == Token::Eof {
                    break;
                }
                assert!(tokenizer.pos() > before, "stuck at {before} in {css:?}");
                assert!(css.is_char_boundary(tokenizer.pos()), "{css:?}");
            }
            assert_eq!(tokenizer.pos(), css.len());
            assert_eq!(tokenizer.next_token(), Token::Eof);
        }
    }

    #[test]
    fn extreme_numbers() {
        assert_eq!(
            lex("1e99999999999999999999")[0],
            Token::Number(f32::INFINITY)
        );
        assert_eq!(lex("1e-99999999999999999999")[0], Token::Number(0.0));
        assert_eq!(lex(&"9".repeat(10_000))[0], Token::Number(f32::INFINITY));
    }
}
