// The streams of tool/brotli-vectors.py, which libbrotlidec agrees with, and the limits.

use starfish_brotli::decode;
use starfish_png::crc32;

/// The name and the bytes of each stream, and the length and the CRC-32 of what it gives if it is sound.
fn streams() -> Vec<(String, Vec<u8>, Option<(usize, u32)>)> {
    let path = format!("{}/../../tests/vectors/brotli.txt", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path).expect("the vectors are in the repository");
    let mut all = Vec::new();
    for line in text.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        let hex = words[1].trim_matches('-');
        let bytes = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect();
        let gives = words.get(3).map(|crc| (words[2].parse().unwrap(), u32::from_str_radix(crc, 16).unwrap()));
        all.push((words[0].to_string(), bytes, gives));
    }
    all
}

#[test]
fn sound_streams_give_their_data_and_others_nothing() {
    let all = streams();
    assert!(all.len() > 70);
    for (name, bytes, gives) in all {
        let got = decode(&bytes, 1 << 20).map(|out| (out.len(), crc32(&out)));
        assert_eq!(got, gives, "{name}");
    }
}

#[test]
fn a_stream_gives_as_much_as_the_limit_and_not_more() {
    for (name, bytes, gives) in streams() {
        if let Some((len, _)) = gives {
            assert!(decode(&bytes, len).is_some(), "{name}");
            assert!(len == 0 || decode(&bytes, len - 1).is_none(), "{name}");
        }
    }
}

#[test]
fn a_stream_that_is_cut_gives_nothing() {
    for (name, bytes, gives) in streams() {
        if gives.is_some() && bytes.len() < 1000 {
            for len in 0..bytes.len() {
                assert!(decode(&bytes[..len], 1 << 20).is_none(), "{name} cut at {len}");
            }
        }
    }
}

#[test]
fn what_is_after_a_stream_is_not_looked_at() {
    for (name, bytes, gives) in streams() {
        if gives.is_some() {
            let alone = decode(&bytes, 1 << 20);
            for more in [&[0][..], &[0; 100], &[0xFF; 9], &bytes] {
                assert!(decode(&[&bytes, more].concat(), 1 << 20) == alone, "{name} and {} bytes", more.len());
            }
        }
    }
}

#[test]
fn a_changed_byte_does_no_harm() {
    for (_, mut bytes, _) in streams() {
        for at in 0..bytes.len().min(200) {
            bytes[at] ^= 0x55;
            assert!(decode(&bytes, 5000).is_none_or(|out| out.len() <= 5000));
            bytes[at] ^= 0x55;
        }
    }
}

/// Writes a stream, the lowest bit of each byte first.
struct Writer {
    bytes: Vec<u8>,
    bits: usize,
}

impl Writer {
    fn put(&mut self, value: usize, n: usize) {
        for i in 0..n {
            if self.bits % 8 == 0 {
                self.bytes.push(0);
            }
            self.bytes[self.bits / 8] |= ((value >> i.min(63) & 1) as u8) << (self.bits % 8);
            self.bits += 1;
        }
    }

    /// A code for one or two symbols, which are 0 and 1. It has as many entries.
    fn code(&mut self, width: usize, symbols: usize) {
        self.put(1 | (symbols - 1) << 2, 4);
        self.put(0, width);
        if symbols == 2 {
            self.put(1, width);
        }
    }

    /// A meta-block that gives one byte, with 256 types of literals or one. Its code for literals has 1 or 2 entries.
    fn block(&mut self, types: usize, entries: usize) {
        // Not the last one, 4 nibbles, a length of 1, compressed.
        self.put(0, 1 + 2 + 16 + 1);
        if types == 256 {
            self.put(1 | 7 << 1 | 127 << 4, 11);
            self.code(9, 1);
            self.code(5, 1);
            self.put(0, 2);
        } else {
            self.put(0, 1);
        }
        self.put(0, 1 + 1 + 6 + 2 * types + 1 + 1);
        self.code(8, entries);
        // The command is one literal and a copy that has no meaning.
        self.put(1, 2 + 2);
        self.put(128 + 8, 10);
        self.code(6, 1);
        if entries == 2 {
            self.put(1, 1);
        }
    }
}

#[test]
fn the_tables_of_a_stream_have_a_limit() {
    // Both have 4 entries in the map of the distances and one in each of the other codes.
    let (large, small) = (64 * 256 + 4 + 2 + 3, 64 + 4 + 3);
    // What it may give, and the entries that it may make for that.
    for (gives, limit) in [(1000, (1 << 17) + 3 * 1000), (100_000, (1 << 17) + 3 * 100_000), (usize::MAX, 1 << 25)] {
        let left = limit % large;
        // Those of two entries for a literal fill up what those of one leave.
        let more = left % small;
        for (more, fits) in [(more, true), (more + 1, false)] {
            let mut w = Writer { bytes: Vec::new(), bits: 0 };
            w.put(0, 1);
            for _ in 0..limit / large {
                w.block(256, 1);
            }
            for i in 0..left / small {
                w.block(1, if i < more { 2 } else { 1 });
            }
            w.put(3, 2);
            let mut want = vec![0; limit / large + left / small];
            for i in 0..more {
                want[limit / large + i] = 1;
            }
            assert_eq!(decode(&w.bytes, gives), fits.then_some(want), "{gives}");
        }
    }
}

#[test]
fn a_code_counts_the_symbols_it_goes_through() {
    // Blocks of one byte with 256 types of commands. 255 of their codes are of the symbols 702 and 703 alone: 2
    // entries, 2 for the code of the lengths, and a quarter of 704.
    let codes = 255 * (2 + 2 + 704 / 4) + 1;
    let fits = (1 << 25) / (64 + 4 + 2 + codes + 2);
    let mut w = Writer { bytes: Vec::new(), bits: 0 };
    w.put(0, 1);
    for i in 0..=fits {
        w.put(0, 1 + 2 + 16 + 1);
        w.put(0, 1);
        w.put(1 | 7 << 1 | 127 << 4, 11);
        w.code(9, 1);
        w.code(5, 1);
        w.put(0, 2);
        w.put(0, 1 + 6 + 2 + 1 + 1);
        w.code(8, 1);
        w.put(1, 2 + 2);
        w.put(128 + 8, 10);
        for _ in 0..255 {
            // The lengths 1 and 17 have codes of one bit, 0 and 1. Then 702 zeros by four 17s, and two times 1.
            w.put(7 << 2 | 7 << 16, 20);
            w.put(0x7D31, 18);
        }
        w.code(6, 1);
        if i + 1 == fits {
            let mut whole = Writer { bytes: w.bytes.clone(), bits: w.bits };
            whole.put(3, 2);
            assert_eq!(decode(&whole.bytes, 1 << 24), Some(vec![0; fits]));
        }
    }
    w.put(3, 2);
    assert_eq!(decode(&w.bytes, 1 << 24), None);
}

#[test]
fn a_copy_reaches_as_far_as_the_window() {
    // A distance of one more than the window is the first word of the dictionary, `time`.
    for (log, bits) in [(10, 0b0010_0001), (16, 0), (17, 1), (24, 0b1111)] {
        let window = (1 << log) - 16;
        for (distance, want) in [(window, [1, 0, 0, 0]), (window + 1, *b"time")] {
            let mut w = Writer { bytes: Vec::new(), bits: 0 };
            w.put(bits, if log == 16 { 1 } else if log == 24 { 4 } else { 7 });
            // 1 and then zeros, not compressed, up to the window. With the longer distance, one more in front.
            let mut data = vec![0; distance];
            data[distance - window] = 1;
            for part in data.chunks(1 << 16) {
                w.put(0, 1 + 2);
                w.put(part.len() - 1, 16);
                w.put(1, 1);
                w.bytes.extend_from_slice(part);
                w.bits = w.bytes.len() * 8;
            }
            // The last block: no literals, a copy of 4 bytes and this distance.
            w.put(1, 4);
            w.put(3, 16);
            w.put(0, 3 + 6 + 2 + 2);
            w.code(8, 1);
            w.put(1, 4);
            w.put(128 + 2, 10);
            let extra = (distance + 3).ilog2() as usize - 1;
            w.put(1, 4);
            w.put(16 + 2 * (extra - 1) + ((distance + 3) >> extra & 1), 6);
            w.put((distance + 3) % (1 << extra), extra);
            let out = decode(&w.bytes, 1 << 25).expect("a sound stream");
            assert_eq!((out.len(), &out[distance..]), (distance + 4, &want[..]), "{log} {distance}");
        }
    }
}
