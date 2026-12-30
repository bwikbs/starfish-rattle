// Ported from starfish-rs crates/paint/src/image_store.rs @ 1a56606 (MIT, Copyright (c) 2026 bwikbs).
//! The images of a page, from their addresses to pixels. The page is not trusted: it names the files and it can have many
//! of them, so all of this has limits. What fails is a broken image, without a message.

use std::collections::BTreeMap;

use starfish_dom::{Document, NodeId};
use starfish_paint::{ImageId, ImageStore};
use starfish_raster::Image;
use starfish_url::Url;

use crate::loader::{Kind, Loader, MAX_PAGE_REQUESTS, elements, find_base};

/// The limit of one image. That of its bytes is with `Loader`.
pub const MAX_IMAGE_PIXELS: u64 = 40_000_000;
/// The limit of all pixels that a page tried to decode. Images that failed count, too.
pub const MAX_PAGE_PIXELS: u64 = 100_000_000;

/// The images that a document names.
pub(crate) struct PageImages {
    /// In document order, each with whether it is after the `<base>`.
    elements: Vec<(NodeId, bool)>,
    /// What the addresses after the `<base>` start from.
    base: Option<Url>,
}

/// It has to be asked before the styles, which take what is in a `<select>` out of the document, and a `<base>` can be there.
pub(crate) fn find_images(doc: &Document, page: &Url) -> PageImages {
    let (at, base) = find_base(doc, page).map_or((None, None), |(at, url)| (Some(at), url));
    let mut is_after = false;
    let mut images = Vec::new();
    for (id, _) in elements(doc) {
        is_after |= at == Some(id);
        if doc.tag_name(id) == Some("img") {
            images.push((id, is_after));
        }
    }
    PageImages { elements: images, base }
}

/// Loads and decodes the images in their order, each address once, for the first `MAX_PAGE_REQUESTS` texts of `src`. Without a loader there are none.
pub(crate) fn load_images(doc: &Document, images: Option<PageImages>, loader: Option<&mut Loader>) -> ImageStore {
    images.zip(loader).map_or_else(ImageStore::new, |(images, loader)| load(doc, &images, loader, &mut { MAX_PAGE_PIXELS }))
}

/// `pixels` is what the rest of the page may use. The image that goes over it leaves nothing for those after it.
fn load(doc: &Document, images: &PageImages, loader: &mut Loader, pixels: &mut u64) -> ImageStore {
    let mut store = ImageStore::new();
    let page = loader.page().clone();
    let mut loaded: BTreeMap<Url, Option<ImageId>> = BTreeMap::new();
    // By their text, as a page can have many of them, and each `Url` is as long as the base.
    let mut seen: BTreeMap<(bool, &str), Option<ImageId>> = BTreeMap::new();
    for &(id, is_after) in &images.elements {
        let base = if is_after { images.base.as_ref() } else { Some(&page) };
        let Some(src) = doc.get_attribute(id, "src") else { continue };
        if !seen.contains_key(&(is_after, src)) && seen.len() < MAX_PAGE_REQUESTS as usize {
            let image = Url::parse(src, base).and_then(|url| {
                if let Some(image) = loaded.get(&url) {
                    return *image;
                }
                let data = loader.get(&url, Kind::Image, loader.rights).ok();
                let image = data.and_then(|data| decode(data.bytes, pixels)).map(|image| store.add(image));
                loaded.insert(url, image);
                image
            });
            seen.insert((is_after, src), image);
        }
        if let Some(Some(image)) = seen.get(&(is_after, src)) {
            store.assign(id, *image);
        }
    }
    store
}

/// The first bytes tell the format, not the name of the file.
fn decode(data: Vec<u8>, left: &mut u64) -> Option<Image> {
    let is_png = data.starts_with(b"\x89PNG");
    let (width, height) = if is_png { starfish_png::dimensions(&data) } else { starfish_jpeg::dimensions(&data) }?;
    let pixels = width as u64 * height as u64;
    if pixels > MAX_IMAGE_PIXELS {
        return None;
    }
    let fits = pixels <= *left;
    *left = left.saturating_sub(pixels);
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
    use crate::files::open;
    use crate::{DumpStage, FontPaths, MAX_IMAGE_FILE, MAX_PAGE_FILES, Pixmap, dump, load_fonts, render};
    use starfish_dom::NodeId;
    use starfish_font::DEFAULT_REGULAR_PATH;
    use std::path::{Path, PathBuf};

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

    fn img(doc: &Document) -> NodeId {
        (0..doc.len()).map(NodeId::from_index).find(|n| doc.tag_name(*n) == Some("img")).unwrap()
    }

    fn all_images(doc: &Document, folder: &Path) -> ImageStore {
        let mut loader = loader(folder);
        load_images(doc, Some(find_images(doc, loader.page())), Some(&mut loader))
    }

    fn loader(folder: &Path) -> Loader {
        Loader::new(Url::from_path(&folder.join("page.html")).unwrap())
    }

    /// The width of each `<img>` of a page with these `srcs`, 0 for a broken one, and what is left of the limits.
    fn widths(srcs: &[&str], folder: &Path, bytes: u64, mut pixels: u64) -> (Vec<u32>, u64, u64) {
        let html: String = srcs.iter().map(|src| format!("<p><img src=\"{src}\"></p>")).collect();
        let doc = starfish_html::parse(&html);
        let mut loader = loader(folder);
        loader.images = bytes;
        let store = load(&doc, &find_images(&doc, loader.page()), &mut loader, &mut pixels);
        let images = (0..doc.len()).map(NodeId::from_index).filter(|n| doc.tag_name(*n) == Some("img"));
        let width = |n: NodeId| store.of_node(n).map_or(0, |id| store.get(id).width());
        (images.map(width).collect(), loader.images, pixels)
    }

    fn render_html(html: &str, folder: &Path) -> Pixmap {
        let mut fonts = load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, ..FontPaths::default() }).unwrap();
        render(html, Some("body{margin:0} img{display:block}"), 50.0, Some(&mut loader(folder)), &mut fonts)
    }

    fn display(html: &str, folder: &Path) -> String {
        let mut fonts = load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, ..FontPaths::default() }).unwrap();
        dump(DumpStage::Display, html, Some("body{margin:0}"), 800.0, Some(&mut loader(folder)), &mut fonts)
    }

    // From starfish-rs crates/paint/src/image_store.rs @ 1a56606.

    #[test]
    fn decodes_2x2_png() {
        let folder = folder("decodes");
        let doc = starfish_html::parse("<img src=px.png>");
        let store = all_images(&doc, &folder);
        let image = store.get(store.of_node(img(&doc)).unwrap());
        assert_eq!((image.width(), image.height()), (2, 2));
        assert_eq!(render_html("<img src=px.png>", &folder).pixel(0, 0), RED);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn missing_file_is_none_and_cached() {
        let folder = folder("missing");
        assert_eq!(widths(&["nope.png", "nope.png"], &folder, 1000, 4), (vec![0, 0], 1000, 4));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn non_image_file_is_none() {
        let folder = folder("non-image");
        std::fs::write(folder.join("notimg.png"), "not a png at all").unwrap();
        assert_eq!(widths(&["notimg.png"], &folder, 1000, 4), (vec![0], 984, 4));
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// The rest of `resolve_relative_and_absolute` is with `Url`.
    #[test]
    fn an_absolute_path_is_read() {
        let folder = folder("resolve");
        let absolute = folder.join("px.png");
        assert_eq!(widths(&["px.png", absolute.to_str().unwrap()], &folder, 1000, 4).0, [2, 2]);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn intrinsic_size_via_trait() {
        let folder = folder("sizes");
        let doc = starfish_html::parse("<img src=px.png><img src=missing.png>");
        let sizes = all_images(&doc, &folder).sizes();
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
        // The box cuts it, so that a page of `MAX_DIMENSION` does not take most of the time.
        let img = "<img src='px.png' width='100000000' height='100000000'>";
        let pm = render_html(&format!("<!DOCTYPE html><div style='height:10px;overflow:hidden'>{img}</div>"), &folder);
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
        assert_eq!((pm.width(), pm.height()), (50, 10));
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
    fn a_page_has_a_limit_of_addresses() {
        let folder = folder("addresses");
        let max = MAX_PAGE_REQUESTS as usize;
        let forms: Vec<String> = (0..=max).map(|i| format!("px.png?{i}")).collect();
        let mut srcs: Vec<&str> = forms.iter().map(|src: &String| src.as_str()).collect();
        srcs.push("px.png?0");
        let (widths, bytes, _) = widths(&srcs, &folder, 1000, 4);
        // It is one file. The last form is one too many, but the first is known.
        assert_eq!((&widths[..max], widths[max], widths[max + 1]), (&vec![2; max][..], 0, 2));
        assert_eq!(bytes, 1000 - std::fs::metadata(folder.join("px.png")).unwrap().len());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn without_a_loader_no_file_is_read() {
        let html = format!("<img src='{FIXTURES}d16.png'>");
        let mut fonts = load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, ..FontPaths::default() }).unwrap();
        let mut has_image = |loader| dump(DumpStage::Display, &html, None, 100.0, loader, &mut fonts).lines().any(|line| line.starts_with("I "));
        assert!(!has_image(None) && has_image(Some(&mut loader(Path::new("/")))));
    }

    #[test]
    fn the_first_bytes_tell_the_format() {
        let folder = folder("format");
        std::fs::copy(format!("{FIXTURES}ycc420.jpg"), folder.join("jpeg.png")).unwrap();
        std::fs::copy(format!("{FIXTURES}d16.png"), folder.join("png.jpg")).unwrap();
        assert_eq!(widths(&["jpeg.png", "png.jpg"], &folder, 100_000, 10_000).0, [67, 16]);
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
        let (widths, bytes, pixels) = widths(&srcs, &folder, bytes, 7);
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
        assert_eq!(widths(&srcs, &folder, 1000, 11), (vec![2, 0, 2, 0], 1000 - 3 * png - broken, 0));
        // What does not fit leaves nothing for a smaller one.
        assert_eq!(widths(&["a", "b", "small"], &folder, 1000, 7).0, [2, 0, 0]);
        assert_eq!(widths(&srcs, &folder, 2 * png + broken, 100), (vec![2, 0, 2, 0], 0, 89));
        assert_eq!(widths(&srcs, &folder, 2 * png + broken - 1, 100), (vec![2, 0, 0, 0], 0, 93));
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
        assert_eq!(widths(&srcs, &folder, 1000, 4), (vec![0, 0, 2], 1000 - read, 0));
        // What comes after the image makes the file too large.
        for (more, width, read) in [(0, 2, MAX_IMAGE_FILE), (1, 0, 0)] {
            std::fs::write(folder.join("file"), px_png()).unwrap();
            let file = std::fs::OpenOptions::new().write(true).open(folder.join("file")).unwrap();
            file.set_len(MAX_IMAGE_FILE + more).unwrap();
            assert_eq!(widths(&["file"], &folder, MAX_PAGE_FILES, 4).0, [width]);
            assert_eq!(widths(&["file"], &folder, MAX_PAGE_FILES, 4).1, MAX_PAGE_FILES - read);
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
        assert!(open(Path::new(&pipe), MAX_IMAGE_FILE).is_none());
        assert!(open(Path::new("/"), MAX_IMAGE_FILE).is_none());
        std::fs::write(folder.join("empty"), "").unwrap();
        let special = ["/dev/zero", "/dev/stdin", "/proc/self/pagemap", "/proc/self/mem", "/", &pipe];
        let mut srcs: Vec<String> = special.map(|s| s.to_string()).to_vec();
        for (i, target) in special.iter().enumerate() {
            std::os::unix::fs::symlink(target, folder.join(format!("link{i}"))).unwrap();
            srcs.push(format!("link{i}"));
        }
        srcs.extend(["empty", "", ".", "px.png/", "px.png/x"].map(|s| s.to_string()));
        let srcs: Vec<&str> = srcs.iter().map(|s| s.as_str()).collect();
        assert_eq!(widths(&srcs, &folder, 1000, 4), (vec![0; srcs.len()], 1000, 4));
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
