//! Where a line can end without white space, as measured in Chrome 159: two ASCII chars have rules of
//! their own there, and others those of Unicode (UAX #14).

use starfish_style::WordBreak;

/// What a char does to the line ends around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    /// Of a word that is not cut, digits too.
    Letter,
    /// Han characters, kana, Hangul and pictures, between which lines end.
    Wide,
    /// Goes with the char before it.
    Mark,
    /// Opening punctuation, the wide one of CJK apart, and pairs of both kinds, the closing one second.
    Open,
    WideOpen,
    Pairs,
    WidePairs,
    /// What no line starts with. After a `Stop`, no line ends before a letter either.
    Close,
    Stop,
    Quote,
    StartQuote,
    EndQuote,
    /// What is before a number, such as a currency, and after one.
    Prefix,
    Postfix,
    /// A line can end after these. `Hyphen` is with a word that it starts.
    After,
    Hyphen,
    /// Before it.
    Before,
    /// Both.
    Dash,
    /// No line ends beside them, but between an `After` and a `Glue`.
    Glue,
    Joiner,
    /// The zero width space.
    Zero,
}

use Class::*;

/// The chars from U+0080 on that are not of the class of their block, by code point: first, last. Made
/// from Unicode's Line_Break, General_Category and East_Asian_Width.
// shortcut: other scripts have letters only, so Thai, where Chrome knows the words, does not break, nor
// do the lines end at the punctuation of Ethiopic or Tibetan; add them when the fonts have the glyphs.
#[rustfmt::skip]
const CLASSES: &[(u32, u32, Class)] = &[
    (0x80, 0x84, Mark), (0x86, 0x9f, Mark), (0xa0, 0xa0, Glue), (0xa1, 0xa1, Open),
    (0xa2, 0xa2, Postfix), (0xa3, 0xa5, Prefix), (0xab, 0xab, StartQuote), (0xad, 0xad, After),
    (0xb0, 0xb0, Postfix), (0xb1, 0xb1, Prefix), (0xb4, 0xb4, Before), (0xbb, 0xbb, EndQuote),
    (0xbf, 0xbf, Open), (0x2c8, 0x2c8, Before), (0x2cc, 0x2cc, Before), (0x2df, 0x2df, Before),
    (0x300, 0x34e, Mark), (0x34f, 0x34f, Glue), (0x350, 0x35b, Mark), (0x35c, 0x362, Glue),
    (0x363, 0x36f, Mark), (0x37e, 0x37e, Stop), (0x483, 0x489, Mark), (0x1ab0, 0x1ace, Mark),
    (0x1dc0, 0x1dcc, Mark), (0x1dcd, 0x1dcd, Glue), (0x1dce, 0x1dfb, Mark), (0x1dfc, 0x1dfc, Glue),
    (0x1dfd, 0x1dff, Mark), (0x2000, 0x2006, After), (0x2007, 0x2007, Glue),
    (0x2008, 0x200a, After), (0x200b, 0x200b, Zero), (0x200c, 0x200f, Mark),
    (0x2010, 0x2010, Hyphen), (0x2011, 0x2011, Glue), (0x2012, 0x2013, Hyphen),
    (0x2014, 0x2014, Dash), (0x2018, 0x2018, StartQuote), (0x2019, 0x2019, EndQuote),
    (0x201a, 0x201a, Open), (0x201b, 0x201c, StartQuote), (0x201d, 0x201d, EndQuote),
    (0x201e, 0x201e, Open), (0x201f, 0x201f, StartQuote), (0x2024, 0x2026, Close),
    (0x2027, 0x2027, After), (0x202a, 0x202e, Mark), (0x202f, 0x202f, Glue),
    (0x2030, 0x2037, Postfix), (0x2039, 0x2039, StartQuote), (0x203a, 0x203a, EndQuote),
    (0x203c, 0x203d, Close), (0x2044, 0x2044, Stop), (0x2045, 0x2045, Open),
    (0x2046, 0x2049, Close), (0x2056, 0x2056, After), (0x2057, 0x2057, Postfix),
    (0x2058, 0x205b, After), (0x205d, 0x205f, After), (0x2060, 0x2060, Joiner),
    (0x2066, 0x206f, Mark), (0x207d, 0x207d, Open), (0x207e, 0x207e, Close), (0x208d, 0x208d, Open),
    (0x208e, 0x208e, Close), (0x20a0, 0x20a6, Prefix), (0x20a7, 0x20a7, Postfix),
    (0x20a8, 0x20b5, Prefix), (0x20b6, 0x20b6, Postfix), (0x20b7, 0x20ba, Prefix),
    (0x20bb, 0x20bb, Postfix), (0x20bc, 0x20bd, Prefix), (0x20be, 0x20be, Postfix),
    (0x20bf, 0x20bf, Prefix), (0x20c0, 0x20c0, Postfix), (0x20c1, 0x20cf, Prefix),
    (0x20d0, 0x20f0, Mark), (0x2103, 0x2103, Postfix), (0x2109, 0x2109, Postfix),
    (0x2116, 0x2116, Prefix), (0x2212, 0x2213, Prefix), (0x22ef, 0x22ef, Close),
    (0x2308, 0x230b, Pairs), (0x231a, 0x231b, Wide), (0x2329, 0x2329, WideOpen),
    (0x232a, 0x232a, Close), (0x23f0, 0x23f3, Wide), (0x2600, 0x2603, Wide), (0x2614, 0x2615, Wide),
    (0x2618, 0x2618, Wide), (0x261a, 0x261f, Wide), (0x2639, 0x263b, Wide), (0x2668, 0x2668, Wide),
    (0x267f, 0x267f, Wide), (0x26bd, 0x26c8, Wide), (0x26cd, 0x26cd, Wide), (0x26cf, 0x26d1, Wide),
    (0x26d3, 0x26d4, Wide), (0x26d8, 0x26d9, Wide), (0x26dc, 0x26dc, Wide), (0x26df, 0x26e1, Wide),
    (0x26ea, 0x26ea, Wide), (0x26f1, 0x26f5, Wide), (0x26f7, 0x26fa, Wide), (0x26fd, 0x2704, Wide),
    (0x2708, 0x270d, Wide), (0x275b, 0x2760, Quote), (0x2762, 0x2763, Close),
    (0x2764, 0x2764, Wide), (0x2768, 0x2775, Pairs), (0x27e6, 0x27ef, Pairs),
    (0x3000, 0x3000, After), (0x3001, 0x3002, Close), (0x3005, 0x3005, Close),
    (0x3008, 0x3011, WidePairs), (0x3014, 0x301b, WidePairs), (0x301c, 0x301c, Close),
    (0x301d, 0x301d, WideOpen), (0x301e, 0x301f, Close), (0x302a, 0x302f, Mark),
    (0x3035, 0x3035, Mark), (0x303b, 0x303c, Close), (0x3099, 0x309a, Mark),
    (0x309b, 0x309e, Close), (0x30a0, 0x30a0, Close), (0x30fb, 0x30fb, Close),
    (0x30fd, 0x30fe, Close), (0xa015, 0xa015, Close), (0xfe00, 0xfe0f, Mark),
    (0xfe10, 0xfe10, Stop), (0xfe11, 0xfe12, Close), (0xfe13, 0xfe14, Stop),
    (0xfe15, 0xfe16, Close), (0xfe17, 0xfe17, WideOpen), (0xfe18, 0xfe19, Close),
    (0xfe20, 0xfe2f, Mark), (0xfe35, 0xfe44, WidePairs), (0xfe47, 0xfe47, WideOpen),
    (0xfe48, 0xfe48, Close), (0xfe50, 0xfe50, Close), (0xfe52, 0xfe57, Close),
    (0xfe59, 0xfe5e, WidePairs), (0xfe69, 0xfe69, Prefix), (0xfe6a, 0xfe6a, Postfix),
    (0xfeff, 0xfeff, Joiner), (0xff01, 0xff01, Close), (0xff04, 0xff04, Prefix),
    (0xff05, 0xff05, Postfix), (0xff08, 0xff08, WideOpen), (0xff09, 0xff09, Close),
    (0xff0c, 0xff0c, Close), (0xff0e, 0xff0e, Close), (0xff1a, 0xff1b, Close),
    (0xff1f, 0xff1f, Close), (0xff3b, 0xff3b, WideOpen), (0xff3d, 0xff3d, Close),
    (0xff5b, 0xff5b, WideOpen), (0xff5d, 0xff5d, Close), (0xff5f, 0xff5f, WideOpen),
    (0xff60, 0xff61, Close), (0xff62, 0xff62, WideOpen), (0xff63, 0xff65, Close),
    (0xff9e, 0xff9f, Close), (0xffe0, 0xffe0, Postfix), (0xffe1, 0xffe1, Prefix),
    (0xffe5, 0xffe6, Prefix), (0xffe8, 0xffee, Letter), (0x1f3fb, 0x1f3ff, Mark),
    (0xe0000, 0xe0fff, Mark),
];

fn class(c: char) -> Class {
    match c {
        '(' | '[' | '{' => return Open,
        '}' | '!' | '?' => return Close,
        ')' | ']' | ',' | '.' | ':' | ';' | '/' => return Stop,
        '"' | '\'' => return Quote,
        '$' | '+' | '\\' => return Prefix,
        '%' => return Postfix,
        '-' => return Hyphen,
        '|' => return After,
        '\0'..='\u{7f}' => return Letter,
        _ => {}
    }
    let n = c as u32;
    let at = CLASSES.partition_point(|r| r.1 < n);
    match CLASSES.get(at).filter(|r| r.0 <= n) {
        Some((first, _, class @ (Pairs | WidePairs))) => match (class, (n - first) % 2) {
            (_, 1) => Close,
            (Pairs, _) => Open,
            _ => WideOpen,
        },
        Some((_, _, class)) => *class,
        None => match n {
            0x1100..=0x11ff | 0x2e80..=0xa4cf | 0xa960..=0xa97f | 0xac00..=0xd7ff => Wide,
            0xf900..=0xfaff | 0xfe30..=0xfe6f | 0xff00..=0xffef | 0x1f000.. => Wide,
            _ => Letter,
        },
    }
}

/// Whether `c` is as wide as a Han character, punctuation too.
fn is_east_asian(c: char) -> bool {
    class(c) == Wide
        || matches!(c, '\u{3000}'..='\u{30ff}' | '\u{fe30}'..='\u{fe6f}' | '\u{ff00}'..='\u{ffef}')
}

/// Whether a line can end between the chars `a` and `b`, which are next to each other. `before` is the
/// one before `a`, and `after` the one after `b`.
pub(crate) fn may_break(
    before: Option<char>,
    a: char,
    b: char,
    after: Option<char>,
    how: WordBreak,
) -> bool {
    let all = how == WordBreak::BreakAll;
    if a.is_ascii() && b.is_ascii() {
        return ascii(before, a, b, all);
    }
    if how == WordBreak::KeepAll && a.is_alphanumeric() && b.is_alphanumeric() {
        return false;
    }
    let is_digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
    let is_wide = |c: Option<char>| c.is_some_and(is_east_asian);
    let (x, y) = (class(a), class(b));
    match (x, y) {
        (_, Zero | Mark) => false,
        (Zero, _) => true,
        (_, Joiner) | (Joiner, _) => false,
        (After | Hyphen, Glue) => true,
        (Glue, _) | (_, Glue) | (_, Close | Stop) | (Open | WideOpen, _) => false,
        // Quotes stay with what is beside them, but between wide chars it is known which side that is.
        (EndQuote, _) if is_wide(before) && is_east_asian(b) => true,
        (Quote | StartQuote | EndQuote, _) => false,
        (_, StartQuote) => is_east_asian(a) && is_wide(after),
        (_, Quote | EndQuote) | (Before, _) | (Dash, Dash) => false,
        (Letter | Close | Stop | Postfix | After, After | Hyphen) if all => b.is_ascii(),
        (_, After | Hyphen) => false,
        // At its start.
        (Hyphen, Letter) if a != '-' && b.is_ascii_digit() => true,
        (Hyphen, Letter) => before.is_some_and(|c| !matches!(class(c), Glue | Zero)),
        (Prefix, Letter) => all && a == '+',
        (Prefix, Wide) | (Wide, Postfix) => false,
        (Prefix | Postfix, Open | WideOpen) => all || !is_digit(after),
        (Close | Stop, Prefix | Postfix) if is_digit(before) && b > '\u{ff}' => {
            x == Close && !matches!(a, '}' | '\u{3001}' | '\u{3002}' | '\u{300d}' | '\u{ff09}')
        }
        (Letter, Letter | Open) | (Stop | Postfix, Letter) => all || a == '/',
        (Letter, Prefix) => all,
        (Letter, Postfix) => false,
        _ => true,
    }
}

/// What a line can do before a char.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    /// It is drawn with the char before it, and never apart from that.
    Inside,
    /// Only `overflow-wrap` can break here.
    Kept,
    Free,
}

/// The last chars of a text that goes on.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Reader {
    /// The last two without marks.
    before: Option<char>,
    a: Option<char>,
    last: Option<char>,
    /// How many regional indicators are at the end. Two are a flag.
    flags: usize,
}

impl Reader {
    /// Take the char `b`, which `after` follows. `how` is that of the element of the char before it.
    pub(crate) fn next(&mut self, b: char, after: Option<char>, how: WordBreak) -> Place {
        if b == ' ' {
            // One that stays, which the word ends with if lines end after it.
            *self = Reader::default();
            return Place::Inside;
        }
        let last = self.last.replace(b);
        let is_flag = |c: char| matches!(c, '\u{1f1e6}'..='\u{1f1ff}');
        let flags = std::mem::replace(&mut self.flags, 0);
        if is_flag(b) {
            self.flags = flags + 1;
        }
        let Some(a) = self.a else {
            self.a = Some(b);
            return Place::Kept;
        };
        let last = last.unwrap_or(a);
        let is_inside = last == '\u{200d}'
            || flags % 2 == 1 && is_flag(b)
            || class(b) == Mark
            || joins_jamo(last, b);
        if is_inside {
            return Place::Inside;
        }
        let is_free = may_break(self.before, a, b, after, how);
        (self.before, self.a) = (Some(a), Some(b));
        if is_free { Place::Free } else { Place::Kept }
    }
}

/// Whether the conjoining jamo `b` is of the syllable that `a` is in.
fn joins_jamo(a: char, b: char) -> bool {
    let is_l = matches!(a, '\u{1100}'..='\u{115f}' | '\u{a960}'..='\u{a97c}');
    let is_syllable = matches!(a, '\u{ac00}'..='\u{d7a3}');
    let has_final = is_syllable && (a as u32 - 0xac00) % 28 != 0;
    match b {
        '\u{1100}'..='\u{115f}' | '\u{a960}'..='\u{a97c}' | '\u{ac00}'..='\u{d7a3}' => is_l,
        '\u{1160}'..='\u{11a7}' | '\u{d7b0}'..='\u{d7c6}' => {
            is_l || is_syllable && !has_final || matches!(a, '\u{1160}'..='\u{11a7}')
        }
        '\u{11a8}'..='\u{11ff}' | '\u{d7cb}'..='\u{d7fb}' => {
            is_syllable || matches!(a, '\u{1160}'..='\u{11ff}')
        }
        _ => false,
    }
}

/// `may_break` of two ASCII chars, with `word-break: break-all` or without.
fn ascii(before: Option<char>, a: char, b: char, all: bool) -> bool {
    let closes = matches!(b, '!' | ')' | ',' | '.' | '/' | ':' | ';' | '?' | ']' | '}');
    let opens = matches!(b, '(' | '<' | '[' | '{');
    let quotes = matches!(b, '"' | '\'');
    match a {
        '-' if closes || b == '$' => false,
        '-' => all || !b.is_ascii_digit() || before.is_some_and(|c| c.is_ascii_alphanumeric()),
        '(' | '[' | '{' | '\'' => false,
        '?' => !closes && !quotes,
        '"' => opens,
        '$' => all && b == '%',
        '\\' => opens || all && b == '%',
        '!' | '%' if all => !closes && !quotes,
        ',' | '.' | ':' | ';' if all => !closes && !quotes && !matches!(b, '%' | '$' | '\\'),
        _ if all => !closes && !quotes && b != '%',
        '/' | '<' | '@' | '^' | '_' | '`' => false,
        _ => opens && a.is_ascii_punctuation(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `text` with a `¦` where lines can end, and a `~` where nothing can come between.
    fn cut(text: &str, how: WordBreak) -> String {
        let (mut reader, mut out) = (Reader::default(), String::new());
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            match reader.next(c, chars.peek().copied(), how) {
                Place::Free => out.push('¦'),
                Place::Inside => out.push('~'),
                Place::Kept => {}
            }
            out.push(c);
        }
        out
    }

    #[rustfmt::skip]
    #[test]
    fn lines_end_where_those_of_chrome_do() {
        let normal = [
            "well-¦known", "a-¦1", "1-¦2", "x-¦-¦y", "-¦-¦width", "-1", "100%-5", "가-1", "가-¦나",
            "a-)", "a-/b", "a/b;c(d)", "http://a.b/c?¦d=e", "a,b", "a!b", "a%b", "a?¦b", "a?!",
            "{a}¦[b]|c", "a>¦<b", "\"a\"¦(b)", "'a'(b)", "$1", "a@b", "a–¦b", "–b", "–¦1", "가–¦1",
            "a¦—¦b", "a¦——¦b", "a…¦b", "a\u{ad}¦b", "a\u{200b}¦b", "a\u{a0}b", "a-¦\u{a0}b",
            "a\u{2060}b", "a\u{2011}b", "a\u{3000}¦b", "2025¦년¦12¦월", "한¦a¦글¦b", "가.¦나",
            "가¦(나)¦다", "가)a", "가:¦나", "가/¦나", "가!a", "e.g.¦가", "가\"나\"다", "1,234¦원", "가¦1,234",
            "₩1,000¦원", "가¦₩1", "10%¦가", "10%¦₩", "10°¦가", "10°C", "(5)¦°", "0)₩", "a)¦₩", "1:₩",
            "가¦~¦나", "가¦·¦나", "가¦&¦나", "가¦→¦나", "a→b", "가¦=¦나", "ㄱ¦ㄴ¦ㅏ", "日¦本¦語、¦東¦京。々", "「가」¦나",
            "가¦「나」", "a¦「b", "あ¦っ¦ー", "가…¦나", "가％", "´가", "é/¦é", ".é", "é(a)é", "éa",
            "는¦“가¦나”¦라", "는“a”라", "a“가", "가’s", "€(1", "€¦(a", "€é", "+é", "가¦😀¦나", "a¦😀¦b", "¿é",
            "é\u{200b}¦\u{2060}", "1é", "é1", "é€", "é°", "—¦é", "é¦—", "‐é", "é‐¦é", "．¦가",
            "⟨é⟩¦é¦（가）", "⁅é⁆¦é", "éé¦가¦\u{2116}é",
        ];
        let all = [
            "a¦b", "a.¦b", "a¦1", "$a¦b", "a%¦%", "a%¦(", "!¦%", ",$", ";\\", "a;¦b", "a\"b",
            "'a¦b", "a¦(b", "a¦#¦b", "a¦-$", "a¦-¦1", "-¦-¦1", "é¦-", "가-", "é¦+", "+¦é", ",¦é",
            "é¦$", "가¦a", "1¦가", "–é", "–¦1", "a\u{a0}b", "가,¦나", "。¦-", "가“a”나", "1°¦a",
        ];
        let keep = [
            "가나", "가a1나", "가.¦나", "가¦(나)¦다", "가-¦나", "東京", "東京。々か", "가¦·¦나", "가¦😀¦나", "가¦→¦나",
            "é가", "가①나", "ー々", "가¦“나”¦다",
        ];
        let of = |how, texts: &[&str]| {
            for want in texts {
                assert_eq!(cut(&want.replace('¦', ""), how), *want);
            }
        };
        of(WordBreak::Normal, &normal);
        of(WordBreak::BreakAll, &all);
        of(WordBreak::KeepAll, &keep);
    }

    #[test]
    fn some_chars_are_not_cut_apart() {
        for want in [
            "e~\u{301}~\u{301}f",
            "\u{1112}~\u{1161}~\u{11ab}¦\u{1100}~\u{1161}¦가~\u{11a8}~\u{11a8}¦각¦\u{1161}",
            "\u{1100}~\u{1100}~가¦나",
            "👍~🏽¦👩~\u{200d}~👩¦☺~\u{fe0f}¦🇰~🇷¦🇰~🇷¦🇰",
            "a-~ b",
        ] {
            let text = want.replace(['¦', '~'], "");
            assert_eq!(cut(&text, WordBreak::Normal), want);
        }
    }

    #[test]
    fn the_classes_are_in_order() {
        assert!(CLASSES.iter().all(|r| r.0 <= r.1));
        assert!(CLASSES.windows(2).all(|r| r[0].1 < r[1].0));
        assert_eq!(['«', '\u{85}', '〉', '︵'].map(class), [StartQuote, Letter, Close, WideOpen]);
    }
}
