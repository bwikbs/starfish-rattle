use starfish_inflate::inflate;
use starfish_jpeg::{DecodeError, Image, decode_rgba8, dimensions};

/// Low, since a flipped bit can ask for a lot of pixels.
const LIMIT: u64 = 1_000_000;

const FIXTURES: [&str; 7] = ["ycc444", "ycc422", "ycc420", "ycc420-restart", "gray", "cmyk", "small"];

fn read(name: &str) -> Vec<u8> {
    let path = format!("{}/../../tests/fixtures/images/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(path).expect("the images are in the repository")
}

fn decode(jpeg: &[u8]) -> Result<Image, DecodeError> {
    let result = decode_rgba8(jpeg, LIMIT);
    if let Ok(image) = &result {
        assert_eq!(dimensions(jpeg), Some((image.width, image.height)));
        assert_eq!(image.rgba.len(), image.width as usize * image.height as usize * 4);
        assert!(image.rgba.chunks_exact(4).all(|p| p[3] == 255));
    }
    result
}

/// The colors of a row, without alpha.
fn row(image: &Image, y: usize) -> Vec<[u8; 3]> {
    let width = image.width as usize;
    image.rgba[y * width * 4..][..width * 4].chunks_exact(4).map(|p| [p[0], p[1], p[2]]).collect()
}

// --- A writer of small files ---

fn segment(marker: u8, body: &[u8]) -> Vec<u8> {
    [&[0xFF, marker], &(body.len() as u16 + 2).to_be_bytes()[..], body].concat()
}

/// `components` are id and sampling factors.
fn frame(width: u16, height: u16, components: &[(u8, u8)]) -> Vec<u8> {
    let mut body = [&[8], &height.to_be_bytes()[..], &width.to_be_bytes(), &[components.len() as u8]].concat();
    for (id, factors) in components {
        body.extend_from_slice(&[*id, *factors, 0]);
    }
    segment(0xC0, &body)
}

/// Quantization by 8, so that a DC of 1 is a sample of 1.
fn dqt() -> Vec<u8> {
    segment(0xDB, &[&[0][..], &[8; 64]].concat())
}

/// The code of a DC size is that number in 4 bits. In the AC table `00` is the end of the block and `01` a size of 1.
fn dht() -> Vec<u8> {
    let dc = [&[0, 0, 0, 0, 12], &[0; 12][..], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]].concat();
    let ac = [&[0x10, 0, 2], &[0; 14][..], &[0x00, 0x01]].concat();
    segment(0xC4, &[dc, ac].concat())
}

fn sos(ids: &[u8]) -> Vec<u8> {
    let mut body = vec![ids.len() as u8];
    for id in ids {
        body.extend_from_slice(&[*id, 0]);
    }
    segment(0xDA, &[&body[..], &[0, 63, 0]].concat())
}

/// Flat blocks. The values are the differences to the one before.
fn blocks(differences: &[i32]) -> Vec<u8> {
    let mut bits = String::new();
    for &d in differences {
        let size = 32 - d.unsigned_abs().leading_zeros() as usize;
        bits += &format!("{size:04b}");
        if size != 0 {
            let value = if d < 0 { d + (1 << size) - 1 } else { d };
            bits += &format!("{value:0size$b}");
        }
        bits += "00";
    }
    entropy(&bits)
}

fn entropy(bits: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for byte in bits.as_bytes().chunks(8) {
        let value = (0..8).fold(0, |all, i| all << 1 | u8::from(byte.get(i) != Some(&b'0')));
        out.push(value);
        if value == 0xFF {
            out.push(0);
        }
    }
    out
}

fn file(parts: &[Vec<u8>]) -> Vec<u8> {
    [&[0xFF, 0xD8], &parts.concat()[..], &[0xFF, 0xD9]].concat()
}

/// Makes three components red, green and blue.
fn adobe(transform: u8) -> Vec<u8> {
    segment(0xEE, &[&b"Adobe\0\x64\0\0\0\0"[..], &[transform]].concat())
}

const RGB: [(u8, u8); 3] = [(1, 0x11), (2, 0x11), (3, 0x11)];

/// The differences for a component with these samples.
fn differences(samples: &[i32]) -> Vec<i32> {
    let mut last = 128;
    samples.iter().map(|&s| s - std::mem::replace(&mut last, s)).collect()
}

/// A row of flat 8 x 8 blocks of gray, one after another in `data`.
fn gray(count: u16, extra: Vec<u8>, data: Vec<u8>) -> Vec<u8> {
    file(&[extra, dqt(), dht(), frame(count * 8, 8, &[(1, 0x11)]), sos(&[1]), data])
}

/// The samples of the blocks of such a file.
fn grays(jpeg: &[u8]) -> Vec<u8> {
    row(&decode(jpeg).unwrap(), 0).iter().step_by(8).map(|p| p[0]).collect()
}

// --- Files of an encoder ---

#[test]
fn the_same_pixels_as_libjpeg() {
    for name in FIXTURES {
        let image = decode(&read(&format!("{name}.jpg"))).unwrap();
        let want = inflate(&read(&format!("{}.rgba.z", name.trim_end_matches("-restart")))[2..], usize::MAX).data;
        assert_eq!((image.width, image.height), if name == "small" { (17, 9) } else { (67, 45) });
        // PIL rounds the inks otherwise than Chrome.
        let far = if name == "cmyk" { 1 } else { 0 };
        assert_eq!(image.rgba.len(), want.len());
        assert!(image.rgba.iter().zip(&want).all(|(&a, &b)| a.abs_diff(b) <= far), "{name}");
    }
}

#[test]
fn progressive_files_are_known_but_not_decoded() {
    for name in ["ycc444", "ycc422", "ycc420", "gray", "cmyk"] {
        let jpeg = read(&format!("{name}-progressive.jpg"));
        assert_eq!(dimensions(&jpeg), Some((67, 45)));
        assert_eq!(decode(&jpeg), Err(DecodeError::Unsupported));
    }
}

#[test]
fn values_that_are_too_large() {
    // The first quantization table with 255 everywhere. The sum is that of the pixels of libjpeg-turbo 2.1.5.
    let mut jpeg = read("gray.jpg");
    let at = jpeg.windows(2).position(|w: &[u8]| w == [0xFF, 0xDB]).unwrap();
    jpeg[at + 5..at + 69].fill(255);
    let sum = decode(&jpeg).unwrap().rgba.iter().fold(1_u32, |sum, &v| sum.wrapping_mul(31).wrapping_add(v as u32));
    assert_eq!(sum, 435_035_221);
}

// --- Sampling ---

#[test]
fn ratios_without_a_filter() {
    // Red has all the samples and the others one for each MCU, of which there are 2 x 2.
    for (h, v) in [(1, 1), (3, 1), (1, 3), (4, 1), (1, 4), (4, 2), (2, 4), (3, 2)] {
        let mut mcus = Vec::new();
        let mut last = [128; 3];
        for mcu in 0..4 {
            for block in 0..h * v {
                mcus.push(10 + mcu * 20 + block * 2 - std::mem::replace(&mut last[0], 10 + mcu * 20 + block * 2));
            }
            for i in 1..3 {
                let sample = 50 * i + mcu * 9;
                mcus.push(sample - std::mem::replace(&mut last[i as usize], sample));
            }
        }
        let components = [(1, (h << 4 | v) as u8), (2, 0x11), (3, 0x11)];
        let (width, height) = (h * 16 - 3, v * 16 - 5);
        let header = frame(width as u16, height as u16, &components);
        let image = decode(&file(&[adobe(0), dqt(), dht(), header, sos(&[1, 2, 3]), blocks(&mcus)])).unwrap();
        for y in 0..height {
            for (x, pixel) in (0..).zip(row(&image, y as usize)) {
                let mcu = x / (h * 8) + y / (v * 8) * 2;
                let block = x / 8 % h + y / 8 % v * h;
                let want = [10 + mcu * 20 + block * 2, 50 + mcu * 9, 100 + mcu * 9].map(|v| v as u8);
                assert_eq!(pixel, want, "{h} x {v}: {x}, {y}");
            }
        }
    }
}

#[test]
fn triangle_filters() {
    // Green is 100 and 203 in the first row of MCUs, and 50 and 0 in the second one.
    let green = |factors: u8| {
        let mut data = Vec::new();
        for sample in differences(&[100, 203, 50, 0]) {
            let red = (factors >> 4) * (factors & 15);
            data.extend(vec![0; red as usize]);
            data.extend([sample, 0]);
        }
        let (h, v) = ((factors >> 4) as u16, (factors & 15) as u16);
        let header = frame(16 * h, 16 * v, &[(1, factors), (2, 0x11), (3, 0x11)]);
        decode(&file(&[adobe(0), dqt(), dht(), header, sos(&[1, 2, 3]), blocks(&data)])).unwrap()
    };
    let at = |image: &Image, x: usize, y: usize| row(image, y)[x][1] as u32;

    // 3/4 of the near and 1/4 of the far sample. A half is added on one side and less than that on the other.
    let wide = green(0x21);
    assert_eq!([14, 15, 16, 17].map(|x| at(&wide, x, 0)), [100, (300 + 203 + 2) / 4, (609 + 100 + 1) / 4, 203]);
    assert_eq!([0, 31].map(|x| at(&wide, x, 15)), [50, 0]);
    let high = green(0x12);
    assert_eq!([14, 15, 16, 17].map(|y| at(&high, 0, y)), [100, (300 + 50 + 2) / 4, (150 + 100 + 1) / 4, 50]);
    let both = green(0x22);
    let (upper, lower) = ([300 + 50, 609], [150 + 100, 203]);
    assert_eq!(at(&both, 15, 15), (3 * upper[0] + upper[1] + 7) / 16);
    assert_eq!(at(&both, 16, 15), (3 * upper[1] + upper[0] + 8) / 16);
    assert_eq!(at(&both, 15, 16), (3 * lower[0] + lower[1] + 7) / 16);
    assert_eq!(at(&both, 16, 16), (3 * lower[1] + lower[0] + 8) / 16);
    assert_eq!([(0, 0), (31, 0), (0, 31), (31, 31)].map(|(x, y)| at(&both, x, y)), [100, 203, 50, 0]);
}

#[test]
fn two_columns_of_samples_are_not_filtered() {
    // Green falls from left to right. Its first AC value is -1 times 255.
    for factors in [0x21, 0x22] {
        let bits = "000000".repeat(if factors == 0x21 { 2 } else { 4 }) + "0000" + "010" + "00" + "000000";
        let mut quant = [8; 64];
        quant[1] = 255;
        let show = |width: u16| {
            let header = frame(width, 8, &[(1, factors), (2, 0x11), (3, 0x11)]);
            let dqt = segment(0xDB, &[&[0][..], &quant].concat());
            let jpeg = file(&[adobe(0), dqt, dht(), header, sos(&[1, 2, 3]), entropy(&bits)]);
            row(&decode(&jpeg).unwrap(), 0).iter().map(|p| p[1]).collect::<Vec<u8>>()
        };
        let (narrow, wide) = (show(4), show(5));
        assert!(narrow[0] == narrow[1] && narrow[1] != narrow[2] && narrow[2] == narrow[3]);
        assert!(wide[0] != wide[1] && wide[1] != wide[2] && wide[2] != wide[3]);
    }
}

#[test]
fn ratios_that_are_no_whole_number() {
    for factors in [[0x31, 0x21, 0x11], [0x13, 0x12, 0x11], [0x41, 0x31, 0x11], [0x21, 0x31, 0x31]] {
        let header = frame(8, 8, &[(1, factors[0]), (2, factors[1]), (3, factors[2])]);
        let jpeg = file(&[dqt(), dht(), header, sos(&[1, 2, 3]), blocks(&[0; 12])]);
        assert_eq!(decode(&jpeg), Err(DecodeError::Unsupported));
    }
}

#[test]
fn components_in_their_own_scans() {
    // 17 x 9 pixels: an MCU of 2 x 2 blocks has more of them than a scan of only this component.
    let components = [(1, 0x22), (2, 0x11), (3, 0x11)];
    let (red, green, blue) = ([10, 20, 30, 40, 50, 60], [70, 80], [90, 100]);
    let together: Vec<i32> = {
        let r = differences(&[10, 20, 40, 50, 30, 30, 60, 60]);
        let (g, b) = (differences(&green), differences(&blue));
        [&r[..4], &g[..1], &b[..1], &r[4..], &g[1..], &b[1..]].concat()
    };
    let head = [adobe(0), dqt(), dht(), frame(17, 9, &components)].concat();
    let want = decode(&file(&[head.clone(), sos(&[1, 2, 3]), blocks(&together)])).unwrap();
    assert_eq!(row(&want, 8)[..17].iter().step_by(8).map(|p| p[0]).collect::<Vec<u8>>(), [40, 50, 60]);

    let scan = |id: u8, samples: &[i32]| [sos(&[id]), blocks(&differences(samples))].concat();
    let apart = [head.clone(), scan(3, &blue), scan(1, &red), scan(2, &green)];
    assert!(decode(&file(&apart)).unwrap() == want);
    // Two together, in another order than in the frame.
    let (g, b) = (differences(&green), differences(&blue));
    let pair = [sos(&[3, 2]), blocks(&[b[0], g[0], b[1], g[1]])].concat();
    assert!(decode(&file(&[head.clone(), pair, scan(1, &red)])).unwrap() == want);
    // Without blue it is gray.
    let image = decode(&file(&[head, scan(1, &red), scan(2, &green)])).unwrap();
    assert_eq!(row(&image, 0)[0], [10, 70, 128]);

    // The factors of a single component mean nothing.
    for factors in [0x22, 0x31, 0x44] {
        let header = frame(17, 9, &[(1, factors)]);
        let image = decode(&file(&[dqt(), dht(), header, sos(&[1]), blocks(&differences(&red))])).unwrap();
        assert_eq!([row(&image, 0)[16], row(&image, 8)[0]], [[30; 3], [40; 3]]);
    }
}

#[test]
fn at_most_ten_blocks_in_an_mcu() {
    for (factors, good) in [([0x22, 0x22, 0x12], true), ([0x42, 0x21, 0x11], false)] {
        let header = frame(8, 8, &[(1, factors[0]), (2, factors[1]), (3, factors[2])]);
        let jpeg = |ids: &[u8]| file(&[dqt(), dht(), header.clone(), sos(ids), blocks(&[0; 12])]);
        assert_eq!(decode(&jpeg(&[1, 2, 3])).is_ok(), good);
        assert!(decode(&jpeg(&[1])).is_ok());
    }
}

// --- Colors ---

#[test]
fn kinds_of_color() {
    let jfif = || segment(0xE0, b"JFIF\0\x01\x02\0\0\x01\0\x01\0\0");
    let show = |extra: Vec<u8>, ids: &[u8], samples: &[i32]| {
        let components: Vec<(u8, u8)> = ids.iter().map(|&id| (id, 0x11)).collect();
        let data: Vec<i32> = samples.iter().map(|v| v - 128).collect();
        row(&decode(&file(&[extra, dqt(), dht(), frame(8, 8, &components), sos(ids), blocks(&data)])).unwrap(), 0)[0]
    };
    let samples = [100, 138, 118];
    // 100 - 14.02, 100 - 3.44 + 7.14, 100 + 17.72.
    let (ycc, rgb) = ([86, 104, 118], [100, 138, 118]);
    for (extra, ids, want) in [
        (vec![], b"\x01\x02\x03", ycc),
        (vec![], b"RGB", rgb),
        (vec![], b"\0\0\0", ycc),
        (jfif(), b"RGB", ycc),
        (adobe(0), b"\x01\x02\x03", rgb),
        (adobe(1), b"RGB", ycc),
        (adobe(2), b"\x01\x02\x03", ycc),
        ([jfif(), adobe(0)].concat(), b"\x01\x02\x03", ycc),
        // Not what it says it is.
        (segment(0xEE, b"Adobe\0\x64\0\0\0\0"), b"\x01\x02\x03", ycc),
        (segment(0xE0, b"JFIF\0"), b"RGB", rgb),
    ] {
        assert_eq!(show(extra, ids, &samples), want);
    }

    // Both are inverted: 0 is full ink. The product with black is rounded down.
    let ids = b"\x01\x02\x03\x04";
    let cmyk = [100 * 200 / 255, 138 * 200 / 255, 118 * 200 / 255];
    let ycck = [(255 - 86) * 200 / 255, (255 - 104) * 200 / 255, (255 - 118) * 200 / 255];
    for (extra, want) in [(vec![], cmyk), (jfif(), cmyk), (adobe(0), cmyk), (adobe(1), ycck), (adobe(2), ycck)] {
        assert_eq!(show(extra, ids, &[100, 138, 118, 200]), want.map(|v: u32| v as u8));
    }
}

// --- Restarts ---

/// Eight blocks, each its own interval, with these markers between them.
fn restarts(markers: &[&[u8]]) -> Vec<u8> {
    let mut data = Vec::new();
    for (i, sample) in [10, 20, 30, 40, 50, 60, 70, 80, 90, 100].into_iter().enumerate() {
        data.extend(blocks(&[sample - 128]));
        data.extend_from_slice(markers.get(i).unwrap_or(&&[][..]));
    }
    gray(10, segment(0xDD, &[0, 1]), data)
}

#[test]
fn restart_markers() {
    let good: Vec<[u8; 2]> = (0..9).map(|i| [0xFF, 0xD0 + i % 8]).collect();
    let with = |change: &[(usize, &[u8])]| {
        let mut markers: Vec<&[u8]> = good.iter().map(|m| &m[..]).collect();
        for (at, marker) in change {
            markers[*at] = marker;
        }
        grays(&restarts(&markers))
    };
    let all = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
    assert_eq!(with(&[]), all);
    // Fill bytes, junk, a marker that does not exist, and one that is too far away to be of another interval.
    for marker in [&[0xFF, 0xFF, 0xFF, 0xD2][..], &[7, 0xFF, 0, 0xFF, 0xD2], &[0xFF, 0x05, 0xFF, 0xD2], &[0xFF, 0xD6]] {
        assert_eq!(with(&[(2, marker)]), all);
    }
    // An old one is skipped together with the data behind it, so that the next one is in its place.
    for old in [0xD0, 0xD1] {
        let shown = with(&[(2, &[0xFF, old])]);
        assert_eq!((&shown[..3], shown[3], &shown[4..]), (&all[..3], 128, &all[4..]));
    }
    // The markers 2 and 3 are lost, and nothing comes to a wrong place.
    let lost = with(&[(2, &[]), (3, &[])]);
    assert_eq!((&lost[..3], &lost[5..]), (&all[..3], &all[5..]));
    // Another segment ends the scan.
    let ended = with(&[(4, &[0xFF, 0xFE, 0, 2])]);
    assert_eq!((&ended[..5], &ended[6..]), (&all[..5], &[128; 4][..]));

    // More intervals than the file has, and an interval of 0 for none.
    assert_eq!(grays(&gray(2, segment(0xDD, &[0xFF, 0xFF]), blocks(&[1, 1]))), [129, 130]);
    let off = [segment(0xDD, &[0, 1]), segment(0xDD, &[0, 0])].concat();
    assert_eq!(grays(&gray(2, off, blocks(&[1, 1]))), [129, 130]);
}

#[test]
fn one_block_of_zeros_after_the_data() {
    // A bit of 0 is a DC size of 1 and a second one the value -1. The data are two blocks of 4 bits.
    let dc = segment(0xC4, &[&[0, 1], &[0; 15][..], &[1]].concat());
    for (interval, want) in [(0, [129, 130, 129, 128]), (2, [129, 130, 127, 128]), (1, [129, 127, 128, 128])] {
        let head = [dqt(), dht(), dc.clone(), segment(0xDD, &[0, interval]), frame(32, 8, &[(1, 0x11)])].concat();
        assert_eq!(grays(&file(&[head, sos(&[1]), entropy("01000100")])), want);
    }
}

// --- Tables and headers ---

#[test]
fn quantization_tables() {
    let show = |tables: &[Vec<u8>]| {
        let jpeg = file(&[tables.concat(), dht(), frame(8, 8, &[(1, 0x11)]), sos(&[1]), blocks(&[2])]);
        decode(&jpeg).map(|image| row(&image, 0)[0][0])
    };
    let table = |head: u8, value: &[u8]| [&[head][..], &value.repeat(64)].concat();
    assert_eq!(show(&[segment(0xDB, &table(0, &[80]))]), Ok(148));
    assert_eq!(show(&[segment(0xDB, &table(0x10, &[1, 0x40]))]), Ok(208));
    // 11000 is too much, and what the first pass makes of it wraps around.
    let jpeg = file(&[segment(0xDB, &table(0, &[100])), dht(), frame(8, 8, &[(1, 0x11)]), sos(&[1]), blocks(&[110])]);
    assert_eq!(grays(&jpeg), [0]);
    // Several in one segment, and the last one of a number counts.
    let two = [table(0, &[80]), table(3, &[1]), table(0x10, &[0, 160])].concat();
    assert_eq!(show(&[segment(0xDB, &two)]), Ok(168));
    for broken in [vec![], segment(0xDB, &table(1, &[8])), segment(0xDB, &table(4, &[8])), segment(0xDB, &table(0x20, &[8]))]
    {
        assert_eq!(show(&[broken]), Err(DecodeError::BadHeader));
    }
    assert_eq!(show(&[segment(0xDB, &table(0, &[8])[..64])]), Err(DecodeError::BadHeader));
}

#[test]
fn a_component_keeps_its_quantization_table() {
    let halves = segment(0xDB, &[&[0][..], &[4; 64]].concat());
    let head = [adobe(0), dqt(), dht(), frame(8, 8, &RGB)].concat();
    let scan = |id: u8| [sos(&[id]), blocks(&[40])].concat();
    let jpeg = file(&[head, scan(1), halves, sos(&[1, 2, 3]), blocks(&[40; 3])]);
    assert_eq!(row(&decode(&jpeg).unwrap(), 0)[0], [168, 148, 148]);
}

#[test]
fn huffman_tables() {
    let show = |tables: &[Vec<u8>], bits: &str| {
        let jpeg = file(&[dqt(), tables.concat(), frame(8, 8, &[(1, 0x11)]), sos(&[1]), entropy(bits)]);
        decode(&jpeg).map(|image| row(&image, 0)[0][0])
    };
    let table = |head: u8, counts: &[u8], values: &[u8]| {
        let mut all = [0; 16];
        all[..counts.len()].copy_from_slice(counts);
        segment(0xC4, &[&[head], &all[..], values].concat())
    };
    // One code of each length, 0, 10, 110.., with the size 3 for that of 16 bits.
    let long = |head: u8, last: u8| table(head, &[1; 16], &[[0; 15].as_slice(), &[last]].concat());
    let ones = "1".repeat(15);
    assert_eq!(show(&[dht(), long(0, 3)], &format!("{ones}010100")), Ok(133));
    // No code has 16 ones. It takes 17 bits and means 0. Then comes an AC value.
    assert_eq!(show(&[dht(), long(0, 3)], &format!("{ones}1101100")), Ok(129));

    let bad = Err(DecodeError::BadHeader);
    assert_eq!(show(&[], "0"), bad);
    assert_eq!(show(&[table(0, &[1], &[0])], "0"), bad);
    assert_eq!(show(&[table(0x10, &[1], &[0])], "0"), bad);
    for broken in [
        // More codes than there are, and one of only 1s.
        table(0, &[3], &[0, 0, 0]),
        table(0, &[2], &[0, 0]),
        table(0, &[1, 2], &[0, 0, 0]),
        table(0, &[0, 0, 0, 0, 0, 0, 0, 255, 255], &[0; 510]),
        // Less values than codes, a difference of 16 bits, and numbers that do not exist.
        table(0, &[0, 3], &[0, 0]),
        table(0, &[1], &[16]),
        table(4, &[1], &[0]),
        table(0x20, &[1], &[0]),
        segment(0xC4, &[0, 1, 0]),
    ] {
        assert_eq!(show(&[dht(), broken], "0"), bad);
    }
}

#[test]
fn runs_beyond_the_end_of_a_block() {
    // 0 is a run of 15 and a value, 10 a run of 16. Then the next block starts.
    let ac = segment(0xC4, &[&[0x10, 1, 1], &[0; 14][..], &[0xF1, 0xF0]].concat());
    for run in ["01010101", "10101010", "10101001"] {
        let bits = ["0000", run, "001011", run].concat();
        let jpeg = gray(2, vec![], entropy(&bits));
        // After the tables of `gray`.
        let at = jpeg.windows(2).position(|w: &[u8]| w == [0xFF, 0xC0]).unwrap();
        let image = decode(&[&jpeg[..at], &ac, &jpeg[at..]].concat()).unwrap();
        let mean = |x: usize| row(&image, 0)[x..x + 8].iter().map(|p| p[0] as u32).sum::<u32>() / 8;
        assert!(mean(0).abs_diff(128) <= 1 && mean(8).abs_diff(131) <= 1, "{run}: {}, {}", mean(0), mean(8));
    }
}

#[test]
fn broken_frames() {
    let with = |header: Vec<u8>| {
        let jpeg = file(&[dqt(), dht(), header, sos(&[1]), blocks(&[1, 2, 3, 4])]);
        assert_eq!(dimensions(&jpeg).is_some(), decode(&jpeg).is_ok());
        decode(&jpeg).map(|_| ())
    };
    let one = [(1, 0x11)];
    assert_eq!(with(frame(8, 8, &one)), Ok(()));
    let mut extended = frame(8, 8, &one);
    extended[1] = 0xC1;
    assert_eq!(with(extended), Ok(()));

    let bad = Err(DecodeError::BadHeader);
    for broken in [
        frame(0, 8, &one),
        frame(8, 8, &[]),
        frame(8, 8, &[(1, 0x01)]),
        frame(8, 8, &[(1, 0x10)]),
        frame(8, 8, &[(1, 0x51)]),
        frame(8, 8, &[(1, 0x15)]),
        segment(0xC0, &[8, 0, 8, 0, 8]),
        segment(0xC0, &[8, 0, 8, 0, 8, 1, 1, 0x11]),
        segment(0xC0, &[8, 0, 8, 0, 8, 1, 1, 0x11, 0, 0]),
    ] {
        assert_eq!(with(broken), bad);
    }
    assert_eq!(with(vec![]), bad);
    let mut deep = frame(8, 8, &one);
    deep[4] = 12;
    for other in [deep, frame(8, 0, &one), frame(8, 8, &RGB[..2]), frame(8, 8, &[(1, 0x11); 5])] {
        assert_eq!(with(other), Err(DecodeError::Unsupported));
    }
    for marker in [0xC3, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xCB, 0xCD, 0xCE, 0xCF, 0xDE] {
        let mut other = frame(8, 8, &one);
        other[1] = marker;
        assert_eq!(with(other), Err(DecodeError::Unsupported));
    }
    let jpeg = file(&[dqt(), dht(), frame(8, 8, &one), frame(8, 8, &one), sos(&[1]), blocks(&[1])]);
    assert_eq!(decode(&jpeg), Err(DecodeError::BadHeader));

    let good = gray(1, vec![], blocks(&[1]));
    for start in [&b""[..], &[0xFF], &[0xFF, 0xD9], &[0, 0xFF, 0xD8]] {
        let jpeg = [start, &good[2..]].concat();
        let jpeg = if start.is_empty() { &[] } else { &jpeg[..] };
        assert_eq!((dimensions(jpeg), decode(jpeg)), (None, Err(DecodeError::NotJpeg)));
    }
}

#[test]
fn broken_scans() {
    let head = [adobe(0), dqt(), dht(), frame(8, 8, &RGB)].concat();
    let data = blocks(&[1, 2, 3]);
    let with = |header: Vec<u8>| decode(&file(&[head.clone(), header, data.clone()])).map(|image| row(&image, 0)[0]);
    assert_eq!(with(sos(&[1, 2, 3])), Ok([129, 130, 131]));
    // Junk between segments, and another scan after one of everything.
    assert_eq!(with([&[5, 0xFF, 0][..], &sos(&[1, 2, 3])].concat()), Ok([129, 130, 131]));
    assert_eq!(with([sos(&[1, 2, 3]), blocks(&[7, 8, 9]), sos(&[1, 2, 3])].concat()), Ok([135, 136, 137]));
    let bad = Err(DecodeError::BadHeader);
    for broken in [
        sos(&[]),
        sos(&[4]),
        sos(&[1, 1]),
        sos(&[1, 2, 3, 1]),
        segment(0xDA, &[1, 1, 0, 0, 63]),
        segment(0xDA, &[1, 1, 0x10, 0, 63, 0]),
        segment(0xDA, &[1, 1, 0x01, 0, 63, 0]),
        segment(0xDA, &[1, 1, 0x44, 0, 63, 0]),
        segment(0xDA, &[]),
    ] {
        assert_eq!(with(broken), bad);
    }
    // After a good scan the pixels are kept, and nothing behind the damage is read.
    for broken in [sos(&[4]), segment(0xDB, &[9]), frame(8, 8, &RGB), segment(0xC9, &[])] {
        let jpeg = file(&[head.clone(), sos(&[1]), blocks(&[1]), broken, sos(&[2]), blocks(&[2])]);
        assert_eq!(row(&decode(&jpeg).unwrap(), 0)[0], [129, 128, 128]);
    }
    // The end of the image or of the file before any data.
    for parts in [&[][..], &[sos(&[1])]] {
        let jpeg = file(&[&[head.clone()], parts].concat());
        assert_eq!(decode(&jpeg), Err(DecodeError::NoPixels));
        assert_eq!(decode(&jpeg[..jpeg.len() - 2]), Err(DecodeError::NoPixels));
    }
}

#[test]
fn only_scans_with_a_new_component_are_read() {
    let head = [adobe(0), dqt(), dht(), frame(8, 8, &RGB)].concat();
    let show = |scans: &[(&[u8], i32)]| {
        let scans = scans.iter().map(|(ids, value)| [sos(ids), blocks(&vec![*value; ids.len()])].concat());
        let jpeg = file(&[&[head.clone()], &scans.collect::<Vec<_>>()[..]].concat());
        row(&decode(&jpeg).unwrap(), 0)[0].map(|v| v - 128)
    };
    assert_eq!(show(&[(&[3], 3), (&[1], 1), (&[2], 2)]), [1, 2, 3]);
    // Again before, between and after the others.
    assert_eq!(show(&[(&[1], 1), (&[1], 9), (&[2], 2), (&[1], 9), (&[3], 3), (&[1], 9)]), [1, 2, 3]);
    assert_eq!(show(&[(&[1, 2], 1), (&[2, 1], 9), (&[3], 3)]), [1, 1, 3]);
    assert_eq!(show(&[(&[1], 1), (&[1], 9), (&[2], 2)]), [1, 2, 0]);
    // With a new one, all of a scan counts.
    assert_eq!(show(&[(&[1], 1), (&[1, 2, 3], 9)]), [9, 9, 9]);
}

#[test]
fn repeated_scans_take_no_time() {
    // Reading all of them would take minutes: each has 65,536 blocks to go through.
    let head = [adobe(0), dqt(), dht(), segment(0xDD, &[0, 1]), frame(2048, 2048, &RGB)].concat();
    let jpeg = file(&[head, [sos(&[1]), blocks(&[1])].concat().repeat(20_000), sos(&[2]), blocks(&[2])]);
    let image = decode_rgba8(&jpeg, 2048 * 2048).unwrap();
    assert_eq!(row(&image, 0)[0], [129, 130, 128]);
}

#[test]
fn sizes_are_checked_first() {
    let jpeg = read("small.jpg");
    assert!(decode_rgba8(&jpeg, 17 * 9).is_ok());
    assert_eq!(decode_rgba8(&jpeg, 17 * 9 - 1), Err(DecodeError::TooLarge));
    // Also before it says that it cannot decode them.
    assert_eq!(decode_rgba8(&read("small-progressive.jpg"), 17 * 9 - 1), Err(DecodeError::TooLarge));

    let with = |width: u16, height: u16, limit: u64| {
        let jpeg = file(&[dqt(), dht(), frame(width, height, &[(1, 0x44)]), sos(&[1]), blocks(&[1])]);
        assert_eq!(dimensions(&jpeg), Some((width as u32, height as u32)));
        decode_rgba8(&jpeg, limit).map(|image| image.rgba.len())
    };
    assert_eq!(with(65535, 65535, 40_000_000), Err(DecodeError::TooLarge));
    assert_eq!(with(65535, 65535, 65535 * 65535 - 1), Err(DecodeError::TooLarge));
    assert_eq!(with(65535, 1, 65535), Ok(65535 * 4));
    assert_eq!(with(1, 65535, 65535), Ok(65535 * 4));
}

// --- Damage ---

#[test]
fn a_lot_of_fill_bytes() {
    // Counting them again for every bit that is missing would take minutes.
    for end in [&[][..], &[0xD9], &[0]] {
        let jpeg = gray(9, vec![], [&[0xFF; 10_000_000], end].concat());
        assert_eq!(decode(&jpeg[..jpeg.len() - 2]).unwrap().rgba.len(), 72 * 8 * 4);
    }
}

#[test]
fn files_cut_at_every_byte() {
    for name in FIXTURES {
        let jpeg = read(&format!("{name}.jpg"));
        let whole = decode(&jpeg).unwrap().rgba;
        let width = whole.len() / if name == "small" { 9 } else { 45 };
        let mut rows = 0;
        for cut in 0..jpeg.len() {
            match decode(&jpeg[..cut]) {
                Ok(image) => {
                    let same = image.rgba.chunks_exact(width).zip(whole.chunks_exact(width)).take_while(|(a, b)| a == b);
                    let now = same.count();
                    assert!(now >= rows, "{name} cut at {cut}: {now} rows after {rows}");
                    rows = now;
                }
                Err(_) => assert_eq!(rows, 0, "{name} cut at {cut}"),
            }
        }
        assert!(decode(&jpeg[..jpeg.len() - 2]).unwrap().rgba == whole, "{name} without the end marker");
    }
}

#[test]
fn every_bit_flipped() {
    for name in ["small", "gray", "small-progressive", "gray-progressive"] {
        let mut jpeg = read(&format!("{name}.jpg"));
        assert!(jpeg.len() <= 1024);
        for at in 0..jpeg.len() {
            for bit in 0..8 {
                jpeg[at] ^= 1 << bit;
                let _ = decode(&jpeg);
                jpeg[at] ^= 1 << bit;
            }
        }
    }
}

#[test]
fn sizes_and_lengths_at_their_limits() {
    for name in FIXTURES {
        let jpeg = read(&format!("{name}.jpg"));
        let mut at = 2;
        while jpeg[at + 1] != 0xDA {
            let len = u16::from_be_bytes([jpeg[at + 2], jpeg[at + 3]]) as usize;
            let places: &[usize] = if jpeg[at + 1] == 0xC0 { &[2, 5, 7] } else { &[2] };
            for place in places {
                for value in [0, 1, 2, 3, 0x7FFF, 0xFFFF_u16] {
                    let mut broken = jpeg.clone();
                    broken[at + place..at + place + 2].copy_from_slice(&value.to_be_bytes());
                    let _ = decode(&broken);
                }
            }
            at += 2 + len;
        }
    }
}

#[test]
fn random_bytes() {
    let mut state = 1_u32;
    let mut next = || {
        state = state.wrapping_mul(1103515245).wrapping_add(12345);
        (state >> 24) as u8
    };
    let heads = ["ycc420-restart", "cmyk"].map(|name| {
        let jpeg = read(&format!("{name}.jpg"));
        let sos = jpeg.windows(2).position(|w: &[u8]| w == [0xFF, 0xDA]).unwrap();
        jpeg[..sos + 2 + jpeg[sos + 3] as usize].to_vec()
    });
    for round in 0..10_000 {
        // After the start, after a marker, and as the data of a scan.
        let mut jpeg = match round % 20 {
            0 => heads[round / 20 % 2].clone(),
            n if n % 2 == 0 => vec![0xFF, 0xD8, 0xFF, 0xC0 + next() % 32, 0, next() % 80],
            _ => vec![0xFF, 0xD8],
        };
        for _ in 0..next() {
            // Many markers.
            let byte = next();
            jpeg.push(if byte < 16 { 0xFF } else { byte });
        }
        let _ = decode(&jpeg);
    }
}
