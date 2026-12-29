// Ported from starfish-rs crates/paint/src/image_store.rs @ 1a56606 (MIT, Copyright (c) 2026 bwikbs).
//! The images of a page, from their files to pixels. The page is not trusted: it names the files and it can have many
//! of them, so all of this has limits. What fails is a broken image, without a message.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use starfish_dom::Document;
use starfish_paint::{ImageId, ImageStore};
use starfish_raster::Image;

/// The limits of one image: the bytes of its file, and its pixels.
pub const MAX_IMAGE_FILE: u64 = 64 * 1024 * 1024;
pub const MAX_IMAGE_PIXELS: u64 = 40_000_000;
/// The limits of a page: all bytes read, and all pixels it tried to decode. Images that failed count, too.
pub const MAX_PAGE_FILES: u64 = 256 * 1024 * 1024;
pub const MAX_PAGE_PIXELS: u64 = 100_000_000;

/// Reads and decodes the `<img src>` of the document in its order, each file once.
/// `base` is the folder that relative paths start from. Without it nothing is read.
pub fn load_images(doc: &Document, base: Option<&Path>) -> ImageStore {
    load(doc, base, &mut Budget { bytes: MAX_PAGE_FILES, pixels: MAX_PAGE_PIXELS })
}

/// What the rest of the page may use. The image that goes over it leaves nothing for those after it.
struct Budget {
    bytes: u64,
    pixels: u64,
}

fn load(doc: &Document, base: Option<&Path>, budget: &mut Budget) -> ImageStore {
    let mut store = ImageStore::new();
    let Some(base) = base else { return store };
    // Not by `Path`, for which `a.png/` is `a.png`.
    let mut seen: BTreeMap<OsString, Option<ImageId>> = BTreeMap::new();
    let mut stack = vec![doc.root()];
    while let Some(id) = stack.pop() {
        stack.extend(doc.next_sibling(id));
        stack.extend(doc.first_child(id));
        if doc.tag_name(id) != Some("img") {
            continue;
        }
        let Some(path) = doc.get_attribute(id, "src").and_then(|src| resolve(src, base)) else { continue };
        let path = path.into_os_string();
        let image = match seen.get(&path) {
            Some(image) => *image,
            None => {
                let data = read(Path::new(&path), budget);
                let image = data.and_then(|data| decode(data, budget)).map(|image| store.add(image));
                seen.insert(path, image);
                image
            }
        };
        if let Some(image) = image {
            store.assign(id, image);
        }
    }
    store
}

/// The file that `src` means in a page of the folder `base`, by the rules for `file:` URLs: `\` is a `/`, the query and
/// the fragment do not count, `%` escapes a byte, and `..` takes away the name before it, also that of a link.
/// `None` for a URL with a scheme or a host.
fn resolve(src: &str, base: &Path) -> Option<PathBuf> {
    let src = src.trim_matches(|c: char| c <= ' ');
    let src: String = src.chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect();
    let src = src.split(|c: char| c == '?' || c == '#').next()?.replace('\\', "/");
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

fn read(path: &Path, budget: &mut Budget) -> Option<Vec<u8>> {
    // Before opening it, too, as that alone can make a device do something.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let (file, len) = open(path)?;
    let limit = MAX_IMAGE_FILE.min(budget.bytes);
    // With one more it takes no second buffer to see the end, or that the file is too large.
    let mut data = Vec::with_capacity(len.min(limit) as usize + 1);
    let result = file.take(limit + 1).read_to_end(&mut data);
    let len = data.len() as u64;
    budget.bytes = budget.bytes.saturating_sub(len);
    (result.is_ok() && len <= limit).then_some(data)
}

/// Linux's `O_NONBLOCK`: opening a pipe does not wait for a writer. It changes nothing for a regular file.
const O_NONBLOCK: i32 = 0o4000;

/// The file and its length, if it can be an image. It asks the open file, as `path` can be another one at any time.
fn open(path: &Path) -> Option<(File, u64)> {
    let file = OpenOptions::new().read(true).custom_flags(O_NONBLOCK).open(path).ok()?;
    let meta = file.metadata().ok()?;
    // The files in /proc are regular and can be endless or wait, but say that they are empty.
    let fits = meta.is_file() && meta.len() != 0 && meta.len() <= MAX_IMAGE_FILE;
    fits.then_some((file, meta.len()))
}

/// The first bytes tell the format, not the name of the file.
fn decode(data: Vec<u8>, budget: &mut Budget) -> Option<Image> {
    let is_png = data.starts_with(b"\x89PNG");
    let (width, height) = if is_png { starfish_png::dimensions(&data) } else { starfish_jpeg::dimensions(&data) }?;
    let pixels = width as u64 * height as u64;
    if pixels > MAX_IMAGE_PIXELS {
        return None;
    }
    let fits = pixels <= budget.pixels;
    budget.pixels = budget.pixels.saturating_sub(pixels);
    if !fits {
        return None;
    }
    let (width, height, rgba) = if is_png {
        let image = starfish_png::decode_rgba8(&data, pixels).ok()?;
        (image.width, image.height, image.rgba)
    } else {
        let image = starfish_jpeg::decode_rgba8(&data, pixels).ok()?;
        (image.width, image.height, image.rgba)
    };
    // The halves that `Image` makes need the memory.
    drop(data);
    Image::new(width, height, rgba)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DumpStage, FontPaths, MAX_DIMENSION, Pixmap, dump, load_fonts, render};
    use starfish_dom::NodeId;
    use starfish_font::DEFAULT_REGULAR_PATH;

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/images/");
    const RED: Option<[u8; 4]> = Some([255, 0, 0, 255]);

    /// A folder of its own for the test `name`, with the 2 x 2 `px.png`: red, green, blue, white.
    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("starfish-images-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("px.png"), px_png()).unwrap();
        folder
    }

    fn px_png() -> Vec<u8> {
        let rgba = [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255];
        starfish_png::encode_rgba8(2, 2, &rgba).unwrap()
    }

    /// A PNG that says it has this size and has no pixels.
    fn empty_png(width: u32, height: u32) -> Vec<u8> {
        let mut png = px_png()[..33].to_vec();
        png[16..20].copy_from_slice(&width.to_be_bytes());
        png[20..24].copy_from_slice(&height.to_be_bytes());
        let crc = starfish_png::crc32(&png[12..29]);
        png[29..33].copy_from_slice(&crc.to_be_bytes());
        png
    }

    /// The width of each `<img>` of a page with these `srcs`, 0 for a broken one, and what is left of the budget.
    fn widths(srcs: &[&str], base: Option<&Path>, bytes: u64, pixels: u64) -> (Vec<u32>, u64, u64) {
        let html: String = srcs.iter().map(|src| format!("<p><img src=\"{src}\"></p>")).collect();
        let doc = starfish_html::parse(&html);
        let mut budget = Budget { bytes, pixels };
        let store = load(&doc, base, &mut budget);
        let images = (0..doc.len()).map(NodeId::from_index).filter(|n| doc.tag_name(*n) == Some("img"));
        let width = |n: NodeId| store.of_node(n).map_or(0, |id| store.get(id).width());
        (images.map(width).collect(), budget.bytes, budget.pixels)
    }

    fn render_html(html: &str, base: &Path) -> Pixmap {
        let fonts = load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, ..FontPaths::default() }).unwrap();
        render(html, Some("body{margin:0} img{display:block}"), 50.0, Some(base), &fonts)
    }

    fn display(html: &str, base: &Path) -> String {
        let fonts = load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, ..FontPaths::default() }).unwrap();
        dump(DumpStage::Display, html, Some("body{margin:0}"), 800.0, Some(base), &fonts)
    }

    // From starfish-rs crates/paint/src/image_store.rs @ 1a56606.

    #[test]
    fn decodes_2x2_png() {
        let folder = folder("decodes");
        let doc = starfish_html::parse("<img src=px.png>");
        let store = load_images(&doc, Some(&folder));
        let img = (0..doc.len()).map(NodeId::from_index).find(|n| doc.tag_name(*n) == Some("img")).unwrap();
        let image = store.get(store.of_node(img).unwrap());
        assert_eq!((image.width(), image.height()), (2, 2));
        assert_eq!(render_html("<img src=px.png>", &folder).pixel(0, 0), RED);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn missing_file_is_none_and_cached() {
        let folder = folder("missing");
        assert_eq!(widths(&["nope.png", "nope.png"], Some(&folder), 1000, 4), (vec![0, 0], 1000, 4));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn non_image_file_is_none() {
        let folder = folder("non-image");
        std::fs::write(folder.join("notimg.png"), "not a png at all").unwrap();
        assert_eq!(widths(&["notimg.png"], Some(&folder), 1000, 4), (vec![0], 984, 4));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn resolve_relative_and_absolute() {
        let path = |src: &str| resolve(src, Path::new("base/page")).map(|p| p.into_os_string().into_string().unwrap());
        for (src, expected) in [
            ("px.png", "base/page/px.png"),
            ("/a/px.png", "/a/px.png"),
            // As Chrome takes them.
            (" \n./a.p\tng ", "base/page/a.png"),
            ("\u{1} a\u{1}.png\u{1f}", "base/page/a\u{1}.png"),
            ("a.png?x#y", "base/page/a.png"),
            ("a.png#x?y", "base/page/a.png"),
            ("a%20b%2B+%.png%2", "base/page/a b++%.png%2"),
            ("%2541%zz", "base/page/%41%zz"),
            ("a\\b.png", "base/page/a/b.png"),
            ("a%5cb.png", "base/page/a\\b.png"),
            ("./c:d.png", "base/page/c:d.png"),
            ("1:a.png", "base/page/1:a.png"),
            ("a b:c.png", "base/page/a b:c.png"),
            ("nope/../a.png", "base/page/a.png"),
            ("../%2E%2e/a.png", "a.png"),
            ("../../../../a.png", "../../a.png"),
            ("a//../b", "base/page/a/b"),
            (".//a", "base/page/a"),
            ("///a", "/a"),
            ("/../../a", "/../../a"),
            ("a.png/", "base/page/a.png/"),
        ] {
            assert_eq!(path(src).as_deref(), Some(expected), "{src}");
        }
        let others = ["http://a/b.png", "data:image/png;base64,", "File:a", "C:/a", "//host/a", "\\\\host/a"];
        for src in others.into_iter().chain(["a%2Fb", "a%00"]) {
            assert_eq!(path(src), None, "{src}");
        }

        let folder = folder("resolve");
        let absolute = folder.join("px.png");
        assert_eq!(widths(&["px.png", absolute.to_str().unwrap()], Some(&folder), 1000, 4).0, [2, 2]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn intrinsic_size_via_trait() {
        let folder = folder("sizes");
        let doc = starfish_html::parse("<img src=px.png><img src=missing.png>");
        let sizes = load_images(&doc, Some(&folder)).sizes();
        let images = (0..doc.len()).map(NodeId::from_index).filter(|n| doc.tag_name(*n) == Some("img"));
        assert_eq!(images.map(|n| sizes.get(n)).collect::<Vec<_>>(), [Some((2.0, 2.0)), None]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    // From starfish-rs crates/paint/src/{display,lib}.rs @ 1a56606.

    #[test]
    fn decoded_img_emits_imageblit() {
        let folder = folder("blit");
        let list = display("<!DOCTYPE html><img src='px.png' width='4' height='4'>", &folder);
        // It stands on the baseline.
        assert!(list.lines().any(|l| l == "I 00000000 41300000 40800000 40800000 2 2"), "{list}");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn broken_img_emits_placeholder_border() {
        let folder = folder("placeholder");
        let list = display("<img src='nope.png' width='10' height='10'>", &folder);
        assert!(!list.lines().any(|l| l.starts_with("I ")), "{list}");
        assert_eq!(list.lines().filter(|l| l.starts_with("F ") && l.ends_with(" 808080ff")).count(), 4, "{list}");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn img_upscaled_pixels_match_source() {
        let folder = folder("upscaled");
        let pm = render_html("<img src='px.png' width='4' height='4'>", &folder);
        assert_eq!(pm.pixel(0, 0), RED);
        assert_eq!(pm.pixel(3, 0), Some([0, 255, 0, 255]));
        assert_eq!(pm.pixel(0, 3), Some([0, 0, 255, 255]));
        assert_eq!(pm.pixel(3, 3), Some([255; 4]));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn broken_img_render_does_not_panic() {
        let folder = folder("broken");
        let pm = render_html("<img src='nope.png' width='10' height='10'>", &folder);
        assert_eq!(pm.pixel(5, 5), Some([255; 4]));
        assert_eq!(pm.pixel(5, 0), Some([0x80, 0x80, 0x80, 255]));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn img_huge_attr_render_does_not_hang() {
        let folder = folder("huge");
        let start = std::time::Instant::now();
        let pm = render_html("<img src='px.png' width='100000000' height='100000000'>", &folder);
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
        assert_eq!((pm.width(), pm.height()), (50, MAX_DIMENSION));
        assert_eq!(pm.pixel(0, 0), RED);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn img_inf_attr_falls_back_to_intrinsic() {
        let folder = folder("inf");
        let pm = render_html("<!DOCTYPE html><img src='px.png' width='inf'>", &folder);
        assert_eq!(pm.height(), 2);
        assert_eq!(pm.pixel(0, 0), RED);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn img_intrinsic_render_height_grows() {
        let folder = folder("intrinsic");
        let pm = render_html("<!DOCTYPE html><img src='px.png'>", &folder);
        assert_eq!((pm.width(), pm.height()), (50, 2));
        assert_eq!(pm.pixel(0, 0), RED);
        std::fs::remove_dir_all(folder).unwrap();
    }

    // Not from there.

    #[test]
    fn without_a_base_no_file_is_read() {
        let png = format!("{FIXTURES}d16.png");
        assert_eq!(widths(&[&png], None, 10_000, 1000), (vec![0], 10_000, 1000));
        assert_eq!(widths(&[&png], Some(Path::new("")), 10_000, 1000).0, [16]);
    }

    #[test]
    fn the_first_bytes_tell_the_format() {
        let folder = folder("format");
        std::fs::copy(format!("{FIXTURES}ycc420.jpg"), folder.join("jpeg.png")).unwrap();
        std::fs::copy(format!("{FIXTURES}d16.png"), folder.join("png.jpg")).unwrap();
        assert_eq!(widths(&["jpeg.png", "png.jpg"], Some(&folder), 100_000, 10_000).0, [67, 16]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_is_read_and_decoded_once() {
        let folder = folder("once");
        let (png, broken) = (px_png(), empty_png(3, 1));
        std::fs::write(folder.join("broken.png"), &broken).unwrap();
        let mut srcs = vec!["px.png"; 1000];
        srcs.extend(["./px.png?1"; 1000]);
        srcs.extend(["broken.png"; 1000]);
        let bytes = (png.len() + broken.len()) as u64;
        let (widths, bytes, pixels) = widths(&srcs, Some(&folder), bytes, 7);
        assert_eq!((bytes, pixels), (0, 0));
        assert!(widths[..2000].iter().all(|w| *w == 2) && widths[2000..].iter().all(|w| *w == 0));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_page_has_limits_that_failed_images_count_for() {
        let folder = folder("page-limits");
        let (png, broken) = (px_png(), empty_png(3, 1));
        let small = starfish_png::encode_rgba8(1, 1, &[0; 4]).unwrap();
        for (name, data) in [("a", &png), ("b", &png), ("c", &png), ("broken", &broken), ("small", &small)] {
            std::fs::write(folder.join(name), data).unwrap();
        }
        let (png, broken) = (png.len() as u64, broken.len() as u64);
        let srcs = ["a", "broken", "b", "c"];
        assert_eq!(widths(&srcs, Some(&folder), 1000, 11), (vec![2, 0, 2, 0], 1000 - 3 * png - broken, 0));
        // What does not fit leaves nothing for a smaller one.
        assert_eq!(widths(&["a", "b", "small"], Some(&folder), 1000, 7).0, [2, 0, 0]);
        assert_eq!(widths(&srcs, Some(&folder), 2 * png + broken, 100), (vec![2, 0, 2, 0], 0, 89));
        assert_eq!(widths(&srcs, Some(&folder), 2 * png + broken - 1, 100), (vec![2, 0, 0, 0], 0, 93));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn an_image_has_limits() {
        let folder = folder("limits");
        // Nothing is decoded, so nothing counts.
        std::fs::write(folder.join("large"), empty_png(40_000_001, 1)).unwrap();
        std::fs::write(folder.join("huge"), empty_png(0x7FFF_FFFF, 0x7FFF_FFFF)).unwrap();
        let read = 2 * 33 + px_png().len() as u64;
        let srcs = ["large", "huge", "px.png"];
        assert_eq!(widths(&srcs, Some(&folder), 1000, 4), (vec![0, 0, 2], 1000 - read, 0));
        // What comes after the image makes the file too large.
        for (more, width, read) in [(0, 2, MAX_IMAGE_FILE), (1, 0, 0)] {
            std::fs::write(folder.join("file"), px_png()).unwrap();
            let file = std::fs::OpenOptions::new().write(true).open(folder.join("file")).unwrap();
            file.set_len(MAX_IMAGE_FILE + more).unwrap();
            assert_eq!(widths(&["file"], Some(&folder), MAX_PAGE_FILES, 4).0, [width]);
            assert_eq!(widths(&["file"], Some(&folder), MAX_PAGE_FILES, 4).1, MAX_PAGE_FILES - read);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn only_regular_files_are_read() {
        use std::io::Write;
        use std::os::fd::AsRawFd;
        let folder = folder("special");
        let (reader, mut writer) = std::io::pipe().unwrap();
        writer.write_all(&px_png()).unwrap();
        // Else reading it would wait forever.
        drop(writer);
        let pipe = format!("/proc/self/fd/{}", reader.as_raw_fd());
        // As if it took the place of a file after `read` looked. Without a writer, opening it can wait forever, too.
        assert!(open(Path::new(&pipe)).is_none());
        std::fs::write(folder.join("empty"), "").unwrap();
        let special = ["/dev/zero", "/dev/stdin", "/proc/self/pagemap", "/proc/self/mem", "/", &pipe];
        let mut srcs: Vec<String> = special.map(|s| s.to_string()).to_vec();
        for (i, target) in special.iter().enumerate() {
            std::os::unix::fs::symlink(target, folder.join(format!("link{i}"))).unwrap();
            srcs.push(format!("link{i}"));
        }
        srcs.extend(["empty", "", ".", "px.png/", "px.png/x"].map(|s| s.to_string()));
        let srcs: Vec<&str> = srcs.iter().map(|s| s.as_str()).collect();
        assert_eq!(widths(&srcs, Some(&folder), 1000, 4), (vec![0; srcs.len()], 1000, 4));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn rows_that_a_cut_file_does_not_have_are_transparent() {
        let folder = folder("cut");
        // The signature, IHDR, and of IDAT 8 bytes before its data, 7 before the rows and the first row.
        std::fs::write(folder.join("cut.png"), &px_png()[..33 + 8 + 7 + 9]).unwrap();
        let pm = render_html("<body bgcolor=#0000ff><img src=cut.png>", &folder);
        assert_eq!((pm.pixel(0, 0), pm.pixel(1, 0)), (RED, Some([0, 255, 0, 255])));
        assert_eq!((pm.pixel(0, 1), pm.pixel(1, 1)), (Some([0, 0, 255, 255]), Some([0, 0, 255, 255])));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
