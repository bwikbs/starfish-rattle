//! Addresses by the URL Standard, as far as something can be loaded from them, and the content of `data:` ones. Where
//! Chrome differs from the standard, it is as in Chrome. Pure functions: no file is touched and no name is looked up.

mod data;

use std::ffi::OsStr;
use std::fmt;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

pub use data::{decode_base64, decode_data};

/// An address that something can be loaded from. The rest, such as `https:`, is not a `Url`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Url {
    /// The escaped path, from its `/` on.
    File(String),
    /// `target` is the escaped path and query, from its `/` on.
    Http { host: String, port: u16, target: String },
    /// What comes after `data:`.
    Data(String),
}

impl Url {
    /// Without its fragment. `None` for what is not valid or cannot be loaded.
    pub fn parse(text: &str, base: Option<&Url>) -> Option<Url> {
        let text = text.trim_matches(|c: char| c <= ' ');
        let (text, has_fragment) = text.split_once('#').map_or((text, false), |(text, _)| (text, true));
        let clean = without_newlines(text);
        let (scheme, rest) = split_scheme(&clean);
        match (scheme.as_deref(), base) {
            // Chrome keeps the tabs and newlines in these.
            (Some("data"), _) => Some(Url::Data(data_rest(text.split_once(':')?.1))),
            (Some("file"), _) | (None, Some(Url::File(_))) => file(rest, base),
            (Some("http"), _) | (None, Some(Url::Http { .. })) => http(rest, base),
            // Nothing is relative to a `data:` but a fragment.
            (None, Some(url)) if has_fragment && rest.is_empty() => Some(url.clone()),
            _ => None,
        }
    }

    /// What the addresses in the page `self` start from after its `<base href>`. `None` if nothing can be loaded from there.
    /// As in Chrome, also an invalid one is no reason to start from the page, but these two schemes are.
    pub fn base(&self, href: &str) -> Option<Url> {
        match split_scheme(without_newlines(href).trim_start_matches(|c: char| c <= ' ')).0.as_deref() {
            Some("data" | "javascript") => Some(self.clone()),
            _ => Url::parse(href, Some(self)),
        }
    }

    /// `path` is absolute. As in a URL, a `..` takes away the name before it, also that of a link.
    pub fn from_path(path: &Path) -> Option<Url> {
        let bytes = path.as_os_str().as_bytes();
        if !bytes.starts_with(b"/") || bytes.contains(&0) {
            return None;
        }
        let mut out = "/".to_string();
        for name in bytes.split(|b| *b == b'/').filter(|name| !name.is_empty()) {
            let mut escaped = String::new();
            escape(name, "%\\ \"#<>?^`{|}", &mut escaped);
            enter(&mut out, &escaped, false);
        }
        if out.len() > 1 && !bytes.ends_with(b"/") {
            out.pop();
        }
        Some(Url::File(out))
    }

    /// `None` also for a name with a `/` or a NUL in it.
    pub fn to_path(&self) -> Option<PathBuf> {
        let Url::File(path) = self else { return None };
        let lower = path.to_ascii_lowercase();
        if lower.contains("%2f") || lower.contains("%00") {
            return None;
        }
        Some(PathBuf::from(OsStr::from_bytes(&unescape(path))))
    }

    pub fn is_file(&self) -> bool {
        matches!(self, Url::File(_))
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Url::File(path) => write!(f, "file://{path}"),
            Url::Http { host, port: 80, target } => write!(f, "http://{host}{target}"),
            Url::Http { host, port, target } => write!(f, "http://{host}:{port}{target}"),
            Url::Data(rest) => write!(f, "data:{rest}"),
        }
    }
}

fn is_slash(c: char) -> bool {
    matches!(c, '/' | '\\')
}

fn without_newlines(text: &str) -> String {
    text.chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect()
}

/// The scheme in lowercase, and what comes after its `:`.
fn split_scheme(text: &str) -> (Option<String>, &str) {
    let is_part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.');
    match text.split_once(':') {
        Some((scheme, rest)) if scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && scheme.chars().all(is_part) => {
            (Some(scheme.to_ascii_lowercase()), rest)
        }
        _ => (None, text),
    }
}

// shortcut: one that starts with a `/` is not cut at its `..`, as the standard and Chrome do; upgrade when a page has one.
fn data_rest(rest: &str) -> String {
    let (path, query) = split_query(rest);
    let mut out = String::with_capacity(rest.len());
    escape(path.as_bytes(), "", &mut out);
    if let Some(query) = query {
        out.push('?');
        escape(query.as_bytes(), QUERY, &mut out);
    }
    // Else it would be gone when this is parsed again.
    if out.ends_with(' ') {
        out.pop();
        out.push_str("%20");
    }
    out
}

fn split_query(text: &str) -> (&str, Option<&str>) {
    text.split_once('?').map_or((text, None), |(path, query)| (path, Some(query)))
}

/// `rest` is what comes after the `file:`, and is relative to `base` if that is a file.
fn file(rest: &str, base: Option<&Url>) -> Option<Url> {
    let (rest, _) = split_query(rest);
    let from = if let Some(Url::File(path)) = base { path.as_str() } else { "/" };
    let slashes = rest.len() - rest.trim_start_matches(is_slash).len();
    let path = if slashes == 2 {
        let after = &rest[2..];
        let (name, path) = after.split_at(after.find(is_slash).unwrap_or(after.len()));
        if !name.is_empty() && host(name)? != "localhost" {
            return None;
        }
        join("/", path)
    } else {
        join(from, rest)
    };
    // More slashes at the start are one, as in Chrome.
    Some(Url::File(format!("/{}", path.trim_start_matches('/'))))
}

/// `rest` is what comes after the `http:`, and is relative to `base` if that is one, too, and `rest` has no host.
fn http(rest: &str, base: Option<&Url>) -> Option<Url> {
    let after = rest.trim_start_matches(is_slash);
    if let Some(Url::Http { host, port, target }) = base
        && rest.len() - after.len() < 2
    {
        return Some(Url::Http { host: host.clone(), port: *port, target: join(target, rest) });
    }
    let end = after.find(|c: char| is_slash(c) || c == '?').unwrap_or(after.len());
    let (authority, rest) = after.split_at(end);
    let (user, address) = authority.rsplit_once('@').map_or((None, authority), |(user, address)| (Some(user), address));
    let (name, port) = match address.rsplit_once(':') {
        Some((name, port)) if !port.contains(']') => (name, port),
        _ => (address, ""),
    };
    if !port.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let port = if port.is_empty() { 80 } else { port.parse().ok()? };
    // Nothing here sends a name or a password.
    if !matches!(user, None | Some("" | ":")) {
        return None;
    }
    Some(Url::Http { host: host(name)?, port, target: join("/", rest) })
}

/// The name of a host in lowercase. Only ASCII names and the four numbers of an IPv4 address can be loaded from.
fn host(text: &str) -> Option<String> {
    let bytes = unescape(text);
    // Chrome takes a space and a `*`, too, but escapes them, so there is no such name.
    let is_bad = |b: &u8| !matches!(b, b'!'..=b'~') || b"#%*/:<>?@[\\]^|".contains(b);
    if bytes.is_empty() || bytes.iter().any(is_bad) {
        return None;
    }
    let host = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
    // `127.1` is the same address as `127.0.0.1`, and there are more ways to write it. None of them is looked up as a name.
    let last = host.strip_suffix('.').unwrap_or(&host).rsplit('.').next().unwrap_or("");
    let is_number = match last.strip_prefix("0x") {
        Some(digits) => digits.bytes().all(|b| b.is_ascii_hexdigit()),
        None => !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()),
    };
    let is_byte = |part: &str| part.parse::<u8>().is_ok_and(|n| n.to_string() == part);
    if is_number && !(host.split('.').count() == 4 && host.split('.').all(is_byte)) {
        return None;
    }
    Some(host)
}

const QUERY: &str = " \"'<>";

/// The path and query that `rest`, which has no host, means from `base`.
fn join(base: &str, rest: &str) -> String {
    let (path, query) = split_query(rest);
    let (base_path, _) = split_query(base);
    let mut out = match base_path.rfind('/') {
        _ if rest.is_empty() => return base.to_string(),
        _ if path.is_empty() => base_path.to_string(),
        Some(end) if !path.starts_with(is_slash) => base_path[..=end].to_string(),
        _ => "/".to_string(),
    };
    if !path.is_empty() {
        let path = path.strip_prefix(is_slash).unwrap_or(path);
        let mut names = path.split(is_slash).peekable();
        while let Some(name) = names.next() {
            let mut escaped = String::with_capacity(name.len());
            escape(name.as_bytes(), " \"<>^`{|}", &mut escaped);
            enter(&mut out, &escaped, names.peek().is_none());
        }
    }
    if let Some(query) = query {
        out.push('?');
        escape(query.as_bytes(), QUERY, &mut out);
    }
    out
}

/// `path` ends with a `/`, and so it does after it, unless `name` is the `last` and a file.
fn enter(path: &mut String, name: &str, last: bool) {
    match name.to_ascii_lowercase().replace("%2e", ".").as_str() {
        "." => {}
        // At the root it changes nothing.
        ".." => {
            if path.len() > 1 {
                path.pop();
                path.truncate(path.rfind('/').map_or(0, |i| i + 1));
            }
        }
        _ => {
            path.push_str(name);
            if !last {
                path.push('/');
            }
        }
    }
}

/// Escapes controls, all that is not ASCII, and `also`. What is escaped already stays as it is.
fn escape(bytes: &[u8], also: &str, out: &mut String) {
    let digit = |n: u8| b"0123456789ABCDEF"[n as usize] as char;
    for &b in bytes {
        if matches!(b, b' '..=b'~') && !also.as_bytes().contains(&b) {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(digit(b >> 4));
            out.push(digit(b & 15));
        }
    }
}

/// A `%` without two hex digits stays as it is.
fn unescape(text: &str) -> Vec<u8> {
    let hex = |b: Option<&u8>| (*b? as char).to_digit(16);
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let escaped = hex(bytes.get(i + 1)).zip(hex(bytes.get(i + 2))).filter(|_| bytes[i] == b'%');
        if let Some((high, low)) = escaped {
            out.push((high * 16 + low) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests;
