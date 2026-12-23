// The streams of zlib that tool/gen-images.py makes.

use starfish_inflate::{End, Inflated, inflate};

fn read(name: &str) -> Vec<u8> {
    let path = format!("{}/../../tests/vectors/inflate/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(path).expect("the vectors are in the repository")
}

#[test]
fn the_streams_of_zlib_give_their_data() {
    let data = read("data.bin");
    for name in ["level0", "level1", "level6", "level9", "fixed", "huffman", "runs"] {
        let stream = read(&format!("{name}.deflate"));
        for limit in [data.len(), usize::MAX] {
            let got = inflate(&stream, limit);
            assert!(got.data == data, "{name}: other data");
            assert_eq!((got.used, got.end), (stream.len(), End::Done), "{name}");
        }

        let got = inflate(&stream, data.len() - 1);
        assert!(got.data == data[..data.len() - 1], "{name}: other data");
        assert_eq!(got.end, End::Full, "{name}");
    }
}

#[test]
fn what_follows_the_stream_is_not_read() {
    let mut stream = read("level6.deflate");
    let used = stream.len();
    stream.extend_from_slice(&[0xFF; 20]);
    assert_eq!(inflate(&stream, usize::MAX), Inflated { data: read("data.bin"), used, end: End::Done });
}

#[test]
fn a_cut_stream_gives_what_is_before_the_cut() {
    let (stream, data) = (read("level9.deflate"), read("data.bin"));
    for cut in 0..stream.len() {
        let got = inflate(&stream[..cut], usize::MAX);
        assert!(data.starts_with(&got.data), "cut at {cut}");
        assert_eq!((got.used, got.end), (cut, End::Truncated));
    }
}

#[test]
fn a_flipped_bit_changes_nothing_before_it() {
    let limit = 2000;
    let mut stream = read("level9.deflate");
    for at in 0..stream.len() {
        let before = inflate(&stream[..at], limit).data;
        for bit in 0..8 {
            stream[at] ^= 1 << bit;
            let got = inflate(&stream, limit);
            assert!(got.data.starts_with(&before) && got.data.len() <= limit, "bit {bit} of byte {at}");
            assert!(got.used <= stream.len());
            stream[at] ^= 1 << bit;
        }
    }
}
