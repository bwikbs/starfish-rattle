// Ported from starfish-rs crates/net/src/encoding.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The text of pages and style sheets. Known are UTF-8, windows-1252 and UTF-16. Any other name is as none.

/// As in Chrome, a `<meta>` after the head counts only if it starts within these bytes.
const MAX_BODY_PRESCAN: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Encoding { Utf8, Windows1252, Utf16Le, Utf16Be }

use Encoding::{Utf8, Utf16Be, Utf16Le, Windows1252};

/// The text of a page. `is_file` is whether it is a local file, where Chrome sees by itself that a page is UTF-8.
pub(crate) fn decode_html(bytes: &[u8], content_type: Option<&str>, is_file: bool) -> String {
    let named = || content_type.and_then(charset_of_type).or_else(|| charset_of_meta(bytes));
    decode(bytes, named, if is_file && std::str::from_utf8(bytes).is_ok() { Utf8 } else { Windows1252 })
}

// shortcut: a sheet does not take the encoding of what names it; upgrade when pages that are not UTF-8 have such sheets.
pub(crate) fn decode_css(bytes: &[u8], content_type: Option<&str>) -> String {
    decode(bytes, || content_type.and_then(charset_of_type).or_else(|| charset_of_rule(bytes)), Utf8)
}

/// A byte order mark wins over what is `named`, and is no part of the text.
fn decode(bytes: &[u8], named: impl FnOnce() -> Option<Encoding>, fallback: Encoding) -> String {
    let (encoding, mark) = match bytes {
        [0xEF, 0xBB, 0xBF, ..] => (Utf8, 3),
        [0xFF, 0xFE, ..] => (Utf16Le, 2),
        [0xFE, 0xFF, ..] => (Utf16Be, 2),
        _ => (named().unwrap_or(fallback), 0),
    };
    let bytes = &bytes[mark..];
    match encoding {
        Utf8 => String::from_utf8_lossy(bytes).into_owned(),
        Windows1252 => bytes.iter().map(|b| windows_1252(*b)).collect(),
        Utf16Le => decode_utf16(bytes, u16::from_le_bytes),
        Utf16Be => decode_utf16(bytes, u16::from_be_bytes),
    }
}

fn windows_1252(byte: u8) -> char {
    /// 0x80 to 0x9F, from the index of the Encoding Standard. The five that stand for nothing stay controls.
    const C1: [char; 32] = [
        '\u{20AC}', '\u{81}', '\u{201A}', '\u{192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
        '\u{2C6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8D}', '\u{17D}', '\u{8F}',
        '\u{90}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
        '\u{2DC}', '\u{2122}', '\u{161}', '\u{203A}', '\u{153}', '\u{9D}', '\u{17E}', '\u{178}',
    ];
    match byte {
        0x80..=0x9F => C1[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

/// An odd byte at the end is dropped, as in Chrome.
fn decode_utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let units = bytes.chunks_exact(2).map(|pair: &[u8]| unit([pair[0], pair[1]]));
    char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
}

/// The names of the Encoding Standard.
fn encoding(name: &[u8]) -> Option<Encoding> {
    const NAMES: [(Encoding, &[&str]); 4] = [
        (Utf8, &["unicode-1-1-utf-8", "unicode11utf8", "unicode20utf8", "utf-8", "utf8", "x-unicode20utf8"]),
        (Windows1252, &[
            "ansi_x3.4-1968", "ascii", "cp1252", "cp819", "csisolatin1", "ibm819", "iso-8859-1", "iso-ir-100", "iso8859-1",
            "iso88591", "iso_8859-1", "iso_8859-1:1987", "l1", "latin1", "us-ascii", "windows-1252", "x-cp1252",
        ]),
        (Utf16Le, &["csunicode", "iso-10646-ucs-2", "ucs-2", "unicode", "unicodefeff", "utf-16", "utf-16le"]),
        (Utf16Be, &["unicodefffe", "utf-16be"]),
    ];
    let is_named = |names: &[&str]| names.iter().any(|known| known.as_bytes().eq_ignore_ascii_case(name));
    NAMES.iter().find(|(_, names)| is_named(names)).map(|(encoding, _)| *encoding)
}

/// The encoding that a file itself names. As the name could be read, it is not UTF-16.
fn encoding_inside(name: &[u8]) -> Option<Encoding> {
    encoding(name).map(|encoding| if matches!(encoding, Utf16Le | Utf16Be) { Utf8 } else { encoding })
}

/// The first `charset` of a `Content-Type` that is not empty, as in Chrome: a `"` counts only at the start of a value, which it
/// may leave open, and a comma ends a value without one.
fn charset_of_type(content_type: &str) -> Option<Encoding> {
    const SPACES: [char; 2] = [' ', '\t'];
    let mut rest = content_type.split_once(';')?.1;
    loop {
        let name_end = rest.find([';', '='])?;
        let is_charset = rest[..name_end].trim_start_matches(SPACES).eq_ignore_ascii_case("charset");
        let has_value = rest[name_end..].starts_with('=');
        rest = &rest[name_end + 1..];
        if !has_value {
            continue;
        }
        rest = rest.trim_start_matches(SPACES);
        let is_quoted = rest.starts_with('"');
        let mut value = String::new();
        if is_quoted {
            let mut chars = rest[1..].chars();
            while let Some(c) = chars.next().filter(|c| *c != '"') {
                value.push(if c == '\\' { chars.next().unwrap_or(c) } else { c });
            }
            rest = chars.as_str();
        } else {
            value.push_str(rest.split([';', ',']).next().unwrap_or(""));
        }
        if is_charset && (is_quoted || !value.is_empty()) {
            return encoding(value.trim_matches(SPACES).as_bytes());
        }
        rest = rest.split_once(';')?.1;
    }
}

/// `@charset "..";`, which has to be written like that, at the start of the sheet.
fn charset_of_rule(css: &[u8]) -> Option<Encoding> {
    let name = css.strip_prefix(b"@charset \"")?;
    let end = name.iter().position(|b| *b == b'"')?;
    if name.get(end + 1) != Some(&b';') {
        return None;
    }
    encoding_inside(&name[..end])
}

/// What the first `<meta>` with a known encoding names. The standard looks at the first 1,024 bytes. Chrome, as here, goes
/// on to the end of the head, and skips what is no markup in it.
// shortcut: character references in the attributes are not resolved, and a script ends at the first `</script`, also
// within `<!--<script>`; upgrade when a page has such a `<meta>`.
fn charset_of_meta(html: &[u8]) -> Option<Encoding> {
    let (mut at, mut in_head) = (0, true);
    loop {
        at = find(html, at, |b| b == b'<')?;
        if !in_head && at >= MAX_BODY_PRESCAN {
            return None;
        }
        let rest = &html[at..];
        let is_end = rest.get(1) == Some(&b'/');
        let name_at = at + 1 + usize::from(is_end);
        if rest.starts_with(b"<!--") {
            at = end_of_comment(html, at)?;
        } else if html.get(name_at).is_some_and(|b| b.is_ascii_alphabetic()) {
            at = find(html, name_at, |b| is_space(b) || b == b'/' || b == b'>')?;
            let name = &html[name_at..at];
            let is_one_of = |names: &[&str]| names.iter().any(|n| n.as_bytes().eq_ignore_ascii_case(name));
            let found = charset_of_attributes(html, &mut at);
            // A tag that does not end is none.
            html.get(at)?;
            if !is_end && is_one_of(&["meta"]) && found.is_some() {
                return found;
            }
            in_head &= is_one_of(&["script", "noscript", "style", "link", "meta", "object", "title", "base"])
                || !is_end && is_one_of(&["html", "head"]);
            if !is_end && is_one_of(&["plaintext"]) {
                return None;
            }
            if !is_end && is_one_of(&["title", "textarea", "style", "script", "xmp", "iframe", "noembed", "noframes"]) {
                at = end_tag(html, at, name)?;
            }
        } else if is_end || matches!(rest.get(1), Some(b'!' | b'?')) {
            at = find(html, at, |b| b == b'>')?;
        } else {
            at += 1;
        }
    }
}

/// Where the first byte from `from` on is for which `test` is true.
fn find(bytes: &[u8], from: usize, test: impl Fn(u8) -> bool) -> Option<usize> {
    bytes.get(from..)?.iter().position(|b| test(*b)).map(|n| from + n)
}

fn is_space(b: u8) -> bool {
    b.is_ascii_whitespace()
}

/// The `>` of the comment at `start`, which can be `<!-->`.
fn end_of_comment(html: &[u8], start: usize) -> Option<usize> {
    let mut at = start + 3;
    loop {
        at = find(html, at + 1, |b| b == b'>')?;
        let text = &html[start + 2..at];
        if text.ends_with(b"--") || text.len() >= 5 && text.ends_with(b"--!") {
            return Some(at);
        }
    }
}

/// The end tag from `from` on that ends the text of the element `name`.
fn end_tag(html: &[u8], from: usize, name: &[u8]) -> Option<usize> {
    let mut at = from;
    loop {
        at = find(html, at + 1, |b| b == b'<')?;
        let after = at + 2 + name.len();
        if html.get(at + 1) == Some(&b'/')
            && html.get(at + 2..after).is_some_and(|tag: &[u8]| tag.eq_ignore_ascii_case(name))
            && html.get(after).is_some_and(|b| is_space(*b) || matches!(b, b'/' | b'>'))
        {
            return Some(at);
        }
    }
}

/// What the attributes of a tag from `at` on would name if it is a `<meta>`. It moves `at` to the `>`, or to the end.
/// Of attributes with the same name the last one counts here, as in Chrome.
fn charset_of_attributes(html: &[u8], at: &mut usize) -> Option<Encoding> {
    let (mut charset, mut in_content, mut is_pragma) = (None, None, false);
    while let Some((name, value)) = attribute(html, at) {
        if name.eq_ignore_ascii_case(b"charset") {
            charset = Some(value);
        } else if name.eq_ignore_ascii_case(b"content") {
            in_content = charset_in_content(value);
        } else if name.eq_ignore_ascii_case(b"http-equiv") {
            is_pragma |= value.eq_ignore_ascii_case(b"content-type");
        }
    }
    let name = charset.or(in_content.filter(|_| is_pragma))?.trim_ascii();
    if name.eq_ignore_ascii_case(b"x-user-defined") { Some(Windows1252) } else { encoding_inside(name) }
}

/// The next attribute of a tag: its name and value. `None` at the end of the tag, where `at` stays, or of `html`.
fn attribute<'a>(html: &'a [u8], at: &mut usize) -> Option<(&'a [u8], &'a [u8])> {
    let end = html.len();
    let skip_spaces = |from: usize| find(html, from, |b| !is_space(b)).unwrap_or(end);
    let start = find(html, *at, |b| !is_space(b) && b != b'/').unwrap_or(end);
    *at = start;
    if matches!(html.get(start), None | Some(b'>')) {
        return None;
    }
    // A `=` in front is a part of the name.
    let name_end = find(html, start + 1, |b| is_space(b) || matches!(b, b'/' | b'>' | b'=')).unwrap_or(end);
    let name = &html[start..name_end];
    *at = skip_spaces(name_end);
    if html.get(*at) != Some(&b'=') {
        return Some((name, b""));
    }
    let start = skip_spaces(*at + 1);
    let value = match html.get(start) {
        Some(quote @ (b'"' | b'\'')) => {
            let value_end = find(html, start + 1, |b| b == *quote).unwrap_or(end);
            *at = value_end + 1;
            &html[start + 1..value_end]
        }
        _ => {
            *at = find(html, start, |b| is_space(b) || b == b'>').unwrap_or(end);
            &html[start..*at]
        }
    };
    Some((name, value))
}

/// The name after the first `charset=` in the `content` of a `<meta>`.
fn charset_in_content(content: &[u8]) -> Option<&[u8]> {
    const WORD: &[u8] = b"charset";
    let skip_spaces = |from: usize| find(content, from, |b| b > b' ');
    let mut at = 0;
    loop {
        at += content[at..].windows(WORD.len()).position(|w: &[u8]| w.eq_ignore_ascii_case(WORD))? + WORD.len();
        at = skip_spaces(at)?;
        if content[at] == b'=' {
            break;
        }
    }
    let value = &content[skip_spaces(at + 1)?..];
    match value[0] {
        quote @ (b'"' | b'\'') => value[1..].split(|b| *b == quote).next().filter(|name: &&[u8]| name.len() + 1 < value.len()),
        _ => value.split(|b| matches!(b, 0..=b' ' | b';' | b'"' | b'\'')).next(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KO: &str = "\u{ED55}\u{AE00}";

    /// What `decode_html` reads a page as. The bytes that tell it are at the end, and are no UTF-8.
    fn found(html: &[u8], content_type: Option<&str>) -> Encoding {
        let page = [html, b"\xC3\xA9\xE9"].concat();
        let text = decode_html(&page, content_type, true);
        if text.ends_with("\u{E9}\u{FFFD}") {
            Utf8
        } else if text.ends_with("\u{C3}\u{A9}\u{E9}") {
            Windows1252
        } else {
            panic!("{text}")
        }
    }

    fn found_in(html: &str) -> Encoding {
        found(html.as_bytes(), None)
    }

    fn utf_16(text: &str, bytes: fn(u16) -> [u8; 2]) -> Vec<u8> {
        text.encode_utf16().flat_map(bytes).collect()
    }

    // From starfish-rs crates/net/src/encoding.rs @ 8866dd1, with the encodings that are known here in place of those of
    // East Asia, and the text in place of the name of what was found.

    #[test]
    fn bom_wins_over_content_type_and_meta() {
        let page = "\u{FEFF}<meta charset=latin1>\u{E9}".as_bytes();
        assert_eq!(decode_html(page, Some("text/html; charset=iso-8859-1"), false), "<meta charset=latin1>\u{E9}");
        assert_eq!(decode_html(b"\xFF\xFEa\0", None, true), "a");
        // Not from there. Only one is taken away, and one that is cut is none.
        assert_eq!(decode_html(b"\xFE\xFF\0a\xFE\xFF", Some("text/html;charset=utf-8"), false), "a\u{FEFF}");
        assert_eq!(decode_html("\u{FEFF}\u{FEFF}a".as_bytes(), None, true), "\u{FEFF}a");
        assert_eq!(decode_html(b"\xEF\xBB<meta charset=latin1>", None, true), "\u{EF}\u{BB}<meta charset=latin1>");
        for mark in [&b"\xEF\xBB\xBF"[..], b"\xFF\xFE", b"\xFE\xFF", b""] {
            assert_eq!(decode_html(mark, None, true), "");
        }
    }

    #[test]
    fn content_type_charset_beats_meta() {
        let page = b"<meta charset=latin1>";
        assert_eq!(found(page, Some("text/html; charset=\"UTF-8\"")), Utf8);
        assert_eq!(found(page, Some("text/html;charset=utf-8")), Utf8);
        // An unknown name is ignored.
        assert_eq!(found(b"<meta charset=utf-8>", Some("text/html; charset=bogus")), Utf8);
        // Not from there.
        let text = utf_16(KO, u16::to_be_bytes);
        assert_eq!(decode_html(&text, Some("text/html;charset=utf-16be"), false), KO);
        assert_eq!(decode_html(&utf_16(KO, u16::to_le_bytes), Some("text/html;charset=utf-16"), false), KO);
    }

    #[test]
    fn meta_prescan() {
        for html in [
            "<!doctype html><META CharSet='UTF-8'>",
            "<meta/charset=utf8>",
            "<meta http-equiv=\"Content-Type\" content=\"text/html; charset=utf-8\">",
            "<meta content='charset=\"utf-8\"' http-equiv=content-type>",
            // Comments and the attributes of other tags hide look-alikes.
            "<!-- <meta charset=latin1> --><meta charset=utf-8>",
            "<!--><meta charset=utf-8>",
            // UTF-16 in a meta means UTF-8.
            "<meta charset=utf-16le>",
        ] {
            assert_eq!(found_in(html), Utf8, "{html}");
        }
        for html in [
            // `content` without the pragma does not count.
            "<meta content=\"text/html; charset=utf-8\">",
            "<p title='<meta charset=utf-8>'>",
        ] {
            assert_eq!(found_in(html), Windows1252, "{html}");
        }
        assert_eq!(decode_html(b"<meta charset=x-user-defined>\xC3\xA9", None, true), "<meta charset=x-user-defined>\u{C3}\u{A9}");
        // There, only the first 1,024 bytes are scanned. In Chrome, what cannot be in a head ends that.
        assert_eq!(found_in(&format!("{}<meta charset=utf-8>", " ".repeat(1024))), Utf8);
        assert_eq!(found_in(&format!("<p>{}<meta charset=utf-8>", " ".repeat(1021))), Windows1252);
    }

    #[test]
    fn fallback_windows_1252_or_utf8_for_local_files() {
        assert_eq!(decode_html(b"caf\xE9", Some("text/html"), false), "caf\u{E9}");
        assert_eq!(decode_html(b"caf\xE9", None, true), "caf\u{E9}");
        assert_eq!(decode_html("caf\u{E9}".as_bytes(), None, true), "caf\u{E9}");
        assert_eq!(decode_html("caf\u{E9}".as_bytes(), Some("text/html"), false), "caf\u{C3}\u{A9}");
    }

    #[test]
    fn subresource_order() {
        assert_eq!(decode_css(b"\xE9", None), "\u{FFFD}");
        assert_eq!(decode_css(b"@charset \"latin1\";\xE9", Some("text/css; charset=utf-8")), "@charset \"latin1\";\u{FFFD}");
        assert_eq!(decode_css(b"@charset \"latin1\";\xE9", Some("text/css; charset=x")), "@charset \"latin1\";\u{E9}");
        assert_eq!(decode_css(b"@charset \"latin1\";\xE9", None), "@charset \"latin1\";\u{E9}");
        assert_eq!(decode_css(b"\xEF\xBB\xBFx", Some("text/css; charset=latin1")), "x");
        assert_eq!(decode_css("\u{E9}".as_bytes(), Some("text/css;charset=bogus")), "\u{E9}");
        // Not from there.
        assert_eq!(decode_css("\u{FEFF}@charset \"latin1\";\u{E9}".as_bytes(), None), "@charset \"latin1\";\u{E9}");
        assert_eq!(decode_css(&utf_16("\u{FEFF}a{}", u16::to_le_bytes), None), "a{}");
        assert_eq!(decode_css(&utf_16("\u{FEFF}a{}", u16::to_be_bytes), None), "a{}");
    }

    // Not from there.

    #[test]
    fn all_of_windows_1252() {
        let bytes: Vec<u8> = (0..=255).collect();
        let text = decode_html(&bytes, Some("text/html;charset=ascii"), false);
        let own: Vec<(u8, char)> = bytes.iter().copied().zip(text.chars()).filter(|(b, c)| char::from(*b) != *c).collect();
        let expected = "\u{20AC}\u{201A}\u{192}\u{201E}\u{2026}\u{2020}\u{2021}\u{2C6}\u{2030}\u{160}\u{2039}\u{152}\u{17D}\u{2018}\u{2019}\u{201C}\u{201D}\u{2022}\u{2013}\u{2014}\u{2DC}\u{2122}\u{161}\u{203A}\u{153}\u{17E}\u{178}";
        assert_eq!(own.iter().map(|(_, c)| *c).collect::<String>(), expected);
        let same: Vec<u8> = (0x80..=0x9F).filter(|b| own.iter().all(|(o, _)| o != b)).collect();
        assert_eq!(same, [0x81, 0x8D, 0x8F, 0x90, 0x9D]);
    }

    /// Each as in Chrome, but that it drops a surrogate without its other half at the end of a page.
    #[test]
    fn broken_text() {
        let utf_8 = |bytes: &[u8]| decode_html(bytes, Some("text/html;charset=utf-8"), false).replace('\u{FFFD}', "?");
        for (bytes, text) in [
            (&b"a\xC3"[..], "a?"), (b"\xE2\x82b", "?b"), (b"\xF0\x9F\x98<b>", "?<b>"), (b"\xF0\x9F\xF0\x9F\x98\x80", "?\u{1F600}"),
            (b"\x80\x80", "??"), (b"\xC0\x80", "??"), (b"\xE0\x80\x80", "???"), (b"\xED\xA0\x80", "???"),
            (b"\xF4\x90\x80\x80", "????"), (b"\xF8\x88\x80\x80\x80", "?????"), (b"a\xFE\xFF", "a??"), (b"a\0b", "a\0b"),
        ] {
            assert_eq!(utf_8(bytes), text, "{bytes:?}");
        }
        for (units, text) in [
            (&[0x61, 0xD83D, 0xDE00][..], "a\u{1F600}"), (&[0xD800, 0x62], "?b"), (&[0xDC00, 0x62], "?b"),
            (&[0xD800, 0xD800, 0xDC00], "?\u{10000}"), (&[0x61, 0xD800], "a?"), (&[0, 0xFFFE], "\0\u{FFFE}"),
        ] {
            let le: Vec<u8> = units.iter().flat_map(|u: &u16| u.to_le_bytes()).collect();
            assert_eq!(decode_html(&[b"\xFF\xFE", &le[..]].concat(), None, true).replace('\u{FFFD}', "?"), text, "{units:?}");
            let be: Vec<u8> = units.iter().flat_map(|u: &u16| u.to_be_bytes()).collect();
            // An odd byte at the end is dropped.
            let page = [b"\xFE\xFF", &be[..], b"x"].concat();
            assert_eq!(decode_html(&page, None, true).replace('\u{FFFD}', "?"), text, "{units:?}");
        }
        assert_eq!(decode_html(b"\xFF\xFE\x0A", None, true), "");
        assert_eq!(decode_html(b"\xFF\xFEa\0\x0A", None, true), "a");
        assert_eq!(decode_css(b"a\0\x0A", Some("text/css;charset=utf-16le")), "a");
    }

    /// Each as in Chrome.
    #[test]
    fn how_a_meta_is_written() {
        for html in [
            "<meta\n charset\t=\n\"utf-8\" >", "<meta charset=' utf-8 '>", "<meta charset='utf-8'/>", "<meta charset='utf-8'x>", "<meta a='b'charset=utf-8>",
            "<meta a='>' charset=utf-8>", "<meta a=b/ '' = =x a==b charset=utf-8>", "<meta = charset=utf-8>", "<meta x/charset=utf-8>",
            "<meta charset=latin1 charset=utf-8>", "<meta charset=utf-8 http-equiv=content-type content='charset=latin1'>",
            "<meta charset=bogus><meta charset=utf-8>", "<meta charset=utf-8><meta charset=latin1>",
            "<meta http-equiv=x http-equiv=CONTENT-TYPE content='x' content='CHARSET=utf-8'>",
            "<META HTTP-EQUIV=content-type http-equiv=x CONTENT='charset charset = utf-8'>",
            "<meta http-equiv=content-type content=\"charset=' utf-8 'x\">",
            "<meta http-equiv=content-type content='xcharset=utf-8;x'>", "<meta http-equiv=content-type content='charset=utf-8 x'>",
            "<meta http-equiv=content-type content='charset=utf-8\"'>", "<meta http-equiv=content-type content='charset\u{1}=\u{b}utf-8\u{b}x'>",
        ] {
            assert_eq!(found_in(html), Utf8, "{html}");
        }
        for html in [
            "<meta charset=utf-8/>", "<meta charset='utf-8;'>", "<meta charset=>", "<meta charset>", "<meta charset", "<meta =charset=utf-8>",
            "<metacharset=utf-8>", "< meta charset=utf-8>", "</meta charset=utf-8>", "<meta name=charset content=utf-8>",
            "<meta charset='utf-8", "<meta charset='utf-8'", "<meta http-equiv=content-language content='charset=utf-8'>",
            "<meta charset='' http-equiv=content-type content='charset=utf-8'>",
            "<meta http-equiv=content-type content='charset=\"utf-8'>", "<meta http-equiv=content-type content='charset=utf-8,x'>",
            "<meta http-equiv=content-type content='charset=;charset=utf-8'>", "<meta http-equiv=content-type content='charset='>",
            "<meta http-equiv=content-type content='charset'>", "<meta http-equiv=content-type content='charset=utf-8' content='x'>", "<meta charset=euc-kr>",
        ] {
            assert_eq!(found_in(html), Windows1252, "{html}");
        }
    }

    /// Each as in Chrome.
    #[test]
    fn where_a_meta_counts() {
        const META: &str = "<meta charset=utf-8>";
        for before in [
            "<!--->", "<!-- --!>", "<!-- a -- b -->", "<!x '>'>", "<?x '>'>", "</ >", "</1>", "</>", "<>", "<1 ", "<<", "<x a='>'>", "<x/a='>'>",
            "</x a='>'>", "<a=\"'>", "<body>", "<svg>", "<noscript>", "<template>", "<title><!--</title>", "<TITLE>x</title\n>",
            "<script>'<b a='</script>", "<style></style>", "<title></titlex></title/>",
        ] {
            assert_eq!(found_in(&format!("{before}{META}")), Utf8, "{before}");
        }
        for before in [
            "<!--", "<!-- -- >", "<!--!>", "<!---!>", "<!-- > ", "<!-", "<!", "<?", "</", "<x ", "<x a='", "<x a=\"", "<x a=", "<title>", "<TITLE/>", "<textarea>", "<style>",
            "<script>", "<xmp>", "<iframe>", "<noembed>", "<noframes>", "<plaintext>", "<plaintext></plaintext>", "<title></titlex>", "<svg><title></svg>", "<title><_title>",
        ] {
            assert_eq!(found_in(&format!("{before}{META}")), Windows1252, "{before}");
        }
    }

    /// Each as in Chrome.
    #[test]
    fn how_far_a_meta_is_looked_for() {
        const META: &str = "<meta charset=utf-8>";
        let after = |before: &str, len: usize| found_in(&format!("{before}{}{META}", "x".repeat(len - before.len())));
        for head in ["", "<!doctype html><html><head>", "<title></title><script></script><object>", "<noscript><link><style></style></noscript>", "<meta name=x><base>"] {
            assert_eq!(after(head, 9000), Utf8, "{head}");
        }
        for body in ["<body>", "</head>", "</html>", "<p>", "</x>", "<title></title><template>"] {
            assert_eq!((after(body, 1023), after(body, 1024)), (Utf8, Windows1252), "{body}");
        }
        assert_eq!(found_in(&format!("<p><meta title='{}' charset=utf-8>", "x".repeat(2000))), Utf8);
        assert_eq!(found_in(&format!("<p><b title='{}'>{META}", "x".repeat(2000))), Windows1252);
    }

    /// Each as in Chrome, with a header of HTTP.
    #[test]
    fn charset_in_a_type() {
        for (parameters, expected) in [
            ("charset=latin1", Some(Windows1252)), (" CHARSET=ISO-8859-1 ", Some(Windows1252)), ("x=y;charset=\"latin1\" ;y", Some(Windows1252)),
            ("charset=;charset=latin1", Some(Windows1252)), (";charset=utf-16be", Some(Utf16Be)), ("charset=unicode", Some(Utf16Le)),
            ("charset=latin1;charset=utf-8", Some(Windows1252)), ("charset=bogus;charset=latin1", None), ("charset='latin1'", None),
            ("charset =latin1", None), ("xcharset=latin1", None), ("charset", None),
            ("charset= latin1", Some(Windows1252)), ("charset=\t\"\tlatin1 \"", Some(Windows1252)), ("charset=\"latin1", Some(Windows1252)),
            ("charset=\"latin1\" x", Some(Windows1252)), ("charset=latin1,", Some(Windows1252)), ("charset=latin1 , x", Some(Windows1252)),
            ("charset=\"\\latin1\"", Some(Windows1252)), ("charset=\"\\\\latin1\"", None), ("charset=\"latin1,\"", None), ("charset=\"latin1;x\"", None),
            ("charset=\"\";charset=latin1", None), ("charset= ;charset=latin1", Some(Windows1252)), ("charset;charset=latin1", Some(Windows1252)),
            ("x=\"a;charset=utf-8\"; charset=latin1", Some(Windows1252)), ("x=\"a\\\";charset=utf-8\";charset=latin1", Some(Windows1252)),
            ("x=\"; charset=latin1", None), ("x=y\";charset=latin1;z\"", Some(Windows1252)), ("\"x;charset=latin1\"", None), ("\"x;charset=latin1", Some(Windows1252)),
            ("charset=latin1\u{B}", None), ("charset=latin1\u{A0}", None),
        ] {
            assert_eq!(charset_of_type(&format!("text/css;{parameters}")), expected, "{parameters}");
        }
        assert_eq!(charset_of_type("charset=latin1"), None);
    }

    /// Each as in Chrome.
    #[test]
    fn charset_in_a_sheet() {
        for (css, expected) in [
            ("@charset \"latin1\";", Some(Windows1252)), ("@charset \"UTF-16BE\";", Some(Utf8)), ("@charset \"latin1\"; @charset \"utf-8\";", Some(Windows1252)),
            ("@charset \"euc-kr\";", None), ("@charset 'latin1';", None), ("@charset latin1;", None), ("@charset\"latin1\";", None),
            ("@charset  \"latin1\";", None), ("@CHARSET \"latin1\";", None), (" @charset \"latin1\";", None), ("@charset \"latin1\" ;", None),
            ("@charset \"latin1\"", None), ("@charset \"latin1", None), ("@charset \" latin1 \";", None), ("/**/@charset \"latin1\";", None),
        ] {
            assert_eq!(charset_of_rule(css.as_bytes()), expected, "{css}");
        }
    }

    /// Each takes one pass, so that a page of any size is read at once.
    #[test]
    fn large_and_unclosed() {
        for start in ["<!--", "<x a='", "<title>", "<", "<!---!>", "</", "<meta charset=", "<meta content='charset"] {
            let page = start.to_string() + &start.repeat(1_000_000 / start.len());
            assert_eq!(decode_html(page.as_bytes(), None, true), page, "{start}");
        }
    }
}
