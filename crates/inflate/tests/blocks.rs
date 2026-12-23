// Streams made bit by bit, mostly of what zlib never writes.

use starfish_inflate::{End, inflate};

/// Writes a stream, the lowest bit of each byte first.
#[derive(Clone)]
struct Writer {
    bytes: Vec<u8>,
    bits: usize,
}

impl Writer {
    fn new() -> Writer {
        Writer { bytes: Vec::new(), bits: 0 }
    }

    fn put(&mut self, value: u32, n: u32) {
        for i in 0..n {
            if self.bits % 8 == 0 {
                self.bytes.push(0);
            }
            self.bytes[self.bits / 8] |= ((value >> i & 1) as u8) << (self.bits % 8);
            self.bits += 1;
        }
    }

    /// A Huffman code, which has its highest bit first.
    fn code(&mut self, code: u32, n: u32) {
        for i in (0..n).rev() {
            self.put(code >> i, 1);
        }
    }

    fn stored(&mut self, last: bool, data: &[u8]) {
        self.put(last as u32, 3);
        self.bits = self.bytes.len() * 8;
        self.put(data.len() as u32, 16);
        self.put(!(data.len() as u32), 16);
        self.bytes.extend_from_slice(data);
        self.bits = self.bytes.len() * 8;
    }

    fn fixed(&mut self, last: bool) {
        self.put(last as u32 | 1 << 1, 3);
    }

    /// A literal or length symbol of the fixed code.
    fn symbol(&mut self, symbol: u32) {
        match symbol {
            0..=143 => self.code(0x30 + symbol, 8),
            144..=255 => self.code(0x190 + symbol - 144, 9),
            256..=279 => self.code(symbol - 256, 7),
            _ => self.code(0xC0 + symbol - 280, 8),
        }
    }

    /// A copy in a fixed block, with the symbols found by the rule behind the tables of RFC 1951.
    fn copy(&mut self, len: u32, distance: u32) {
        if len == 258 {
            self.symbol(285);
        } else {
            let (symbol, extra, bits) = split(len - 3, 4);
            self.symbol(257 + symbol);
            self.put(extra, bits);
        }
        let (symbol, extra, bits) = split(distance - 1, 2);
        self.code(symbol, 5);
        self.put(extra, bits);
    }

    fn dynamic(&mut self, literals: usize, distances: usize, code_lengths: &[u8; 19]) {
        self.put(1 | 2 << 1, 3);
        self.put(literals as u32 - 257, 5);
        self.put(distances as u32 - 1, 5);
        self.put(15, 4);
        for i in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15] {
            self.put(code_lengths[i] as u32, 3);
        }
    }

    /// The start of a dynamic block with these lengths. In its code length code, the code of each length is itself.
    fn codes(&mut self, literals: &[u8], distances: &[u8]) {
        let mut code_lengths = [4; 19];
        code_lengths[16..].fill(0);
        self.dynamic(literals.len(), distances.len(), &code_lengths);
        for &len in literals.iter().chain(distances) {
            self.code(len as u32, 4);
        }
    }

    fn end(&self, limit: usize) -> (Vec<u8>, End) {
        let got = inflate(&self.bytes, limit);
        (got.data, got.end)
    }
}

/// The symbol, extra bits and their number for a value, where each power of 2 has `per_power` symbols.
fn split(value: u32, per_power: u32) -> (u32, u32, u32) {
    if value < 2 * per_power {
        return (value, 0, 0);
    }
    let bits = value.ilog2() - per_power.ilog2();
    (bits * per_power + (value >> bits), value & ((1 << bits) - 1), bits)
}

/// The lengths of `count` symbols, of which only those named have a code.
fn lengths(count: usize, some: &[(usize, u8)]) -> Vec<u8> {
    let mut all = vec![0; count];
    for &(symbol, len) in some {
        all[symbol] = len;
    }
    all
}

/// Bytes that look random and are the same each time.
fn noise(len: usize, seed: u32) -> Vec<u8> {
    let mut state = seed.wrapping_mul(2_654_435_761) | 1;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 11) as u8
    };
    (0..len).map(|_| next()).collect()
}

/// What a copy has to do.
fn repeat(data: &mut Vec<u8>, len: usize, distance: usize) {
    for _ in 0..len {
        data.push(data[data.len() - distance]);
    }
}

#[test]
fn empty_input_and_unknown_blocks() {
    let got = inflate(&[], 10);
    assert_eq!((got.data.len(), got.used, got.end), (0, 0, End::Truncated));
    let got = inflate(&[0b111, 0, 0], 10);
    assert_eq!((got.data.len(), got.used, got.end), (0, 1, End::Invalid));
}

#[test]
fn a_stored_block_can_follow_at_any_bit() {
    let data = noise(300, 1);
    for literals in 0..8 {
        let mut w = Writer::new();
        w.fixed(false);
        for _ in 0..literals {
            w.symbol(200);
        }
        w.symbol(256);
        w.stored(false, &[]);
        w.fixed(false);
        for _ in 0..literals {
            w.symbol(200);
        }
        w.symbol(256);
        w.stored(true, &data);
        let used = w.bytes.len();
        w.put(0xFFFF, 16);
        let got = inflate(&w.bytes, usize::MAX);
        assert_eq!(got.data, [&vec![200; literals * 2], &data[..]].concat());
        assert_eq!((got.used, got.end), (used, End::Done));
    }
}

#[test]
fn stored_blocks_that_lie_about_their_length() {
    let mut w = Writer::new();
    w.stored(true, b"abcdef");
    let cut = inflate(&w.bytes[..8], usize::MAX);
    assert_eq!((&cut.data[..], cut.used, cut.end), (&b"abc"[..], 8, End::Truncated));
    w.bytes[3] ^= 1;
    assert_eq!(w.end(usize::MAX), (vec![], End::Invalid));

    let data = noise(65_535, 2);
    let mut w = Writer::new();
    w.stored(true, &data);
    assert!(w.end(usize::MAX) == (data, End::Done));
}

#[test]
fn every_length_and_overlapping_copies() {
    for distance in [1, 2, 3, 4, 5, 6, 7, 8, 9, 63, 257, 258, 259] {
        let mut data = noise(260, 3);
        let mut w = Writer::new();
        w.stored(false, &data);
        w.fixed(true);
        for len in 3..=258 {
            w.copy(len, distance);
            repeat(&mut data, len as usize, distance as usize);
        }
        w.symbol(256);
        assert!(w.end(usize::MAX) == (data, End::Done), "distance {distance}");
    }
}

#[test]
fn every_distance_symbol_up_to_32768() {
    let mut data = noise(32_768, 4);
    let mut w = Writer::new();
    w.stored(false, &data);
    w.fixed(true);
    // Both ends of each symbol's range. The first copy is from the very start of the output.
    for power in (0..=15).rev() {
        for distance in [1 << power, (1 << power) + 1, (3 << power) / 2, (3 << power) / 2 + 1] {
            if distance <= 32_768 {
                w.copy(10, distance);
                repeat(&mut data, 10, distance as usize);
            }
        }
    }
    w.symbol(256);
    assert!(w.end(usize::MAX) == (data, End::Done));
}

#[test]
fn the_longest_symbol_pair_at_the_end_of_the_input() {
    // The codes are 0, 10, 110 and so on. The length 284 and the distance 29 have the last ones, of 15 bits.
    let mut literals = lengths(285, &[(256, 1), (65, 2), (284, 15)]);
    let mut distances = lengths(30, &[(29, 15)]);
    for i in 0..13 {
        literals[i] = i as u8 + 3;
    }
    for i in 0..15 {
        distances[i] = i as u8 + 1;
    }
    // The literals move the pair to different places in the reader's buffer.
    for before in 0..32 {
        let mut data = noise(32_768, 7);
        let mut w = Writer::new();
        w.stored(false, &data);
        w.codes(&literals, &distances);
        for _ in 0..before {
            w.code(2, 2);
            data.push(65);
        }
        w.code(0x7FFF, 15);
        w.put(30, 5);
        w.code(0x7FFF, 15);
        w.put(8191, 13);
        repeat(&mut data, 257, 32_768);
        w.code(0, 1);
        assert!(w.end(usize::MAX) == (data, End::Done), "after {before} literals");
    }
}

#[test]
fn a_copy_from_before_the_start_is_invalid() {
    for (there, distance) in [(0, 1), (5, 6), (32_767, 32_768)] {
        let data = noise(there, 5);
        let mut w = Writer::new();
        w.stored(false, &data);
        w.fixed(true);
        w.copy(3, distance);
        assert!(w.end(usize::MAX) == (data, End::Invalid), "distance {distance}");
    }
}

#[test]
fn symbols_without_a_meaning_are_invalid() {
    for symbol in [286, 287] {
        let mut w = Writer::new();
        w.fixed(true);
        w.symbol(65);
        w.symbol(symbol);
        w.put(0, 32);
        assert_eq!(w.end(usize::MAX), (b"A".to_vec(), End::Invalid));
    }
    for distance in [30, 31] {
        let mut w = Writer::new();
        w.fixed(true);
        w.symbol(65);
        w.symbol(257);
        w.code(distance, 5);
        w.put(0, 32);
        assert_eq!(w.end(usize::MAX), (b"A".to_vec(), End::Invalid));
    }
}

#[test]
fn codes_of_all_lengths() {
    // The codes are 0, 10, 110 and so on, and the two of 15 bits end in 0 and 1.
    let mut literals = vec![0; 257];
    for i in 0..15 {
        literals[i * 7] = i as u8 + 1;
    }
    literals[256] = 15;
    let mut w = Writer::new();
    w.codes(&literals, &[0]);
    let mut data = Vec::new();
    for i in (0..15).chain((0..15).rev()) {
        w.code((1 << (i + 1)) - 2, i + 1);
        data.push(i as u8 * 7);
    }
    let mut without_end = w.clone();
    w.code(0x7FFF, 15);
    assert_eq!(w.end(usize::MAX), (data.clone(), End::Done));
    // Up to 7 of the end's 15 bits.
    without_end.put(0x7F, 7 - (without_end.bits as u32 + 7) % 8);
    assert_eq!(without_end.end(usize::MAX), (data, End::Truncated));
}

#[test]
fn a_single_distance_code_is_enough() {
    let literals = lengths(258, &[(65, 1), (256, 2), (257, 2)]);
    let mut w = Writer::new();
    w.codes(&literals, &[1]);
    w.code(0, 1);
    w.code(3, 2);
    let mut unused = w.clone();
    w.code(0, 1);
    w.code(2, 2);
    assert_eq!(w.end(usize::MAX), (b"AAAA".to_vec(), End::Done));
    unused.code(1, 1);
    assert_eq!(unused.end(usize::MAX), (b"A".to_vec(), End::Invalid));

    // Without any distance code there can only be literals.
    let mut w = Writer::new();
    w.codes(&literals, &[0]);
    w.code(0, 1);
    let mut copy = w.clone();
    w.code(2, 2);
    assert_eq!(w.end(usize::MAX), (b"A".to_vec(), End::Done));
    copy.code(3, 2);
    copy.put(0, 8);
    assert_eq!(copy.end(usize::MAX), (b"A".to_vec(), End::Invalid));

    // A block can also be nothing but its end.
    let mut w = Writer::new();
    w.codes(&lengths(257, &[(256, 1)]), &[0]);
    w.code(0, 1);
    assert_eq!(w.end(usize::MAX), (vec![], End::Done));
}

#[test]
fn codes_with_too_many_or_too_few_symbols_are_invalid() {
    let good = lengths(257, &[(65, 1), (256, 1)]);
    let cases: [(Vec<u8>, Vec<u8>); 9] = [
        (lengths(257, &[(65, 1), (66, 1), (256, 1)]), vec![0]),
        (lengths(257, &[(65, 1), (66, 2), (67, 2), (256, 15)]), vec![0]),
        (lengths(257, &[(65, 1), (256, 2)]), vec![0]),
        (lengths(257, &[(65, 2), (66, 2), (256, 2)]), vec![0]),
        // No end of the block.
        (lengths(257, &[(65, 1), (66, 1)]), vec![0]),
        (good.clone(), vec![1, 1, 1]),
        (good.clone(), vec![1, 2]),
        // Only a code of one bit may be alone.
        (good.clone(), vec![2]),
        (good.clone(), vec![15]),
    ];
    for (literals, distances) in cases {
        let mut w = Writer::new();
        w.codes(&literals, &distances);
        // If such a code were taken, these would be literals or the input would end.
        w.bytes.extend_from_slice(&[0; 8]);
        assert_eq!(w.end(usize::MAX), (vec![], End::Invalid), "{distances:?}");
    }

    // The code length code.
    for some in [&[(0, 1), (1, 1), (2, 1)][..], &[(0, 1), (1, 2)], &[]] {
        let mut code_lengths = [0; 19];
        for &(symbol, len) in some {
            code_lengths[symbol] = len;
        }
        let mut w = Writer::new();
        w.dynamic(257, 1, &code_lengths);
        w.bytes.extend_from_slice(&[0; 50]);
        assert_eq!(w.end(usize::MAX), (vec![], End::Invalid), "{some:?}");
    }
}

#[test]
fn too_many_symbols_are_invalid() {
    for (literals, distances, end) in
        [(286, 30, End::Done), (287, 1, End::Invalid), (288, 1, End::Invalid), (257, 31, End::Invalid)]
    {
        let mut w = Writer::new();
        w.codes(&lengths(literals, &[(65, 1), (256, 1)]), &vec![0; distances]);
        w.code(1, 1);
        assert_eq!(w.end(usize::MAX), (vec![], end), "{literals} {distances}");
    }
}

#[test]
fn repeated_code_lengths() {
    // Two bits for each of 0, 1, 16 and 18, in this order.
    let mut code_lengths = [0; 19];
    for symbol in [0, 1, 16, 18] {
        code_lengths[symbol] = 2;
    }
    let zeros = |w: &mut Writer, n: u32| {
        w.code(3, 2);
        w.put(n - 11, 7);
    };

    // The zeros go from the literals 258 and 259 on to the distances 0 to 8, and the distance 9 is the only one.
    let data = noise(32, 6);
    let mut w = Writer::new();
    w.stored(false, &data);
    w.dynamic(260, 10, &code_lengths);
    zeros(&mut w, 138);
    zeros(&mut w, 118);
    w.code(1, 2);
    w.code(1, 2);
    let mut beyond = w.clone();
    zeros(&mut w, 11);
    w.code(1, 2);
    w.code(1, 1);
    w.code(0, 1);
    w.put(7, 3);
    w.code(0, 1);
    assert_eq!(w.end(usize::MAX), ([&data[..], &data[..3]].concat(), End::Done));

    // 12 lengths are missing, and here come 13.
    zeros(&mut beyond, 13);
    beyond.put(0, 32);
    assert_eq!(beyond.end(usize::MAX), (data, End::Invalid));

    // There is nothing before the first length to repeat. If that meant 3 zeros, the rest would be a valid block.
    let mut w = Writer::new();
    w.dynamic(257, 1, &code_lengths);
    w.code(2, 2);
    w.put(0, 2);
    zeros(&mut w, 138);
    zeros(&mut w, 115);
    w.code(1, 2);
    w.code(1, 2);
    w.code(0, 1);
    assert_eq!(w.end(usize::MAX), (vec![], End::Invalid));
}

#[test]
fn it_stops_at_the_limit() {
    let mut w = Writer::new();
    w.stored(false, b"stored");
    w.fixed(false);
    w.symbol(65);
    w.symbol(66);
    w.copy(20, 2);
    w.symbol(256);
    w.stored(false, b"more");
    w.fixed(true);
    w.copy(3, 4);
    w.symbol(256);
    let whole = inflate(&w.bytes, usize::MAX);
    assert_eq!((whole.data.len(), whole.used, whole.end), (35, w.bytes.len(), End::Done));
    for limit in 0..35 {
        assert_eq!(w.end(limit), (whole.data[..limit].to_vec(), End::Full), "limit {limit}");
    }
    // What makes no more bytes is still read, so a caller that knows the size finds what follows.
    for limit in [35, 36] {
        assert_eq!(inflate(&w.bytes, limit), whole);
    }
}

#[test]
fn a_megabyte_that_would_become_a_gigabyte() {
    // The length 258 and the distance 1 have the codes 0 and 0, so each byte of zeros makes 4 copies.
    let mut w = Writer::new();
    w.codes(&lengths(286, &[(65, 2), (256, 2), (285, 1)]), &[1]);
    w.code(2, 2);
    w.bytes.resize(1_000_000, 0);
    for limit in [0, 1, 1_000_000] {
        let got = inflate(&w.bytes, limit);
        assert_eq!((got.data.len(), got.end), (limit, End::Full));
        assert!(got.data.iter().all(|&byte| byte == 65));
        // It read no more than it needed and did not allocate for the rest.
        assert!(got.used < 2000 && got.data.capacity() <= limit);
    }
}

#[test]
fn random_bytes_do_no_harm() {
    let mut ends = [0; 4];
    for seed in 0..10_000 {
        let mut input = noise(1 + seed as usize % 200, seed);
        // Half of them go into a dynamic block, which random bits rarely get through.
        if seed % 2 == 0 {
            let mut w = Writer::new();
            w.codes(&[&[8; 200][..], &lengths(86, &[(56, 3), (70, 4), (80, 5)])].concat(), &[4; 16]);
            w.bytes.extend_from_slice(&input);
            input = w.bytes;
        }
        let got = inflate(&input, 100);
        assert!(got.data.len() <= 100 && got.used <= input.len());
        ends[got.end as usize] += 1;
    }
    assert!(ends.iter().all(|&n| n > 0), "{ends:?}");
}
