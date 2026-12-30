//! What a server sent. Which odd forms are taken is as in Chrome, but for those in docs/PLAN-M3.md, 1.4.

use std::io::{BufRead, BufReader, Read};

/// The limit of the status line and the headers together, with those of the 1xx responses before them.
const MAX_HEAD: u64 = 64 * 1024;
/// The limit of the line with the size of a chunk.
const MAX_CHUNK_LINE: u64 = 1024;

#[derive(Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    /// Without other values that the server sent for it.
    pub content_type: Option<String>,
    /// The page that may use it, if it is one of another server: `Access-Control-Allow-Origin`.
    pub allow_origin: Option<String>,
    /// Where a redirect goes to. Such a response has no `body` here.
    pub location: Option<String>,
    pub body: Vec<u8>,
}

/// Why there is no response.
#[derive(Debug, PartialEq, Eq)]
pub struct Failed {
    /// For people.
    pub message: String,
    /// How many bytes of the body had come by then.
    pub received: u64,
}

impl From<String> for Failed {
    fn from(message: String) -> Failed {
        Failed { message, received: 0 }
    }
}

/// What a server sent. Pure, so that a test needs no socket.
pub fn read_response<R: Read>(from: &mut R, max_body: u64) -> Result<Response, Failed> {
    let mut from = BufReader::new(from);
    let mut left = MAX_HEAD;
    let head = loop {
        let head = read_head(&mut from, &mut left)?;
        if !(100..200).contains(&head.status) {
            break head;
        }
    };
    let is_chunked = head.can_be_chunked && head.list("transfer-encoding").iter().any(|v| v.eq_ignore_ascii_case("chunked"));
    let length = if is_chunked { None } else { head.length()? };
    let mut response = Response { status: head.status, content_type: head.content_type(), allow_origin: head.allow_origin(), location: head.location()?, body: Vec::new() };
    if response.location.is_some() || matches!(head.status, 204 | 205 | 304) {
        return Ok(response);
    }
    let codings = head.list("content-encoding");
    let is_known = |coding: &&str| ["gzip", "x-gzip", "deflate", "br", "zstd"].iter().any(|known| known.eq_ignore_ascii_case(coding));
    if !codings.is_empty() && codings.iter().all(is_known) {
        return Err("it is compressed, which was not asked for".to_string().into());
    }
    let body = &mut response.body;
    let result = match length {
        _ if is_chunked => read_chunks(&mut from, max_body, body),
        Some(length) => read_part(&mut from, length, max_body, body),
        None => read_rest(&mut from, max_body, body),
    };
    match result {
        Ok(()) => Ok(response),
        Err(message) => Err(Failed { message, received: response.body.len() as u64 }),
    }
}

const TOO_LARGE: &str = "it is too large";
const CUT: &str = "the server ended the connection too early";

pub(crate) fn message(e: std::io::Error) -> String {
    match e.kind() {
        // What a socket says depends on the system.
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => "the server took too long".to_string(),
        _ => e.to_string(),
    }
}

struct Head {
    status: u16,
    /// HTTP/1.0 has no chunks.
    can_be_chunked: bool,
    /// The names in lowercase. Each byte of a value is a char.
    headers: Vec<(String, String)>,
}

/// The status line and the headers, up to the empty line. `left` is what is left of `MAX_HEAD`.
fn read_head<R: BufRead>(from: &mut R, left: &mut u64) -> Result<Head, String> {
    let line = read_line(from, left)?;
    if !line.get(..4).is_some_and(|name| name.eq_ignore_ascii_case("http")) {
        return Err("the server does not speak HTTP/1".to_string());
    }
    let can_be_chunked = match line.as_bytes().get(4..8) {
        Some([b'/', major @ b'0'..=b'9', b'.', minor @ b'0'..=b'9']) => (*major, *minor) >= (b'1', b'1'),
        _ => false,
    };
    let code = line.split_once(' ').map_or("", |(_, code)| code.trim_start_matches(' '));
    let code = &code[..code.find(|c: char| !c.is_ascii_digit()).unwrap_or(code.len())];
    // Chrome takes a missing one for 200, too.
    let status = if code.is_empty() { 200 } else { code.parse().map_err(|_| "its status is no number that can be".to_string())? };

    let mut headers: Vec<(String, String)> = Vec::new();
    loop {
        let line = read_line(from, left)?;
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            return Ok(Head { status, can_be_chunked, headers });
        }
        if line.starts_with(SPACES) {
            // It goes on from the line before it.
            if let Some((_, value)) = headers.last_mut() {
                value.push(' ');
                value.push_str(line.trim_matches(SPACES));
            }
        } else if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim_end_matches(SPACES).to_ascii_lowercase(), value.trim_matches(SPACES).to_string()));
        }
    }
}

const SPACES: [char; 2] = [' ', '\t'];

/// Without its end, which can be a LF alone. Each byte is a char.
fn read_line<R: BufRead>(from: &mut R, left: &mut u64) -> Result<String, String> {
    let mut line = Vec::new();
    from.take(*left).read_until(b'\n', &mut line).map_err(message)?;
    *left -= line.len() as u64;
    if line.last() != Some(&b'\n') {
        return Err(if *left == 0 { "its headers are too long" } else { CUT }.to_string());
    }
    if line.contains(&0) {
        return Err("it has a NUL in its headers".to_string());
    }
    let line: String = line.iter().map(|b| char::from(*b)).collect();
    let line = line.trim_end_matches('\n');
    Ok(line.strip_suffix('\r').unwrap_or(line).to_string())
}

impl Head {
    fn values(&self, name: &str) -> Vec<&str> {
        self.headers.iter().filter(|(n, _)| n == name).map(|(_, value)| value.as_str()).collect()
    }

    /// The values of all headers with this name, also those with a comma between them.
    fn list(&self, name: &str) -> Vec<&str> {
        self.values(name).into_iter().flat_map(split_list).collect()
    }

    /// How long the body is, if one is told that can be. Two that differ are an error: it can be an attack on a program
    /// between here and the server, which takes the other one.
    fn length(&self) -> Result<Option<u64>, String> {
        let lengths = self.list("content-length");
        if lengths.iter().any(|length| *length != lengths[0]) {
            return Err("it has two lengths".to_string());
        }
        let digits = lengths.first().filter(|length| length.bytes().all(|b| b.is_ascii_digit()));
        Ok(digits.and_then(|digits| digits.parse().ok()).filter(|length| *length <= i64::MAX as u64))
    }

    /// The last type that is one. It keeps the parameters of the same type before it if it has none.
    fn content_type(&self) -> Option<String> {
        let essence = |value: &str| value.split([' ', '\t', ';', '(']).next().unwrap_or("").to_ascii_lowercase();
        let mut found: Option<&str> = None;
        for value in self.list("content-type") {
            let name = essence(value);
            let adds_nothing = !value.contains(';') && found.is_some_and(|found| essence(found) == name);
            if name.contains('/') && name != "*/*" && !adds_nothing {
                found = Some(value);
            }
        }
        found.map(str::to_string)
    }

    /// Several are as none, as in Chrome.
    fn allow_origin(&self) -> Option<String> {
        let values = self.values("access-control-allow-origin");
        if let [value] = values[..] { Some(value.to_string()) } else { None }
    }

    fn location(&self) -> Result<Option<String>, String> {
        let places = self.values("location");
        if !matches!(self.status, 301 | 302 | 303 | 307 | 308) {
            return Ok(None);
        }
        if places.iter().any(|place| *place != places[0]) {
            return Err("it redirects to two places".to_string());
        }
        let escaped = |place: &&str| place.chars().map(|c| if c.is_ascii() { c.to_string() } else { format!("%{:02X}", c as u32) }).collect();
        Ok(places.first().filter(|place| !place.is_empty()).map(escaped))
    }
}

/// A comma in quotes, which can stay open, ends no value.
fn split_list(text: &str) -> Vec<&str> {
    let (mut values, mut start) = (Vec::new(), 0);
    let (mut is_quoted, mut is_escaped) = (false, false);
    for (at, c) in text.char_indices() {
        match c {
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = is_quoted,
            '"' => is_quoted = !is_quoted,
            ',' if !is_quoted => {
                values.push(text[start..at].trim_matches(SPACES));
                start = at + 1;
            }
            _ => {}
        }
    }
    values.push(text[start..].trim_matches(SPACES));
    values
}

/// Up to the end of the connection.
fn read_rest<R: BufRead>(from: &mut R, max: u64, body: &mut Vec<u8>) -> Result<(), String> {
    from.take(max.saturating_add(1)).read_to_end(body).map_err(message)?;
    if body.len() as u64 > max { Err(TOO_LARGE.to_string()) } else { Ok(()) }
}

/// Adds `length` bytes to `body`, which may become `max` long. The server's word for it takes no memory.
fn read_part<R: BufRead>(from: &mut R, length: u64, max: u64, body: &mut Vec<u8>) -> Result<(), String> {
    if length > max.saturating_sub(body.len() as u64) {
        return Err(TOO_LARGE.to_string());
    }
    let read = from.take(length).read_to_end(body).map_err(message)?;
    if (read as u64) < length { Err(CUT.to_string()) } else { Ok(()) }
}

/// What comes after the last chunk is not read.
fn read_chunks<R: BufRead>(from: &mut R, max: u64, body: &mut Vec<u8>) -> Result<(), String> {
    let wrong = || "it has a chunk without a size that can be".to_string();
    loop {
        let line = read_line(from, &mut { MAX_CHUNK_LINE })?;
        let digits = line.split(';').next().unwrap_or("").trim_end_matches(' ');
        // `from_str_radix` takes a sign, too.
        if !(1..=16).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(wrong());
        }
        let length = u64::from_str_radix(digits, 16).map_err(|_| wrong())?;
        if length == 0 {
            return Ok(());
        }
        read_part(from, length, max, body)?;
        if !read_line(from, &mut { MAX_CHUNK_LINE })?.is_empty() {
            return Err("it has a chunk that is longer than its size".to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX: u64 = 1000;

    fn read(text: &str) -> Result<Response, String> {
        // Each char is a byte.
        let bytes: Vec<u8> = text.chars().map(|c| c as u8).collect();
        read_response(&mut &bytes[..], MAX).map_err(|failed| failed.message)
    }

    fn failure(mut from: impl Read) -> Failed {
        read_response(&mut from, MAX).unwrap_err()
    }

    /// The body of a response with these headers.
    fn body(headers: &str, sent: &str) -> Result<String, String> {
        read(&format!("HTTP/1.1 200 OK\r\n{headers}\r\n{sent}")).map(|r| String::from_utf8_lossy(&r.body).into_owned())
    }

    fn is(text: &str) -> Result<String, String> {
        Ok(text.to_string())
    }

    /// Each as in Chrome.
    #[test]
    fn status_lines() {
        for (line, status) in [
            ("HTTP/1.1 200 OK", 200), ("HTTP/1.0 404 Not Found", 404), ("HTTP/1.1 500", 500), ("http/1.1  201 x", 201),
            ("HTTP/1.1 200OK", 200), ("HTTP/1.1 OK", 200), ("HTTP/1.1", 200), ("HTTP/1.1 -404", 200), ("HTTP/1.1 0200", 200),
            ("HTTP/1.1 2000", 2000), ("HTTP/2.0 200 \u{E9}\u{1}", 200), ("HTTP 200", 200),
        ] {
            let response = read(&format!("{line}\r\n\r\nx"));
            assert_eq!(response.map(|r| (r.status, r.body)), Ok((status, b"x".to_vec())), "{line}");
        }
        for line in ["", "x", "ICY 200 OK", "<p>HTTP/1.1 200 OK", "HTT", "HTTP/1.1 65536 x", "HTTP/1.1 99999999999999999999 x"] {
            assert!(read(&format!("{line}\r\n\r\nx")).is_err(), "{line}");
        }
        assert!(read("").is_err());
        // Bytes that are no text do not come between the letters of the name.
        assert!(read("HT\u{E9}\u{E9} 200 OK\r\n\r\n").is_err());
    }

    /// Each as in Chrome, but that a head without an end is none.
    #[test]
    fn headers() {
        for headers in [
            "Content-Length: 1\r\n", "CONTENT-LENGTH:1\r\n", "content-length: \t 1 \t\r\n", "Content-Length : 1\r\n", "Content-Length\t: 1\r\n",
            "Content-Length: 1\n", "Content-Length: 1\r\r\n", "Content-Length:\r\n 1\r\n", "X: y\r\n \r\nContent-Length: 1\r\n",
            " X: y\r\nContent-Length: 1\r\n", "nonsense\r\n: x\r\nContent-Length: 1\r\n", "X\u{80}: \u{E9}\u{1}\r\nContent-Length: 1\r\n",
        ] {
            assert_eq!(body(headers, "abc"), is("a"), "{headers:?}");
        }
        for headers in [" Content-Length: 1\r\n", "X: y\r\n Content-Length: 1\r\n", ":Content-Length: 1\r\n", "Content-Length: 1\r\n 0\r\n", "XContent-Length: 1\r\n"] {
            assert_eq!(body(headers, "abc"), is("abc"), "{headers:?}");
        }
        assert_eq!(read("HTTP/1.1 200 OK\nContent-Length: 1\n\nabc").unwrap().body, b"a");
        for text in ["HTTP/1.1 200 OK", "HTTP/1.1 200 OK\r\n", "HTTP/1.1 200 OK\r\nX: y\r\n", "HTTP/1.1 200 OK\r\nX: y"] {
            assert_eq!(read(text), Err(CUT.to_string()), "{text:?}");
        }
        for headers in ["X: a\0b\r\n", "Content-Len\0gth: 1\r\n"] {
            assert!(body(headers, "abc").is_err(), "{headers:?}");
        }
    }

    #[test]
    fn the_head_has_a_limit() {
        let with = |n: usize| read(&format!("HTTP/1.1 100 C\r\n\r\nHTTP/1.1 200 OK\r\nX: {}\r\n\r\nabc", "y".repeat(n)));
        let others = "HTTP/1.1 100 C\r\n\r\nHTTP/1.1 200 OK\r\nX: \r\n\r\n".len();
        assert_eq!(with(MAX_HEAD as usize - others).unwrap().body, b"abc");
        assert_eq!(with(MAX_HEAD as usize - others + 1), Err("its headers are too long".to_string()));
        // These would go on forever.
        for part in ["y", "X: y\r\n", " y\r\n", "\u{E9}"] {
            let endless = std::io::Read::chain(&b"HTTP/1.1 200 OK\r\n"[..], Endless(part.as_bytes().to_vec(), 0));
            assert_eq!(failure(endless).message, "its headers are too long", "{part}");
        }
        assert_eq!(failure(Endless(b"HTTP/1.1 100 C\r\n\r\n".to_vec(), 0)).message, "its headers are too long");
    }

    /// Its text again and again.
    struct Endless(Vec<u8>, usize);

    impl Read for Endless {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            for b in buffer.iter_mut() {
                *b = self.0[self.1 % self.0.len()];
                self.1 += 1;
            }
            Ok(buffer.len())
        }
    }

    #[test]
    fn a_1xx_response_comes_before_the_real_one() {
        let ok = "HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\nabc";
        for first in ["HTTP/1.1 100 Continue\r\n\r\n", "HTTP/1.1 103 E\r\nContent-Length: 9\r\n\r\nHTTP/1.1 199 x\r\n\r\n", "HTTP/1.1 101 S\r\n\r\n"] {
            assert_eq!(read(&format!("{first}{ok}")).map(|r| (r.status, r.body)), Ok((200, b"a".to_vec())), "{first}");
        }
        assert!(read("HTTP/1.1 100 Continue\r\n\r\n").is_err());
        assert!(read("HTTP/1.1 100 Continue\r\n\r\nabc\r\n").is_err());
    }

    /// Each as in Chrome.
    #[test]
    fn lengths() {
        for (length, expected) in [
            ("0", ""), ("2", "ab"), ("0002", "ab"), ("2,2", "ab"), ("2, 2", "ab"), ("3", "abc"),
            // What is no length is as none, and the end of the connection is the end.
            ("", "abc"), ("-1", "abc"), ("+1", "abc"), ("1x", "abc"), ("0x1", "abc"), ("1.0", "abc"), ("1 2", "abc"), ("\"1\"", "abc"),
            ("9223372036854775808", "abc"), ("18446744073709551615", "abc"), ("18446744073709551616", "abc"),
        ] {
            assert_eq!(body(&format!("Content-Length: {length}\r\n"), "abc"), is(expected), "{length}");
        }
        for length in ["1,2", "1,", ",1", "1\r\nContent-Length: 2", "1\r\nContent-Length: 01", "x\r\nContent-Length: 1", "1\r\nContent-Length:"] {
            assert_eq!(body(&format!("Content-Length: {length}\r\n"), "abc"), Err("it has two lengths".to_string()), "{length}");
        }
        assert_eq!(body("Content-Length: 2\r\nContent-Length: 2\r\n", "abc"), is("ab"));
        assert_eq!(body("Content-Length: 4\r\n", "abc"), Err(CUT.to_string()));
        for length in ["1001", "9223372036854775807"] {
            assert_eq!(body(&format!("Content-Length: {length}\r\n"), "abc"), Err(TOO_LARGE.to_string()));
        }
        assert_eq!(body("", ""), is(""));
    }

    #[test]
    fn the_body_has_a_limit() {
        let (fits, large) = ("a".repeat(1000), "a".repeat(1001));
        for headers in ["", "Content-Length: 1000\r\n"] {
            assert_eq!(body(headers, &fits), is(&fits));
        }
        assert_eq!(body("", &large), Err(TOO_LARGE.to_string()));
        assert_eq!(body(CHUNKED, &format!("3e8\r\n{fits}\r\n0\r\n\r\n")), is(&fits));
        assert_eq!(body(CHUNKED, &format!("3e8\r\n{fits}\r\n1\r\na\r\n0\r\n\r\n")), Err(TOO_LARGE.to_string()));
        // The last byte of `u64` is no reason to add one to it.
        assert_eq!(read_response(&mut &b"HTTP/1.1 200 OK\r\n\r\nabc"[..], u64::MAX).unwrap().body, b"abc");
        for headers in ["", "Transfer-Encoding: chunked\r\n"] {
            let head = format!("HTTP/1.1 200 OK\r\n{headers}\r\n");
            let endless = std::io::Read::chain(head.as_bytes(), Endless(b"1\r\na\r\n".to_vec(), 0));
            assert_eq!(failure(endless).message, TOO_LARGE, "{headers}");
        }
    }

    const CHUNKED: &str = "Transfer-Encoding: chunked\r\n";

    /// Each as in Chrome, but that it does not take what has no empty line at its end, nor two of 17 and more digits.
    #[test]
    fn chunks() {
        for sent in [
            "3\r\nabc\r\n0\r\n\r\n", "1\r\na\r\n2\r\nbc\r\n0\r\n\r\n", "3\nabc\n0\n\n", "3;x=y\r\nabc\r\n0;z\r\n\r\n", "3 \r\nabc\r\n0  \r\n\r\n",
            "3 ;x\r\nabc\r\n0\r\n\r\n", "0000000000000003\r\nabc\r\n000\r\n\r\n", "3\r\nabc\r\n0\r\nX: y\r\n\r\n", "3\r\nabc\r\n0\r\n\r\nabc", "3\r\nabc\r\n0\r\n",
        ] {
            assert_eq!(body(CHUNKED, sent), is("abc"), "{sent:?}");
        }
        assert_eq!(body(CHUNKED, "a\r\n0123456789\r\nA\r\n0123456789\r\n0\r\n\r\n"), is("01234567890123456789"));
        for sent in [
            "", "3", "3\r\n", "3\r\nab", "3\r\nabc", "3\r\nabc\r\n", "3\r\nabc\r\n0", "abc", "\r\nabc\r\n0\r\n", ";\r\nabc\r\n0\r\n", "+3\r\nabc\r\n0\r\n",
            "-3\r\nabc\r\n0\r\n", "0x3\r\nabc\r\n0\r\n", " 3\r\nabc\r\n0\r\n", "3\t\r\nabc\r\n0\r\n", "3 x\r\nabc\r\n0\r\n", "3\r\nabc0\r\n", "3\r\nabcd\r\n0\r\n",
            "3\r\nabc\r\n\r\n0\r\n", "3\r\r\nabc\r\n0\r\n\r\n", "3\r\nabc\r\r\n0\r\n\r\n", "3\r\nabc\r\n0\r\r\n\r\n", "\u{B3}\r\nabc\r\n0\r\n", "00000000000000003\r\nabc\r\n0\r\n",
        ] {
            assert!(body(CHUNKED, sent).is_err(), "{sent:?}");
        }
        for size in ["ffffffffffffffff", "7fffffffffffffff", "3e9"] {
            assert_eq!(body(CHUNKED, &format!("{size}\r\nabc")), Err(TOO_LARGE.to_string()), "{size}");
            assert_eq!(body(CHUNKED, &format!("1\r\na\r\n{size}\r\nabc")), Err(TOO_LARGE.to_string()), "{size}");
        }
        for size in ["10000000000000000", "ffffffffffffffffff"] {
            assert!(body(CHUNKED, &format!("{size}\r\nabc")).is_err(), "{size}");
        }
        let extended = |n: usize| body(CHUNKED, &format!("3;{}\r\nabc\r\n0\r\n\r\n", "x".repeat(n)));
        assert_eq!(extended(1020), is("abc"));
        assert_eq!(extended(1021), Err("its headers are too long".to_string()));
    }

    /// Each as in Chrome.
    #[test]
    fn which_transfer_encoding_is_chunked() {
        let sent = "1\r\na\r\n0\r\n\r\n";
        for value in ["Chunked", "gzip, chunked", "chunked, identity", "gzip\r\nTransfer-Encoding: chunked", "chunked\r\nContent-Length: 2", "chunked\r\nContent-Length: 1,2"] {
            assert_eq!(body(&format!("Transfer-Encoding: {value}\r\n"), sent), is("a"), "{value}");
        }
        for value in ["identity", "gzip", "", "xchunked", "chunked;q=1", "\"chunked\""] {
            assert_eq!(body(&format!("Transfer-Encoding: {value}\r\n"), sent), is(sent), "{value}");
        }
        for (version, expected) in [("1.1", "a"), ("1.2", "a"), ("2.0", "a"), ("1.0", sent), ("0.9", sent), ("2", sent), ("x.y", sent)] {
            let response = read(&format!("HTTP/{version} 200 OK\r\n{CHUNKED}\r\n{sent}")).unwrap();
            assert_eq!(response.body, expected.as_bytes(), "{version}");
        }
    }

    #[test]
    fn responses_without_a_body() {
        for status in [204, 205, 304] {
            assert_eq!(read(&format!("HTTP/1.1 {status} x\r\nContent-Length: 9\r\n\r\nabc")).map(|r| r.body), Ok(vec![]), "{status}");
        }
    }

    /// Each as in Chrome, which can also read those that are compressed.
    #[test]
    fn compressed_bodies_are_errors() {
        for coding in ["gzip", "X-GZIP", "deflate", "br", "zstd", "gzip, br", "gzip\r\nContent-Encoding: gzip"] {
            assert!(body(&format!("Content-Encoding: {coding}\r\n"), "abc").is_err(), "{coding}");
        }
        for coding in ["", "identity", "compress", "bogus", "gzip, identity", "identity, gzip"] {
            assert_eq!(body(&format!("Content-Encoding: {coding}\r\n"), "abc"), is("abc"), "{coding}");
        }
    }

    /// Each as in Chrome.
    #[test]
    fn content_types() {
        for (value, expected) in [
            ("text/css", Some("text/css")), ("text/css; charset=utf-8 ", Some("text/css; charset=utf-8")), ("Text/CSS x", Some("Text/CSS x")),
            ("", None), ("css", None), ("*/*", None), (";charset=utf-8", None), ("text /css", None), ("text/css,", Some("text/css")), (",text/css", Some("text/css")),
            ("a/b, c/d", Some("c/d")), ("a/b\r\nContent-Type: c/d", Some("c/d")), ("a/b\r\nContent-Type:", Some("a/b")),
            ("a/b;x=\"y,c/d\"", Some("a/b;x=\"y,c/d\"")), ("a/b;x=\"y,c/d", Some("a/b;x=\"y,c/d")), ("a/b;x=\"\\\",c/d\"", Some("a/b;x=\"\\\",c/d\"")),
            ("a/b;x=\\\"y,c/d\"", Some("a/b;x=\\\"y,c/d\"")),
            // The same type again only adds to it.
            ("a/b;charset=x, A/b", Some("a/b;charset=x")), ("a/b, a/b;charset=x", Some("a/b;charset=x")),
            ("a/b;charset=x, a/b;charset=y", Some("a/b;charset=y")), ("a/b;charset=x, c/d, a/b", Some("a/b")), ("c/d;charset=x, a/b", Some("a/b")),
        ] {
            let response = read(&format!("HTTP/1.1 200 OK\r\nContent-Type: {value}\r\n\r\n")).unwrap();
            assert_eq!(response.content_type.as_deref(), expected, "{value}");
        }
        assert_eq!(read("HTTP/1.1 200 OK\r\n\r\n").unwrap().content_type, None);
    }

    /// Each as in Chrome.
    #[test]
    fn who_may_use_it() {
        let read = |more: &str| read(&format!("HTTP/1.1 200 x\r\n{more}\r\nabc")).unwrap().allow_origin;
        assert_eq!(read(""), None);
        assert_eq!(read("access-control-ALLOW-origin:  * \r\n").as_deref(), Some("*"));
        assert_eq!(read("Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Origin: *\r\n"), None);
    }

    #[test]
    fn locations() {
        let at = |status: u32, more: &str| read(&format!("HTTP/1.1 {status} x\r\n{more}\r\nabc")).map(|r| (r.location, r.body));
        let (to, stays) = (Ok((Some("/a?b".to_string()), vec![])), Ok((None, b"abc".to_vec())));
        for status in [301, 302, 303, 307, 308] {
            assert_eq!(at(status, "Location: /a?b\r\n"), to, "{status}");
        }
        for status in [200, 201, 300, 305, 306, 309, 404] {
            assert_eq!(at(status, "Location: /a?b\r\nLocation: /c\r\n"), stays, "{status}");
        }
        assert_eq!(at(302, ""), stays);
        assert_eq!(at(302, "Location: \r\n"), stays);
        assert_eq!(at(302, "Location: /a?b\r\nLocation: /a?b\r\n"), to);
        assert!(at(302, "Location: /a?b\r\nLocation: /c\r\n").is_err());
        assert!(at(302, "Location: /a?b\r\nContent-Length: 1,2\r\n").is_err());
        // Its body is nothing to wait for or to fail on.
        for more in ["Content-Length: 99\r\n", CHUNKED, "Content-Encoding: gzip\r\n"] {
            assert_eq!(at(302, &format!("Location: /a?b\r\n{more}")), to, "{more}");
        }
        assert_eq!(at(302, "Location: /\u{C3}\u{A9}, b\r\n").unwrap().0.as_deref(), Some("/%C3%A9, b"));
    }

    /// PLAN-M3, promise 7: the end of the time is not the end of the body.
    #[test]
    fn an_error_is_not_the_end() {
        struct Late;
        impl Read for Late {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::TimedOut.into())
            }
        }
        for sent in ["", "HTTP/1.1 200 OK\r\n", "HTTP/1.1 200 OK\r\n\r\nabc", "HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nabc", "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc"] {
            let received = if sent.ends_with("abc") { 3 } else { 0 };
            let expected = Failed { message: "the server took too long".to_string(), received };
            assert_eq!(failure(std::io::Read::chain(sent.as_bytes(), Late)), expected, "{sent:?}");
        }
    }

    #[test]
    fn what_came_of_a_body_that_fails() {
        for (sent, received) in [
            ("Content-Length: 4\r\n\r\nabc", 3), ("Content-Length: 1001\r\n\r\nabc", 0), ("Content-Encoding: gzip\r\n\r\nabc", 0),
            ("Transfer-Encoding: chunked\r\n\r\n1\r\na\r\n5\r\nbc", 3), ("Transfer-Encoding: chunked\r\n\r\n1\r\na\r\nx", 1),
        ] {
            assert_eq!(failure(format!("HTTP/1.1 200 OK\r\n{sent}").as_bytes()).received, received, "{sent}");
        }
        // One more than fits tells that it is too large.
        assert_eq!(failure(std::io::Read::chain(&b"HTTP/1.1 200 OK\r\n\r\n"[..], Endless(b"a".to_vec(), 0))).received, MAX + 1);
    }
}
