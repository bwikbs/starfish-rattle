// Hand-made tables: each test holds one rule of the OpenType specification.

use starfish_otl::{GlyphInfo, GlyphPosition, position, substitute};

const LIGATURE: u16 = 4;
const PAIR: u16 = 2;

fn be(words: &[u16]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_be_bytes()).collect()
}

/// A GSUB or GPOS table whose only feature lists `order`, an array of indices into `lookups`.
/// Each lookup is its type and its subtables.
fn table(script: &[u8; 4], feature: &[u8; 4], order: &[u16], lookups: &[(u16, Vec<Vec<u8>>)]) -> Vec<u8> {
    let feature_list = 30;
    let lookup_list = feature_list + 12 + 2 * order.len() as u16;
    let mut out = be(&[1, 0, 10, feature_list, lookup_list]);
    // One script at 10, its default language at 22 with one feature, index 0.
    out.extend(be(&[1]));
    out.extend_from_slice(script);
    out.extend(be(&[8, 4, 0, 0, 0xffff, 1, 0]));
    out.truncate(30);
    out.extend(be(&[1]));
    out.extend_from_slice(feature);
    out.extend(be(&[8, 0, order.len() as u16]));
    out.extend(be(order));

    let mut offsets = vec![lookups.len() as u16];
    let mut bodies: Vec<u8> = Vec::new();
    for (kind, subtables) in lookups {
        offsets.push((2 + 2 * lookups.len() + bodies.len()) as u16);
        let mut header = vec![*kind, 0, subtables.len() as u16];
        let mut at = 6 + 2 * subtables.len();
        for subtable in subtables {
            header.push(at as u16);
            at += subtable.len();
        }
        bodies.extend(be(&header));
        bodies.extend(subtables.concat());
    }
    out.extend(be(&offsets));
    out.extend(bodies);
    out
}

/// Ligatures that start with glyph `first`, each a glyph id and the components after the first.
fn ligatures(first: u16, list: &[(u16, &[u16])]) -> Vec<u8> {
    let mut set = vec![list.len() as u16];
    let mut bodies: Vec<u16> = Vec::new();
    for (glyph, rest) in list {
        set.push((2 + 2 * list.len() + 2 * bodies.len()) as u16);
        bodies.extend([*glyph, rest.len() as u16 + 1]);
        bodies.extend_from_slice(rest);
    }
    // The coverage table follows the header at 8, the only ligature set follows that at 14.
    be(&[&[1, 8, 1, 14, 1, 1, first][..], &set, &bodies].concat())
}

/// Format 1 pairs that start with glyph `first`: a second glyph and its value fields.
fn pairs(first: u16, formats: (u16, u16), list: &[(u16, &[i16])]) -> Vec<u8> {
    let mut words = vec![1, 12, formats.0, formats.1, 1, 18, 1, 1, first, list.len() as u16];
    for (second, values) in list {
        words.push(*second);
        words.extend(values.iter().map(|value| *value as u16));
    }
    be(&words)
}

fn extension(kind: u16, subtable: Vec<u8>) -> Vec<u8> {
    [be(&[1, kind, 0, 8]), subtable].concat()
}

fn glyphs(ids: &[u16]) -> Vec<GlyphInfo> {
    ids.iter().enumerate().map(|(i, id)| GlyphInfo { glyph_id: *id, cluster: 10 * i as u32 }).collect()
}

fn substituted(gsub: &[u8], ids: &[u16]) -> Vec<(u16, u32)> {
    let mut run = glyphs(ids);
    substitute(gsub, &mut run, false);
    run.iter().map(|glyph| (glyph.glyph_id, glyph.cluster)).collect()
}

/// The positions as (advance, x offset, y offset), from an advance of 100 for every glyph.
fn positioned(gpos: &[u8], ids: &[u16]) -> Vec<(i32, i32, i32)> {
    let mut positions = vec![GlyphPosition { x_advance: 100, x_offset: 0, y_offset: 0 }; ids.len()];
    position(gpos, &glyphs(ids), &mut positions, false);
    positions.iter().map(|p| (p.x_advance, p.x_offset, p.y_offset)).collect()
}

fn advances(gpos: &[u8], ids: &[u16]) -> Vec<i32> {
    positioned(gpos, ids).iter().map(|p| p.0).collect()
}

#[test]
fn ligature_takes_the_first_match_and_the_first_cluster() {
    let gsub = table(b"latn", b"liga", &[0], &[(LIGATURE, vec![ligatures(5, &[(90, &[5, 6]), (91, &[6]), (92, &[6, 7])])])]);
    assert_eq!(substituted(&gsub, &[1, 5, 5, 6, 2, 5, 6, 7, 5]), [(1, 0), (90, 10), (2, 40), (91, 50), (7, 70), (5, 80)]);
    assert_eq!(substituted(&gsub, &[]), []);
}

#[test]
fn extension_lookups_reach_their_subtables() {
    let gsub = table(b"latn", b"liga", &[0], &[(7, vec![extension(LIGATURE, ligatures(5, &[(90, &[6])]))])]);
    assert_eq!(substituted(&gsub, &[5, 6]), [(90, 0)]);
    let gpos = table(b"latn", b"kern", &[0], &[(9, vec![extension(PAIR, pairs(5, (4, 0), &[(6, &[-30])]))])]);
    assert_eq!(advances(&gpos, &[5, 6]), [70, 100]);
    // An extension to another lookup type is skipped.
    let gpos = table(b"latn", b"kern", &[0], &[(9, vec![extension(1, pairs(5, (4, 0), &[(6, &[-30])]))])]);
    assert_eq!(advances(&gpos, &[5, 6]), [100, 100]);
}

#[test]
fn lookups_apply_once_each_in_index_order() {
    let first = (LIGATURE, vec![ligatures(5, &[(90, &[6])])]);
    let second = (LIGATURE, vec![ligatures(90, &[(91, &[7])])]);
    // The feature lists the lookups backwards and one of them twice.
    let gsub = table(b"latn", b"liga", &[1, 0, 1], &[first, second]);
    assert_eq!(substituted(&gsub, &[5, 6, 7, 7]), [(91, 0), (7, 30)]);
    let gpos = table(b"latn", b"kern", &[0, 0], &[(PAIR, vec![pairs(5, (4, 0), &[(6, &[-30])])])]);
    assert_eq!(advances(&gpos, &[5, 6]), [70, 100]);
}

/// In a long text there are the steps that text fonts take, but not those of an icon font with thousands of names.
#[test]
fn a_long_text_has_fewer_steps() {
    let ligates = |others: usize, is_long: bool| {
        let mut list: Vec<(u16, &[u16])> = vec![(1, &[7]); others];
        list.push((90, &[6]));
        let mut run = glyphs(&[5, 6]);
        substitute(&table(b"latn", b"liga", &[0], &[(LIGATURE, vec![ligatures(5, &list)])]), &mut run, is_long);
        run.len() == 1
    };
    assert_eq!([(300, true), (400, true), (400, false), (3000, false)].map(|(n, is_long)| ligates(n, is_long)), [true, false, true, true]);
    let kerns = |others: usize, is_long: bool| {
        let mut tables = vec![pairs(5, (4, 0), &[(7, &[-30])]); others];
        tables.push(pairs(5, (4, 0), &[(6, &[-30])]));
        let mut positions = vec![GlyphPosition { x_advance: 100, x_offset: 0, y_offset: 0 }; 2];
        position(&table(b"latn", b"kern", &[0], &[(PAIR, tables)]), &glyphs(&[5, 6]), &mut positions, is_long);
        positions[0].x_advance == 70
    };
    assert_eq!([(40, true), (54, true), (54, false)].map(|(n, is_long)| kerns(n, is_long)), [true, false, true]);
}

#[test]
fn script_and_feature_select_the_lookups() {
    let lookups = [(LIGATURE, vec![ligatures(5, &[(90, &[6])])])];
    assert_eq!(substituted(&table(b"DFLT", b"liga", &[0], &lookups), &[5, 6]), [(90, 0)]);
    assert_eq!(substituted(&table(b"grek", b"liga", &[0], &lookups), &[5, 6]), [(5, 0), (6, 10)]);
    assert_eq!(substituted(&table(b"latn", b"dlig", &[0], &lookups), &[5, 6]), [(5, 0), (6, 10)]);
}

#[test]
fn pair_values_reach_both_glyphs() {
    // Every field of the first value, with its device offsets, and x advance of the second.
    let list: [(u16, &[i16]); 2] = [(6, &[1, 2, 3, 4, 0, 0, 0, 0, -7]), (8, &[9, 9, 9, 9, 0, 0, 0, 0, 9])];
    let gpos = table(b"latn", b"kern", &[0], &[(PAIR, vec![pairs(5, (0xff, 4), &list)])]);
    assert_eq!(positioned(&gpos, &[5, 6, 5]), [(103, 1, 2), (93, 0, 0), (100, 0, 0)]);
    assert_eq!(positioned(&gpos, &[5, 7]), [(100, 0, 0), (100, 0, 0)]);
}

#[test]
fn second_value_format_decides_where_the_next_pair_starts() {
    let gpos = table(b"latn", b"kern", &[0], &[(PAIR, vec![pairs(5, (4, 0), &[(5, &[-10])])])]);
    assert_eq!(advances(&gpos, &[5, 5, 5, 5]), [90, 90, 90, 100]);
    let gpos = table(b"latn", b"kern", &[0], &[(PAIR, vec![pairs(5, (4, 4), &[(5, &[-10, -1])])])]);
    assert_eq!(advances(&gpos, &[5, 5, 5, 5]), [90, 99, 90, 99]);
}

/// Format 2 pairs: glyphs 5 and 6 are covered, 6 has class 1 as a first glyph, and 7 to 9 have
/// class 1 as a second glyph.
fn class_pairs(matrix: [i16; 4]) -> Vec<u8> {
    let coverage = [2, 1, 5, 6, 0];
    let first_classes = [1, 6, 1, 1];
    let second_classes = [2, 1, 7, 9, 1];
    let header = [2, 24, 4, 0, 34, 42, 2, 2];
    be(&[&header[..], &matrix.map(|value| value as u16), &coverage, &first_classes, &second_classes].concat())
}

#[test]
fn class_pairs_use_class_zero_for_unlisted_glyphs() {
    let gpos = table(b"latn", b"kern", &[0], &[(PAIR, vec![class_pairs([-1, -2, -3, -4])])]);
    for (pair, change) in [([5, 1], -1), ([5, 7], -2), ([5, 9], -2), ([5, 10], -1), ([6, 1], -3), ([6, 8], -4), ([7, 7], 0)] {
        assert_eq!(advances(&gpos, &pair), [100 + change, 100], "{pair:?}");
    }
}

#[test]
fn only_a_found_pair_hides_the_later_subtables() {
    let later = pairs(5, (4, 0), &[(6, &[-30]), (7, &[-40])]);
    // Format 1 without the pair lets the next subtable try.
    let gpos = table(b"latn", b"kern", &[0], &[(PAIR, vec![pairs(5, (4, 0), &[(6, &[-1])]), later.clone()])]);
    assert_eq!(advances(&gpos, &[5, 6]), [99, 100]);
    assert_eq!(advances(&gpos, &[5, 7]), [60, 100]);
    // A class pair is always found, even when its value is zero.
    let gpos = table(b"latn", b"kern", &[0], &[(PAIR, vec![class_pairs([0, 0, 0, 0]), later])]);
    assert_eq!(advances(&gpos, &[5, 6]), [100, 100]);
}

#[test]
fn positions_of_another_length_are_left_alone() {
    let gpos = table(b"latn", b"kern", &[0], &[(PAIR, vec![pairs(5, (4, 0), &[(6, &[-30])])])]);
    let mut positions = [GlyphPosition::default(); 3];
    position(&gpos, &glyphs(&[5, 6]), &mut positions, false);
    assert_eq!(positions, [GlyphPosition::default(); 3]);
}

#[test]
fn extreme_advances_saturate() {
    let gpos = table(b"latn", b"kern", &[0], &[(PAIR, vec![pairs(5, (4, 0), &[(6, &[-30])])])]);
    let mut positions = [GlyphPosition { x_advance: i32::MIN, x_offset: 0, y_offset: 0 }; 2];
    position(&gpos, &glyphs(&[5, 6]), &mut positions, false);
    assert_eq!(positions[0].x_advance, i32::MIN);
}

#[test]
fn overlapping_tables_do_not_run_for_long() {
    // 1,000 lookups that share 1,000 subtables that share 1,000 ligatures, none of which
    // match: 10^9 comparisons for every glyph if nothing bounds the work.
    let many = 1_000;
    let order: Vec<u16> = (0..many).collect();
    let mut gsub = table(b"latn", b"liga", &order, &[]);
    gsub.truncate(gsub.len() - 2);
    let mut lookups = vec![many];
    lookups.extend(vec![2 + 2 * many; usize::from(many)]);
    lookups.extend([LIGATURE, 0, many]);
    lookups.extend(vec![6 + 2 * many; usize::from(many)]);
    lookups.extend([1, 8, 1, 14, 1, 1, 5, many]);
    lookups.extend(vec![2 + 2 * many; usize::from(many)]);
    lookups.extend([90, 2, 6]);
    gsub.extend(be(&lookups));
    assert_eq!(substituted(&gsub, &[5; 100]).len(), 100);

    // The same tables do ligate when the text matches, so the test reaches the innermost loop.
    assert_eq!(substituted(&gsub, &[5, 6]), [(90, 0)]);
}

/// A table for the ligature 90 of 5 and 6, by the last of so many scripts, features of its language and
/// lookups, the others of which have other names and types. The feature lists the lookups `times` times.
fn long_lists(scripts: u16, features: u16, lookups: u16, times: u16) -> Vec<u8> {
    let script_list = [vec![scripts], [0x6161, 0x6161, 0].repeat(usize::from(scripts) - 1)].concat();
    let language = [vec![0, 0xffff, features], vec![1; usize::from(features) - 1], vec![0]].concat();
    let order: Vec<u16> = (0..times).flat_map(|_| 0..lookups).collect();
    let listed = 2 * order.len() as u16;
    let feature_list = 10 + 6 * scripts + 2 + 4 + 2 * language.len() as u16;
    let lookup_list = feature_list + 18 + listed;
    let mut out = be(&[1, 0, 10, feature_list, lookup_list]);
    out.extend(be(&script_list));
    out.extend_from_slice(b"latn");
    out.extend(be(&[2 + 6 * scripts, 4, 0]));
    out.extend(be(&language));
    out.extend(be(&[2]));
    for tag in [b"liga", b"dlig"] {
        out.extend_from_slice(tag);
        out.extend(be(&[14]));
    }
    out.extend(be(&[0, order.len() as u16]));
    out.extend(be(&order));
    let after = 2 + 2 * lookups;
    out.extend(be(&[vec![lookups], vec![after; usize::from(lookups) - 1], vec![after + 6]].concat()));
    out.extend(be(&[1, 0, 0, LIGATURE, 0, 1, 8]));
    out.extend(ligatures(5, &[(90, &[6])]));
    out
}

#[test]
fn what_a_word_reads_of_the_lists_is_bounded() {
    let is_used = |[scripts, features, lookups, times]: [u16; 4]| {
        substituted(&long_lists(scripts, features, lookups, times), &[5, 6]) == [(90, 0)]
    };
    // 1024 + 2 * 1088 steps. A lookup takes one in the list and one of its own.
    for (under, over) in [
        ([3179, 1, 1, 1], [3180, 1, 1, 1]),
        ([1, 3179, 1, 1], [1, 3180, 1, 1]),
        ([1, 1, 1590, 1], [1, 1, 1591, 1]),
        ([1, 1, 1, 3179], [1, 1, 1, 3180]),
    ] {
        assert!(is_used(under), "{under:?}");
        assert!(!is_used(over), "{over:?}");
    }
}

/// Whether glyphs 1, 2, 3 and so on, `length` of them, become the last ligature after `others`, which have as
/// many components and differ from the one after `same` on.
fn is_found(length: u16, others: u16, same: u16) -> bool {
    let after = 2 + 2 * (others + 1);
    let mut words = vec![1, 8, 1, 14, 1, 1, 1, others + 1];
    words.extend(vec![after; usize::from(others)]);
    words.extend([after + 2 * (length + 1), 80, length]);
    words.extend((2..=length).map(|k| if k <= same { k } else { 0 }));
    words.extend([90, length]);
    words.extend(2..=length);
    let gsub = table(b"latn", b"liga", &[0], &[(LIGATURE, vec![be(&words)])]);
    substituted(&gsub, &(1..=length).collect::<Vec<_>>()) == [(90, 0)]
}

#[test]
fn an_icon_is_found_among_5000_that_start_alike() {
    for length in 4..=30 {
        assert!(is_found(length, 4999, 3), "{length}");
    }
}

#[test]
fn components_that_are_compared_count() {
    // 1024 * 21 + 64 * 64 steps, and 16 for a ligature of which 63 components are right.
    assert!(is_found(64, 1598, 63));
    assert!(!is_found(64, 1599, 63));
    assert!(is_found(64, 25_578, 4));
    assert!(!is_found(64, 25_579, 4));
}

#[test]
fn what_a_pair_reads_is_bounded() {
    let is_kerned = |others: usize, first: u16| {
        let mut subtables = vec![pairs(first, (4, 0), &[(9, &[-1])]); others];
        subtables.push(pairs(5, (4, 0), &[(6, &[-30])]));
        advances(&table(b"latn", b"kern", &[0], &[(PAIR, subtables)]), &[5, 6]) == [70, 100]
    };
    // 256 + 2 * 96 steps. A subtable takes 2, and 4 more if it has the first glyph.
    assert!(is_kerned(219, 4));
    assert!(!is_kerned(220, 4));
    assert!(is_kerned(73, 5));
    assert!(!is_kerned(74, 5));
}

#[test]
fn damaged_tables_do_not_panic() {
    let gsub = table(b"latn", b"liga", &[0], &[(7, vec![extension(LIGATURE, ligatures(5, &[(90, &[5, 6]), (91, &[6])]))])]);
    let format1 = pairs(5, (0xff, 4), &[(6, &[1, 2, 3, 4, 0, 0, 0, 0, -7])]);
    let gpos = table(b"latn", b"kern", &[0], &[(PAIR, vec![format1, class_pairs([-1, -2, -3, -4])])]);
    let ids = [5, 5, 6, 7, 6, 9, 0, 65535];
    for (bytes, name) in [(gsub, "gsub"), (gpos, "gpos")] {
        for length in 0..bytes.len() {
            substituted(&bytes[..length], &ids);
            positioned(&bytes[..length], &ids);
        }
        for at in 0..bytes.len() {
            for value in [0, 1, 2, 0x7f, 0x80, 0xff] {
                let mut damaged = bytes.clone();
                damaged[at] = value;
                assert!(substituted(&damaged, &ids).len() <= ids.len(), "{name} {at} {value}");
                positioned(&damaged, &ids);
            }
        }
    }
}
