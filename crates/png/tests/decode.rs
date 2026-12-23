use starfish_inflate::inflate;
use starfish_png::{DecodeError, Image, adler32, crc32, decode_rgba8, dimensions, encode_rgba8};

/// Low, since a flipped bit can ask for a lot of pixels.
const LIMIT: u64 = 1_000_000;
const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Each has an interlaced twin, and those of all but the 8-bit palette are less than 1 KB.
const FIXTURES: [&str; 19] = [
    "gray1", "gray2", "gray4", "gray8", "gray16", "rgb8", "rgb16", "palette1", "palette2", "palette4", "palette8",
    "graya8", "graya16", "rgba8", "rgba16", "gray8trns", "gray16trns", "rgb8trns", "palette4trns",
];

fn read(name: &str) -> Vec<u8> {
    let path = format!("{}/../../tests/fixtures/images/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(path).expect("the images are in the repository")
}

fn decode(png: &[u8]) -> Result<Image, DecodeError> {
    let result = decode_rgba8(png, LIMIT);
    if let Ok(image) = &result {
        assert_eq!(dimensions(png), Some((image.width, image.height)));
        assert_eq!(image.rgba.len(), image.width as usize * image.height as usize * 4);
    }
    result
}

fn pixels(png: &[u8]) -> Vec<[u8; 4]> {
    decode(png).unwrap().rgba.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect()
}

fn chunk_with_crc(kind: &[u8; 4], data: &[u8], crc: u32) -> Vec<u8> {
    [&(data.len() as u32).to_be_bytes()[..], kind, data, &crc.to_be_bytes()].concat()
}

fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    chunk_with_crc(kind, data, crc32(&[kind, data].concat()))
}

fn ihdr(width: u32, height: u32, depth: u8, color: u8, interlace: u8) -> Vec<u8> {
    let rest = [depth, color, 0, 0, interlace];
    chunk(b"IHDR", &[&width.to_be_bytes()[..], &height.to_be_bytes(), &rest].concat())
}

/// A stored block that is not the last one.
fn stored(raw: &[u8]) -> Vec<u8> {
    let len = raw.len() as u16;
    [&[0], &len.to_le_bytes()[..], &(!len).to_le_bytes(), raw].concat()
}

/// At most 65,535 bytes as a zlib stream.
fn zlib(raw: &[u8]) -> Vec<u8> {
    let mut block = stored(raw);
    block[0] = 1;
    [&[0x78, 0x01], &block[..], &adler32(raw).to_be_bytes()].concat()
}

fn file(chunks: &[Vec<u8>]) -> Vec<u8> {
    [SIGNATURE, &chunks.concat(), &chunk(b"IEND", b"")].concat()
}

/// 4 x 4 gray pixels, 1 to 16, as filtered rows.
const GRAY: [u8; 20] = [0, 1, 2, 3, 4, 0, 5, 6, 7, 8, 0, 9, 10, 11, 12, 0, 13, 14, 15, 16];

/// How many rows of `GRAY` a file shows. The others have to be transparent.
fn gray_rows(png: &[u8]) -> Result<usize, DecodeError> {
    let image = decode(png)?;
    let shown = image.rgba.chunks_exact(4).filter(|p: &&[u8]| p[3] == 255).count();
    for (i, p) in image.rgba.chunks_exact(4).enumerate() {
        let gray = i as u8 + 1;
        assert_eq!(p, if i < shown { [gray, gray, gray, 255] } else { [0; 4] });
    }
    assert_eq!(shown % 4, 0);
    Ok(shown / 4)
}

#[test]
fn every_color_type_and_depth() {
    for name in FIXTURES {
        let want = inflate(&read(&format!("{name}.rgba.z"))[2..], usize::MAX).data;
        for variant in ["", "-interlaced"] {
            let image = decode(&read(&format!("{name}{variant}.png"))).unwrap();
            assert_eq!((image.width, image.height), (19, 13));
            assert!(image.rgba == want, "{name}{variant}");
        }
    }
    assert!(decode(&read("rgba8-idat.png")) == decode(&read("rgba8.png")));
}

#[test]
fn own_files_come_back() {
    for (width, height) in [(1, 1), (3, 7), (200, 100)] {
        let rgba: Vec<u8> = (0..width * height * 4).map(|i| (i * 7 % 251) as u8).collect();
        let png = encode_rgba8(width, height, &rgba).unwrap();
        assert_eq!(dimensions(&png), Some((width, height)));
        assert!(decode(&png) == Ok(Image { width, height, rgba }));
    }
}

#[test]
fn interlaced_images_smaller_than_the_pattern() {
    // Of these sizes, some passes have no columns and some have no rows. Each 9 starts a row, as its filter 0.
    for (width, height, order) in [
        (1, 1, &[9, 0][..]),
        (3, 1, &[9, 0, 9, 2, 9, 1]),
        (1, 3, &[9, 0, 9, 2, 9, 1]),
        (5, 1, &[9, 0, 9, 4, 9, 2, 9, 1, 3]),
        (1, 5, &[9, 0, 9, 4, 9, 2, 9, 1, 9, 3]),
        (2, 2, &[9, 0, 9, 1, 9, 2, 3]),
    ] {
        let raw: Vec<u8> = order.iter().map(|&v| if v == 9 { 0 } else { v }).collect();
        let png = file(&[ihdr(width, height, 8, 0, 1), chunk(b"IDAT", &zlib(&raw))]);
        let want: Vec<[u8; 4]> = (0..width * height).map(|i| [i as u8, i as u8, i as u8, 255]).collect();
        assert_eq!(pixels(&png), want, "{width} x {height}");
    }
}

#[test]
fn no_row_is_above_the_first_of_a_pass() {
    // The filter of the second and third pass with pixels is "up".
    let raw = [0, 5, 2, 7, 2, 1, 2];
    let png = file(&[ihdr(2, 2, 8, 0, 1), chunk(b"IDAT", &zlib(&raw))]);
    let gray: Vec<u8> = pixels(&png).iter().map(|p| p[0]).collect();
    assert_eq!(gray, [5, 7, 1, 2]);
}

#[test]
fn a_cut_interlaced_image_has_no_holes() {
    // Four passes of 8 x 8 gray pixels, the last of them with one of its two rows.
    let raw = [0, 10, 0, 20, 0, 30, 40, 0, 50, 60];
    let png = file(&[ihdr(8, 8, 8, 0, 1), chunk(b"IDAT", &zlib(&raw))]);
    let gray: Vec<u8> = pixels(&png).iter().map(|p| p[0]).collect();
    for (y, row) in gray.chunks_exact(8).enumerate() {
        let want = if y < 4 { [10, 10, 50, 50, 20, 20, 60, 60] } else { [30, 30, 30, 30, 40, 40, 40, 40] };
        assert_eq!(row, want, "row {y}");
    }
}

#[test]
fn sixteen_bits_are_rounded() {
    let raw = [0, 0, 128, 0, 129, 0xFF, 0x7E, 0xFF, 0x7F];
    let png = file(&[ihdr(4, 1, 16, 0, 0), chunk(b"IDAT", &zlib(&raw))]);
    let gray: Vec<u8> = pixels(&png).iter().map(|p| p[0]).collect();
    assert_eq!(gray, [0, 1, 254, 255]);
}

#[test]
fn palettes_and_their_alpha() {
    let (red, green) = ([200, 0, 0, 255], [0, 100, 0, 255]);
    let plte = chunk(b"PLTE", &[200, 0, 0, 0, 100, 0]);
    let trns = |alphas: &[u8]| chunk(b"tRNS", alphas);
    let show = |chunks: &[Vec<u8>]| {
        let all = [&[ihdr(3, 1, 8, 3, 0)], chunks, &[chunk(b"IDAT", &zlib(&[0, 0, 1, 2]))]].concat();
        decode(&file(&all)).map(|_| pixels(&file(&all)))
    };
    // An index beyond the palette gives its last color.
    assert_eq!(show(&[plte.clone()]), Ok(vec![red, green, green]));
    assert_eq!(show(&[plte.clone(), trns(&[7])]), Ok(vec![[200, 0, 0, 7], green, green]));
    let clear = [0, 100, 0, 0];
    assert_eq!(show(&[plte.clone(), trns(&[255, 0])]), Ok(vec![red, clear, clear]));
    assert_eq!(show(&[plte.clone(), trns(&[255, 255, 0])]), Ok(vec![red, green, green]));
    // The first good one counts, and only after the palette.
    let bad = [trns(&[]), trns(&[0; 257]), chunk_with_crc(b"tRNS", &[0], 1)].concat();
    assert_eq!(show(&[trns(&[0]), plte.clone(), bad, trns(&[7]), trns(&[9])]), Ok(vec![[200, 0, 0, 7], green, green]));
    // What does not fill an entry is left out.
    assert_eq!(show(&[chunk(b"PLTE", &[200, 0, 0, 5])]), Ok(vec![red, red, red]));

    for broken in [
        vec![],
        vec![chunk(b"PLTE", &[1, 2])],
        vec![chunk(b"PLTE", &[0; 769])],
        vec![chunk_with_crc(b"PLTE", &[1, 2, 3], 1)],
        vec![plte.clone(), plte],
    ] {
        assert_eq!(show(&broken), Err(DecodeError::BadHeader));
    }
}

#[test]
fn transparent_samples() {
    let alphas = |header: Vec<u8>, trns: &[u8], row: &[u8]| -> Vec<u8> {
        let png = file(&[header, chunk(b"tRNS", trns), chunk(b"IDAT", &zlib(row))]);
        pixels(&png).iter().map(|p| p[3]).collect()
    };
    let gray2 = || ihdr(4, 1, 2, 0, 0);
    let row = [0, 0b00_01_10_11];
    assert_eq!(alphas(gray2(), &[0, 1], &row), [255, 0, 255, 255]);
    // As Chrome does, the upper byte is ignored and the bits between are not.
    assert_eq!(alphas(gray2(), &[9, 1], &row), [255, 0, 255, 255]);
    assert_eq!(alphas(gray2(), &[0, 5], &row), [255; 4]);
    assert_eq!(alphas(gray2(), &[1], &row), [255; 4]);
    assert_eq!(alphas(ihdr(2, 1, 16, 0, 0), &[1, 2], &[0, 1, 2, 0, 2]), [0, 255]);
    let rgb = [0, 1, 2, 3, 1, 2, 4];
    assert_eq!(alphas(ihdr(2, 1, 8, 2, 0), &[0, 1, 0, 2, 0, 3], &rgb), [0, 255]);
    assert_eq!(alphas(ihdr(2, 1, 8, 2, 0), &[0, 1, 0, 2, 0], &rgb), [255, 255]);
    // Those with an alpha channel have none.
    assert_eq!(alphas(ihdr(2, 1, 8, 4, 0), &[0, 1], &[0, 1, 50, 2, 60]), [50, 60]);
}

#[test]
fn broken_headers() {
    let idat = chunk(b"IDAT", &zlib(&GRAY));
    let with = |header: Vec<u8>| {
        let png = file(&[header, idat.clone()]);
        assert_eq!(dimensions(&png).is_some(), decode(&png).is_ok());
        gray_rows(&png)
    };
    assert_eq!(with(ihdr(4, 4, 8, 0, 0)), Ok(4));

    let content = [0, 0, 0, 4, 0, 0, 0, 4, 8, 0, 0, 0, 0];
    let mut broken = vec![
        chunk_with_crc(b"IHDR", &content, 1),
        chunk(b"IHDR", &content[..12]),
        chunk(b"IHDR", &[&content[..], &[0]].concat()),
        chunk(b"IHDX", &content),
        [chunk(b"tEXt", b"a\0b"), chunk(b"IHDR", &content)].concat(),
        ihdr(0, 4, 8, 0, 0),
        ihdr(4, 0, 8, 0, 0),
        ihdr(1 << 31, 4, 8, 0, 0),
        ihdr(4, 1 << 31, 8, 0, 0),
    ];
    // Unknown methods of compression, filtering and interlacing.
    for at in 10..13 {
        let mut content = content;
        content[at] = 2;
        broken.push(chunk(b"IHDR", &content));
    }
    for color in 0..=8 {
        for depth in 0..=17 {
            let good = match color {
                0 => [1, 2, 4, 8, 16].contains(&depth),
                3 => [1, 2, 4, 8].contains(&depth),
                2 | 4 | 6 => [8, 16].contains(&depth),
                _ => false,
            };
            let header = ihdr(4, 4, depth, color, 0);
            if good {
                assert_eq!(dimensions(&[SIGNATURE, &header].concat()), Some((4, 4)));
            } else {
                broken.push(header);
            }
        }
    }
    for header in broken {
        assert_eq!(with(header), Err(DecodeError::BadHeader));
    }

    let mut png = file(&[ihdr(4, 4, 8, 0, 0), idat]);
    png[4] = b'\n';
    assert_eq!((dimensions(&png), decode(&png)), (None, Err(DecodeError::NotPng)));
    assert_eq!((dimensions(b""), decode(b"")), (None, Err(DecodeError::NotPng)));
}

#[test]
fn chunks_before_the_pixels() {
    let with = |extra: Vec<u8>| gray_rows(&file(&[ihdr(4, 4, 8, 0, 0), extra, chunk(b"IDAT", &zlib(&GRAY))]));
    assert_eq!(with(chunk(b"gAMA", &[0, 0, 0, 1])), Ok(4));
    assert_eq!(with(chunk_with_crc(b"tEXt", b"a\0b", 1)), Ok(4));
    assert_eq!(with(chunk(b"PLTE", &[1, 2, 3])), Ok(4));
    assert_eq!(with(chunk(b"IDAT", b"")), Ok(4));
    assert_eq!(with(chunk(b"ABCD", b"a")), Err(DecodeError::BadHeader));
    assert_eq!(with(ihdr(4, 4, 8, 0, 0)), Err(DecodeError::BadHeader));
    assert_eq!(with(chunk(b"IEND", b"")), Err(DecodeError::NoPixels));
}

#[test]
fn the_pixels_end_with_the_first_broken_or_other_chunk() {
    let zlib = zlib(&GRAY);
    // The first part ends in the third row: 2 + 5 + 12.
    let (a, b) = zlib.split_at(19);
    let with = |chunks: &[Vec<u8>]| gray_rows(&file(&[&[ihdr(4, 4, 8, 0, 0)], chunks].concat()));
    let (first, second) = (chunk(b"IDAT", a), chunk(b"IDAT", b));
    let empty = chunk(b"IDAT", b"");
    assert_eq!(with(&[first.clone(), empty.clone(), second.clone(), empty]), Ok(4));
    assert_eq!(with(&[first.clone(), chunk(b"tEXt", b"a\0b"), second.clone()]), Ok(2));
    assert_eq!(with(&[first.clone(), chunk(b"ABCD", b""), second.clone()]), Ok(2));
    // What a chunk with a wrong CRC holds is still used.
    assert_eq!(with(&[chunk_with_crc(b"IDAT", a, 1), second.clone()]), Ok(2));
    assert_eq!(with(&[first.clone(), chunk_with_crc(b"IDAT", b, 1)]), Ok(4));
    assert_eq!(with(&[first, second, chunk(b"ABCD", b"")]), Ok(4));
    assert_eq!(with(&[]), Err(DecodeError::NoPixels));
}

#[test]
fn broken_zlib_streams() {
    let with = |zlib: &[u8]| gray_rows(&file(&[ihdr(4, 4, 8, 0, 0), chunk(b"IDAT", zlib)]));
    let good = zlib(&GRAY);
    let len = good.len();
    assert_eq!(with(&[&good[..len - 4], &[0; 4]].concat()), Ok(4));
    assert_eq!(with(&good[..len - 4]), Ok(4));
    assert_eq!(with(&[&good[..], b"junk"].concat()), Ok(4));
    assert_eq!(with(&zlib(&[&GRAY[..], &[9; 50]].concat())), Ok(4));
    // Ends of the stream: after a row, before the end of the first one, and without anything.
    assert_eq!(with(&zlib(&GRAY[..5])), Ok(1));
    for end in [0, 1, 4] {
        assert_eq!(with(&zlib(&GRAY[..end])), Err(DecodeError::NoPixels));
    }
    assert_eq!(with(&[&[0x78, 0x01], &stored(&GRAY[..17])[..], &[7]].concat()), Ok(3));

    // A small window is fine. The others are: one of 64 KiB, method 7, a dictionary, a wrong check.
    assert_eq!(with(&[&[0x08, 0x1D], &good[2..]].concat()), Ok(4));
    for head in [[0x88, 0x1C], [0x77, 0x09], [0x78, 0x20], [0x78, 0x02]] {
        assert_eq!(head[0] == 0x78 && head[1] == 2, u16::from_be_bytes(head) % 31 != 0);
        assert_eq!(with(&[&head, &good[2..]].concat()), Err(DecodeError::NoPixels));
    }
    assert_eq!(with(&[0x78]), Err(DecodeError::NoPixels));
}

#[test]
fn ties_of_the_paeth_filter() {
    // Left, up and corner, where the corner is as near as the one that has to win.
    for (left, up, corner, want) in [(11_u8, 8, 10, 8), (8, 11, 10, 8)] {
        // The first pixel of a row is predicted from the one above it.
        let raw = [0, corner, up, 4, left.wrapping_sub(corner), 0];
        let png = file(&[ihdr(2, 2, 8, 0, 0), chunk(b"IDAT", &zlib(&raw))]);
        assert_eq!(pixels(&png)[3][0], want);
    }
}

#[test]
fn unknown_filters() {
    for (row, want) in [(0, Err(DecodeError::NoPixels)), (1, Ok(1)), (3, Ok(3))] {
        let mut raw = GRAY;
        raw[row * 5] = 5;
        assert_eq!(gray_rows(&file(&[ihdr(4, 4, 8, 0, 0), chunk(b"IDAT", &zlib(&raw))])), want);
    }
}

#[test]
fn sizes_are_checked_first() {
    let png = read("rgb8.png");
    assert!(decode_rgba8(&png, 19 * 13).is_ok());
    assert_eq!(decode_rgba8(&png, 19 * 13 - 1), Err(DecodeError::TooLarge));

    let most = 0x7FFF_FFFF;
    for (width, height) in [(most, most), (most, 1), (1, most)] {
        for interlace in [0, 1] {
            // 16 bits, so that what they take overflows even 64 bits.
            let png = file(&[ihdr(width, height, 16, 6, interlace), chunk(b"IDAT", &zlib(&[0; 8]))]);
            assert_eq!(dimensions(&png), Some((width, height)));
            assert_eq!(decode_rgba8(&png, LIMIT), Err(DecodeError::TooLarge));
            let want = if width == height { DecodeError::TooLarge } else { DecodeError::NoPixels };
            assert_eq!(decode_rgba8(&png, u64::MAX), Err(want));
        }
    }
    // The RGBA would just fit in 63 bits, and the filtered rows are more than 64.
    let png = file(&[ihdr((1 << 30) + 1, most - 1, 16, 6, 0), chunk(b"IDAT", &zlib(&[0; 8]))]);
    assert_eq!(decode_rgba8(&png, u64::MAX), Err(DecodeError::TooLarge));
    // With 1 bit only the RGBA is too large for a `Vec`.
    let png = file(&[ihdr(most, most, 1, 0, 0), chunk(b"IDAT", &zlib(&[0; 8]))]);
    assert_eq!(decode_rgba8(&png, u64::MAX), Err(DecodeError::TooLarge));
}

#[test]
fn data_without_output_is_not_read_forever() {
    // 1 x 1 gray: two bytes are expected, so 65,540 are read.
    for (blocks, want) in [(13_000, Ok(vec![[7, 7, 7, 255]])), (13_200, Err(DecodeError::NoPixels))] {
        let stream = [vec![0x78, 0x01], stored(&[]).repeat(blocks), stored(&[0, 7])].concat();
        // Also if it comes in many parts.
        for part in [stream.len(), 1000] {
            let parts: Vec<Vec<u8>> = stream.chunks(part).map(|data: &[u8]| chunk(b"IDAT", data)).collect();
            let png = file(&[&[ihdr(1, 1, 8, 0, 0)], &parts[..]].concat());
            assert_eq!(decode(&png).map(|_| pixels(&png)), want);
        }
    }
}

#[test]
fn files_cut_at_every_byte() {
    for name in FIXTURES {
        let png = read(&format!("{name}.png"));
        let whole = decode(&png).unwrap().rgba;
        let mut rows = 0;
        for cut in 0..png.len() {
            match decode(&png[..cut]) {
                Ok(image) => {
                    // More bytes give more rows, and those that are missing are transparent.
                    while rows < 13 && image.rgba[..(rows + 1) * 76] == whole[..(rows + 1) * 76] {
                        rows += 1;
                    }
                    assert!(image.rgba[..rows * 76] == whole[..rows * 76], "{name} cut at {cut}");
                    assert!(image.rgba[rows * 76..].iter().all(|&v| v == 0), "{name} cut at {cut}");
                }
                Err(_) => assert_eq!(rows, 0, "{name} cut at {cut}"),
            }
        }
        assert_eq!(rows, 13, "{name}: without the end of IEND all is there");

        let png = read(&format!("{name}-interlaced.png"));
        for cut in 0..png.len() {
            let _ = decode(&png[..cut]);
        }
    }
}

#[test]
fn every_bit_flipped() {
    for name in FIXTURES {
        for variant in ["", "-interlaced"] {
            let mut png = read(&format!("{name}{variant}.png"));
            assert!(png.len() <= 1024);
            for at in 0..png.len() {
                for bit in 0..8 {
                    png[at] ^= 1 << bit;
                    let _ = decode(&png);
                    png[at] ^= 1 << bit;
                }
            }
        }
    }
}

#[test]
fn chunk_lengths_beyond_the_file() {
    for name in ["palette4trns", "rgba8-idat"] {
        let png = read(&format!("{name}.png"));
        let whole = decode(&png);
        let mut at = 8;
        while at < png.len() {
            let len = u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]) as usize;
            let mut broken = png.clone();
            broken[at..at + 4].fill(0xFF);
            let got = decode(&broken);
            match &png[at + 4..at + 8] {
                b"IHDR" | b"PLTE" => assert_eq!(got, Err(DecodeError::BadHeader)),
                b"tRNS" => assert_eq!(got, Err(DecodeError::NoPixels)),
                b"IEND" => assert!(got == whole),
                // The next chunks are then read as data.
                _ => {}
            }
            at += len + 12;
        }
    }
}

#[test]
fn random_bytes() {
    let mut state = 1_u32;
    let mut byte = || {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (state >> 24) as u8
    };
    let combinations = [(0, 1), (0, 16), (2, 8), (3, 2), (4, 8), (6, 16)];
    for i in 0..10_000 {
        let noise: Vec<u8> = (0..byte()).map(|_| byte()).collect();
        let (color, depth) = combinations[i % 6];
        let header = ihdr(1 + byte() as u32 % 20, 1 + byte() as u32 % 20, depth, color, byte() % 2);
        let palette = chunk(b"PLTE", &[1, 2, 3, 4, 5, 6]);
        let png = match i % 5 {
            0 => noise,
            1 => [SIGNATURE, &noise].concat(),
            2 => [SIGNATURE, &header, &noise].concat(),
            3 => file(&[header, palette, chunk(b"IDAT", &[&[0x78, 0x01], &noise[..]].concat())]),
            // Random rows, most of them with a filter that exists.
            _ => file(&[header, palette, chunk(b"IDAT", &zlib(&noise.iter().map(|v| v % 5).collect::<Vec<u8>>()))]),
        };
        let _ = decode(&png);
    }
}
