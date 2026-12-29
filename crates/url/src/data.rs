// Ported from starfish-rs crates/net/src/data.rs @ a905b2d (MIT, Copyright (c) 2026 bwikbs).
//! The content of a `data:` URL, by the Fetch Standard.

use crate::unescape;

/// The media type and the bytes of what comes after `data:`.
pub fn decode_data(rest: &str) -> Option<(String, Vec<u8>)> {
    // As in Chrome.
    let (header, body) = rest.strip_prefix("//").unwrap_or(rest).split_once(',')?;
    let header = header.trim_matches(|c: char| c.is_ascii_whitespace());
    let body = unescape(body);
    match without_base64(header) {
        Some(kind) => Some((media_type(kind), decode_base64(&body)?)),
        None => Some((media_type(header), body)),
    }
}

/// What is before the `;base64` that `header` ends with.
fn without_base64(header: &str) -> Option<&str> {
    let start = header.len().checked_sub(6)?;
    let word = header.get(start..)?;
    let before = header[..start].trim_end_matches(' ').strip_suffix(';')?;
    word.eq_ignore_ascii_case("base64").then_some(before)
}

/// `text` with its parameters, if it is one.
fn media_type(text: &str) -> String {
    if text.starts_with(';') {
        return format!("text/plain{text}");
    }
    let is_token = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b));
    let kind = text.split(';').next().unwrap_or("").trim_end();
    match kind.split_once('/') {
        Some((main, sub)) if is_token(main) && is_token(sub) => text.to_string(),
        _ => "text/plain;charset=US-ASCII".to_string(),
    }
}

/// The forgiving decoder of the Infra Standard: white space and a missing `=` do not matter.
pub fn decode_base64(text: &[u8]) -> Option<Vec<u8>> {
    let mut digits: Vec<u8> = text.iter().copied().filter(|b| !b.is_ascii_whitespace()).collect();
    if digits.len().is_multiple_of(4) {
        for _ in 0..2 {
            if digits.last() == Some(&b'=') {
                digits.pop();
            }
        }
    }
    if digits.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(digits.len() / 4 * 3 + 2);
    for group in digits.chunks(4) {
        let mut bits = 0u32;
        for i in 0..4 {
            bits = bits << 6 | group.get(i).map_or(Some(0), |digit| value(*digit))?;
        }
        out.extend_from_slice(&bits.to_be_bytes()[1..group.len()]);
    }
    Some(out)
}

fn value(digit: u8) -> Option<u32> {
    Some(match digit {
        b'A'..=b'Z' => digit - b'A',
        b'a'..=b'z' => digit - b'a' + 26,
        b'0'..=b'9' => digit - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    } as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fetch(url: &str) -> Option<(String, Vec<u8>)> {
        match crate::Url::parse(url, None) {
            Some(crate::Url::Data(rest)) => decode_data(&rest),
            other => panic!("{url}: {other:?}"),
        }
    }

    fn found(kind: &str, bytes: &[u8]) -> Option<(String, Vec<u8>)> {
        Some((kind.to_string(), bytes.to_vec()))
    }

    const NO_TYPE: &str = "text/plain;charset=US-ASCII";

    // From starfish-rs crates/net/src/data.rs @ a905b2d. A missing type is the default one here.

    #[test]
    fn base64_png_round_trips() {
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0xFF, 0xFE, 0x00];
        assert_eq!(fetch("data:image/png;base64,iVBORw0KGgr//gA="), found("image/png", &png));
    }

    #[test]
    fn plain_text_css_percent_decoded() {
        assert_eq!(fetch("data:text/css,p%7Bcolor%3Ared%7D"), found("text/css", b"p{color:red}"));
    }

    #[test]
    fn base64_text_css() {
        assert_eq!(fetch("data:text/css;base64,cHtjb2xvcjpyZWR9"), found("text/css", b"p{color:red}"));
    }

    #[test]
    fn empty_media_type_default_none() {
        assert_eq!(fetch("data:,hello"), found(NO_TYPE, b"hello"));
    }

    #[test]
    fn empty_media_type_base64() {
        assert_eq!(fetch("data:;base64,SGk="), found(NO_TYPE, b"Hi"));
    }

    #[test]
    fn percent_space_decoded() {
        assert_eq!(fetch("data:,a%20b"), found(NO_TYPE, b"a b"));
    }

    #[test]
    fn plus_is_literal() {
        assert_eq!(fetch("data:,a+b"), found(NO_TYPE, b"a+b"));
    }

    #[test]
    fn base64_with_embedded_newlines_decodes() {
        assert_eq!(fetch("data:text/plain;base64,SGVsbG8s\nIFdv cmxk%0AIQ=="), found("text/plain", b"Hello, World!"));
    }

    #[test]
    fn base64_case_insensitive_flag() {
        assert_eq!(fetch("data:text/plain;BASE64,SGk="), found("text/plain", b"Hi"));
    }

    #[test]
    fn no_comma_is_bad_data_url() {
        assert_eq!(fetch("data:text/plain"), None);
        assert_eq!(fetch("data:text/plain#,a"), None);
    }

    #[test]
    fn bad_base64_is_bad_data_url() {
        assert_eq!(fetch("data:image/png;base64,@@@notb64@@@"), None);
    }

    // Not from there.

    #[test]
    fn the_header() {
        for (header, kind, bytes) in [
            ("text/css;charset=x;base64", "text/css;charset=x", &b"Hi"[..]),
            (" text/css ; base64 ", "text/css ", b"Hi"),
            ("base64", NO_TYPE, b"SGk="),
            ("text/css;base64;x", "text/css;base64;x", b"SGk="),
            ("text/css;xbase64", "text/css;xbase64", b"SGk="),
            (";charset=x", "text/plain;charset=x", b"SGk="),
            ("css", NO_TYPE, b"SGk="),
            ("/css", NO_TYPE, b"SGk="),
            ("text/", NO_TYPE, b"SGk="),
            ("te xt/css", NO_TYPE, b"SGk="),
            ("text/c%73s", "text/c%73s", b"SGk="),
            ("a\u{e9}base64", NO_TYPE, b"SGk="),
        ] {
            assert_eq!(decode_data(&format!("{header},SGk=")), found(kind, bytes), "{header}");
        }
        assert_eq!(decode_data("\u{e9}aaaaa,b"), found(NO_TYPE, b"b"));
        assert_eq!(decode_data("//text/css,a"), found("text/css", b"a"));
        assert_eq!(decode_data("/text/css,a"), found(NO_TYPE, b"a"));
        assert_eq!(decode_data(",a,b%zz%"), found(NO_TYPE, b"a,b%zz%"));
    }

    #[test]
    fn base64_is_forgiving() {
        for (text, expected) in [
            ("", Some(&b""[..])),
            ("SGk", Some(b"Hi")),
            ("SGk=", Some(b"Hi")),
            ("SA", Some(b"H")),
            ("SA==", Some(b"H")),
            // The bits that are left over do not matter.
            ("SH", Some(b"H")),
            (" S\tG\n\x0c\rk = ", Some(b"Hi")),
            ("++//", Some(b"\xfb\xef\xff")),
            ("azAZ09", Some(b"\x6b\x30\x19\xd3")),
            ("S", None),
            ("SGVsb", None),
            // A `=` too many or in the wrong place.
            ("SA=", None),
            ("SGk==", None),
            ("SGVs=", None),
            ("SA===", None),
            ("S===", None),
            ("=", None),
            ("SA==SA==", None),
            ("SG-_", None),
            ("SG\x0bk", None),
            ("SG\u{e9}", None),
        ] {
            assert_eq!(decode_base64(text.as_bytes()).as_deref(), expected, "{text:?}");
        }
        assert_eq!(fetch("data:;base64,%2B%2b//"), found(NO_TYPE, b"\xfb\xef\xff"));
    }
}
