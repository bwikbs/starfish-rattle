//! What a text is before it is on lines: `text-transform` and `white-space` (CSS Text 3 §2.1 and §4).

use starfish_style::{TextTransform, WhiteSpace};

/// `after_letter`: whether the text before ends with a letter, so that this one goes on with its word.
/// The words of `capitalize` were measured in Chrome.
pub(crate) fn transform(text: &str, how: TextTransform, after_letter: bool) -> String {
    match how {
        TextTransform::None => text.to_string(),
        TextTransform::Uppercase => text.to_uppercase(),
        TextTransform::Lowercase => text.to_lowercase(),
        TextTransform::Capitalize => capitalize(text, after_letter),
    }
}

fn capitalize(text: &str, mut in_word: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut before = None;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        // Whether these are on both sides of it, in a word.
        let mut between = |is: fn(char) -> bool| {
            in_word && before.is_some_and(is) && chars.peek().copied().is_some_and(is)
        };
        let goes_on = match c {
            '_' | '\u{ad}' | '\u{200d}' | '\u{300}'..='\u{36f}' | '\u{20d0}'..='\u{20ff}' => {
                in_word
            }
            '\'' | '\u{2019}' | '\u{b7}' => between(is_letter),
            '.' | ',' => between(|c| c.is_ascii_digit()),
            _ => is_letter(c) || c.is_numeric(),
        };
        if goes_on && !in_word {
            push_title(c, &mut out);
        } else {
            out.push(c);
        }
        in_word = goes_on;
        before = Some(c);
    }
    out
}

/// Of a word: each Han character, kana and Hangul syllable is one by itself.
pub(crate) fn is_letter(c: char) -> bool {
    let alone = matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..);
    c.is_alphabetic() && !alone
}

fn push_title(c: char, out: &mut String) {
    match c {
        // The two letters in one that have a form for this.
        '\u{1c4}'..='\u{1c6}' => out.push('\u{1c5}'),
        '\u{1c7}'..='\u{1c9}' => out.push('\u{1c8}'),
        '\u{1ca}'..='\u{1cc}' => out.push('\u{1cb}'),
        '\u{1f1}'..='\u{1f3}' => out.push('\u{1f2}'),
        // Georgian has capitals only for whole words.
        '\u{10d0}'..='\u{10ff}' => out.push(c),
        _ => {
            // "Ss" for one letter.
            let mut done = false;
            for upper in c.to_uppercase() {
                if done {
                    out.extend(upper.to_lowercase());
                } else {
                    out.push(upper);
                }
                done = done || upper.is_uppercase();
            }
        }
    }
}

/// `text` as it is in its box: what `white-space` collapses is a single space, also at its ends (the
/// lines drop it there), and none is beside a newline that stays.
pub(crate) fn collapse(text: &str, how: WhiteSpace) -> String {
    if how.keeps_spaces() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut in_space = false;
    for c in text.chars() {
        if c == '\n' && how.keeps_newlines() {
            in_space = false;
            out.push(c);
        } else if c.is_ascii_whitespace() {
            in_space = !out.ends_with('\n');
        } else {
            if in_space {
                out.push(' ');
            }
            in_space = false;
            out.push(c);
        }
    }
    if in_space {
        out.push(' ');
    }
    out
}

/// Whether there is something in a text, as `collapse` leaves it, that makes a line.
pub(crate) fn makes_a_line(text: &str, how: WhiteSpace) -> bool {
    let left = |c: char| c != ' ' || how.keeps_spaces();
    text.chars().any(left)
}

/// A part of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bit<'a> {
    /// With the spaces that stay at its end, or a tab.
    Word(&'a str),
    /// White space that collapsed.
    Space,
    Newline,
}

/// Cut a text, as `collapse` leaves it, where a line can end. Without such places all up to a newline
/// or tab is one word.
pub(crate) fn split<'a>(text: &'a str, how: WhiteSpace, out: &mut Vec<Bit<'a>>) {
    // Where the word began.
    let mut start = 0;
    // Whether the last char was a space that stays.
    let mut in_space = false;
    for (i, c) in text.char_indices() {
        let cut = match c {
            '\n' => how.keeps_newlines(),
            '\t' => how.keeps_spaces(),
            ' ' => !how.keeps_spaces(),
            _ => false,
        };
        if (cut || in_space && c != ' ' && how.wraps()) && start < i {
            out.push(Bit::Word(&text[start..i]));
            start = i;
        }
        in_space = c == ' ' && !cut;
        if cut {
            out.push(match c {
                '\n' => Bit::Newline,
                ' ' => Bit::Space,
                _ => Bit::Word("\t"),
            });
            start = i + 1;
        }
    }
    if start < text.len() {
        out.push(Bit::Word(&text[start..]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capitalize_finds_the_words_of_chrome() {
        for (text, want) in [
            ("one two-three", "One Two-Three"),
            ("4th 1a b2c", "4th 1a B2c"),
            ("it's o\u{2019}neil a\u{b7}b", "It's O\u{2019}neil A\u{b7}b"),
            ("'foo' (bar) a.b c:d", "'Foo' (Bar) A.B C:D"),
            ("foo_bar _foo x\u{ad}yz", "Foo_bar _Foo X\u{ad}yz"),
            ("1.5a 1.a", "1.5a 1.A"),
            ("e\u{301}a \u{301}a", "E\u{301}a \u{301}A"),
            ("foo\u{a0}bar", "Foo\u{a0}Bar"),
            ("\u{1c6}a \u{1f3}", "\u{1c5}a \u{1f2}"),
            ("\u{df}a \u{149}a \u{fb01}x", "Ssa \u{2bc}Na Fix"),
            (
                "\u{10d0}\u{10d1} \u{ac00}a \u{4e00}a",
                "\u{10d0}\u{10d1} \u{ac00}A \u{4e00}A",
            ),
        ] {
            assert_eq!(transform(text, TextTransform::Capitalize, false), want);
        }
        assert_eq!(transform("ab cd", TextTransform::Capitalize, true), "ab Cd");
        assert_eq!(transform("'s", TextTransform::Capitalize, true), "'S");
    }

    #[test]
    fn case_can_change_the_length() {
        assert_eq!(
            transform("stra\u{df}e \u{fb01}", TextTransform::Uppercase, false),
            "STRASSE FI"
        );
        let lower = transform("\u{130} \u{39f}\u{3a3}", TextTransform::Lowercase, false);
        assert_eq!(lower, "i\u{307} \u{3bf}\u{3c2}");
    }

    #[test]
    fn what_white_space_leaves() {
        let text = " a \t b \n\n c\n";
        for (how, want) in [
            (WhiteSpace::Normal, " a b c "),
            (WhiteSpace::Nowrap, " a b c "),
            (WhiteSpace::PreLine, " a b\n\nc\n"),
            (WhiteSpace::Pre, text),
            (WhiteSpace::PreWrap, text),
        ] {
            assert_eq!(collapse(text, how), want, "{how:?}");
        }
    }

    #[test]
    fn collapse_internal_and_edges() {
        for (text, want) in [
            ("a   b\n\tc", "a b c"),
            ("  hi  ", " hi "),
            ("   ", " "),
            ("", ""),
            ("word", "word"),
        ] {
            assert_eq!(collapse(text, WhiteSpace::Normal), want);
        }
    }

    #[test]
    fn bits_of_a_text() {
        use Bit::{Newline, Space, Word};
        for (text, how, want) in [
            (
                " ab c ",
                WhiteSpace::Normal,
                vec![Space, Word("ab"), Space, Word("c"), Space],
            ),
            (
                "a b\nc",
                WhiteSpace::PreLine,
                vec![Word("a"), Space, Word("b"), Newline, Word("c")],
            ),
            (
                "  a  b\t\t c \n\n",
                WhiteSpace::PreWrap,
                vec![
                    Word("  "),
                    Word("a  "),
                    Word("b"),
                    Word("\t"),
                    Word("\t"),
                    Word(" "),
                    Word("c "),
                    Newline,
                    Newline,
                ],
            ),
            (
                "  a  b\tc\n",
                WhiteSpace::Pre,
                vec![Word("  a  b"), Word("\t"), Word("c"), Newline],
            ),
            ("", WhiteSpace::Pre, vec![]),
        ] {
            let mut bits = Vec::new();
            split(text, how, &mut bits);
            assert_eq!(bits, want, "{text:?} {how:?}");
        }
    }

    #[test]
    fn only_some_white_space_makes_a_line() {
        for (text, normal, pre_line, pre) in [
            ("", false, false, false),
            (" ", false, false, true),
            ("\n", true, true, true),
        ] {
            let of = |how| makes_a_line(text, how);
            assert_eq!(
                [
                    of(WhiteSpace::Normal),
                    of(WhiteSpace::PreLine),
                    of(WhiteSpace::Pre)
                ],
                [normal, pre_line, pre],
                "{text:?}"
            );
        }
    }
}
