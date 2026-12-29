// Ported from starfish-rs crates/paint/src/image_store.rs @ 1a56606 (MIT, Copyright (c) 2026 bwikbs).
//! Reads the files that a page names, for `Loader`. The page is not trusted.

use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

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
