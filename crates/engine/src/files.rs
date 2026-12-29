// Ported from starfish-rs crates/paint/src/image_store.rs @ 1a56606 (MIT, Copyright (c) 2026 bwikbs).
//! The files that a page names. The page is not trusted.

use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// `src` as the path of a `file:` URL, with its escapes and with a scheme or a host: `\` is a `/`, and the query and the
/// fragment do not count.
pub(crate) fn url_path(src: &str) -> String {
    let src = src.trim_matches(|c: char| c <= ' ');
    let src: String = src.chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect();
    src.split(|c: char| c == '?' || c == '#').next().unwrap_or("").replace('\\', "/")
}

/// The file that `src` means in a page of the folder `base`, by the rules for `file:` URLs: `%` escapes a byte, and
/// `..` takes away the name before it, also that of a link.
/// `None` for a URL with a scheme or a host.
pub(crate) fn resolve(src: &str, base: &Path) -> Option<PathBuf> {
    let src = url_path(src);
    let scheme = src.split_once(':').map_or("", |(scheme, _)| scheme);
    let is_scheme = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.');
    if scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && scheme.chars().all(is_scheme) {
        return None;
    }
    if src.starts_with("//") && !src.starts_with("///") {
        return None;
    }

    let mut path = if src.starts_with('/') { PathBuf::from("/") } else { base.to_path_buf() };
    let mut names: Vec<Vec<u8>> = Vec::new();
    for part in src.trim_start_matches('/').split('/') {
        let name = unescape(part)?;
        match name.as_slice() {
            b"." => {}
            b".." => {
                // Beyond the start of a relative `base`, and at the root, a `..` stays.
                if names.pop().is_none() && !(path.file_name().is_some() && path.pop()) {
                    path.push("..");
                }
            }
            _ => names.push(name),
        }
    }
    for name in &names {
        path.push(OsStr::from_bytes(name));
    }
    Some(path)
}

/// `None` if it hides a `/` or a NUL, which no file name can have.
fn unescape(part: &str) -> Option<Vec<u8>> {
    let hex = |b: Option<&u8>| (*b? as char).to_digit(16);
    let bytes = part.as_bytes();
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
    (!out.contains(&b'/') && !out.contains(&0)).then_some(out)
}

/// The bytes of a regular file of 1 to `max` bytes, which are taken from `left`. One that goes over that leaves nothing.
pub(crate) fn read(path: &Path, max: u64, left: &mut u64) -> Option<Vec<u8>> {
    // Before opening it, too, as that alone can make a device do something.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let (file, len) = open(path, max)?;
    let limit = max.min(*left);
    // With one more it takes no second buffer to see the end, or that the file is too large.
    let mut data = Vec::with_capacity(len.min(limit) as usize + 1);
    let result = file.take(limit + 1).read_to_end(&mut data);
    let len = data.len() as u64;
    *left = left.saturating_sub(len);
    (result.is_ok() && len <= limit).then_some(data)
}

/// Linux's `O_NONBLOCK`: opening a pipe does not wait for a writer. It changes nothing for a regular file.
const O_NONBLOCK: i32 = 0o4000;

/// The file and its length, if it is a regular one of 1 to `max` bytes. It asks the open file, as `path` can be
/// another one at any time.
pub(crate) fn open(path: &Path, max: u64) -> Option<(File, u64)> {
    let file = OpenOptions::new().read(true).custom_flags(O_NONBLOCK).open(path).ok()?;
    let meta = file.metadata().ok()?;
    // The files in /proc are regular and can be endless or wait, but say that they are empty.
    let fits = meta.is_file() && meta.len() != 0 && meta.len() <= max;
    fits.then_some((file, meta.len()))
}
