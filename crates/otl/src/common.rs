// The OpenType structures GSUB and GPOS share, from the OpenType specification ("Common Table
// Formats"). Lookup selection follows rustybuzz 0.20.1 (MIT, Copyright (c) HarfBuzz developers).
//
// A font is untrusted: every read is checked, and `None` means "not there or malformed".

/// Offsets in a font may overlap, so a small table can describe an enormous amount of work.
/// Every entry of a list, lookup, subtable and ligature tried costs one step, and shaping stops when they
/// run out. Text fonts take up to 144 steps for a word and 25 for each glyph, but in an icon font hundreds
/// of ligatures can start with the same letter.
// shortcut: 1 MB of text can still take some seconds; count for the whole page if that is too much.
pub(crate) fn work_budget(glyph_count: usize) -> usize {
    glyph_count.saturating_mul(256).saturating_add(1024)
}

pub(crate) fn charge(budget: &mut usize) -> Option<()> {
    *budget = budget.checked_sub(1)?;
    Some(())
}

pub(crate) fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

/// The table that the Offset16 at `at` points to, counted from the start of `data`.
pub(crate) fn table_at(data: &[u8], at: usize) -> Option<&[u8]> {
    match u16_at(data, at)? {
        0 => None,
        offset => data.get(usize::from(offset)..),
    }
}

/// The lookups that `feature` lists for the default language of `latn`, or of `DFLT` in a table
/// without `latn`, in the order they apply: by lookup index, each once.
pub(crate) fn feature_lookups(table: &[u8], feature: &[u8; 4], budget: &mut usize) -> Option<Vec<u16>> {
    if u16_at(table, 0)? != 1 {
        return None;
    }
    let scripts = table_at(table, 4)?;
    let features = table_at(table, 6)?;
    let script = script_table(scripts, b"latn", budget).or_else(|| script_table(scripts, b"DFLT", budget))?;
    let language = table_at(script, 0)?;
    for i in 0..usize::from(u16_at(language, 4)?) {
        charge(budget)?;
        let record = 2 + 6 * usize::from(u16_at(language, 6 + 2 * i)?);
        if features.get(record..record + 4) != Some(&feature[..]) {
            continue;
        }
        let list = table_at(features, record + 4)?;
        let mut lookups = Vec::new();
        for j in 0..usize::from(u16_at(list, 2)?) {
            charge(budget)?;
            lookups.push(u16_at(list, 4 + 2 * j)?);
        }
        lookups.sort();
        lookups.dedup();
        return Some(lookups);
    }
    None
}

fn script_table<'a>(scripts: &'a [u8], tag: &[u8; 4], budget: &mut usize) -> Option<&'a [u8]> {
    for i in 0..usize::from(u16_at(scripts, 0)?) {
        charge(budget)?;
        let record = 2 + 6 * i;
        if scripts.get(record..record + 4) == Some(&tag[..]) {
            return table_at(scripts, record + 4);
        }
    }
    None
}

/// The subtables of lookup `index` that have type `kind`, directly or through `extension`.
pub(crate) fn subtables<'a>(
    table: &'a [u8],
    index: u16,
    kind: u16,
    extension: u16,
    budget: &mut usize,
) -> Option<Vec<&'a [u8]>> {
    charge(budget)?;
    // shortcut: LookupFlag is ignored because the interface has no GDEF glyph classes; needed
    // once text with combining marks is shaped.
    let lookup = table_at(table_at(table, 8)?, 2 + 2 * usize::from(index))?;
    let lookup_kind = u16_at(lookup, 0)?;
    let mut found = Vec::new();
    if lookup_kind != kind && lookup_kind != extension {
        return Some(found);
    }
    for i in 0..usize::from(u16_at(lookup, 4)?) {
        charge(budget)?;
        let Some(subtable) = table_at(lookup, 6 + 2 * i) else { continue };
        if lookup_kind == kind {
            found.push(subtable);
        } else if let Some(subtable) = extended(subtable, kind) {
            found.push(subtable);
        }
    }
    Some(found)
}

fn extended(subtable: &[u8], kind: u16) -> Option<&[u8]> {
    if u16_at(subtable, 0)? != 1 || u16_at(subtable, 2)? != kind {
        return None;
    }
    let offset = subtable.get(4..8)?;
    let offset = u32::from_be_bytes([offset[0], offset[1], offset[2], offset[3]]);
    subtable.get(usize::try_from(offset).ok()?..)
}

pub(crate) fn coverage_index(coverage: &[u8], glyph: u16) -> Option<usize> {
    let count = usize::from(u16_at(coverage, 2)?);
    match u16_at(coverage, 0)? {
        1 => {
            let at = last_not_after(coverage, 4, 2, count, glyph)?;
            (u16_at(coverage, at)? == glyph).then_some((at - 4) / 2)
        }
        2 => {
            let at = last_not_after(coverage, 4, 6, count, glyph)?;
            if glyph > u16_at(coverage, at + 2)? {
                return None;
            }
            let start = u16_at(coverage, at)?;
            Some(usize::from(u16_at(coverage, at + 4)?) + usize::from(glyph.checked_sub(start)?))
        }
        _ => None,
    }
}

/// A glyph the table does not list has class 0.
pub(crate) fn glyph_class(classes: &[u8], glyph: u16) -> Option<u16> {
    match u16_at(classes, 0)? {
        1 => match glyph.checked_sub(u16_at(classes, 2)?) {
            Some(i) if i < u16_at(classes, 4)? => u16_at(classes, 6 + 2 * usize::from(i)),
            _ => Some(0),
        },
        2 => {
            let count = usize::from(u16_at(classes, 2)?);
            match last_not_after(classes, 4, 6, count, glyph) {
                Some(at) if glyph <= u16_at(classes, at + 2)? => u16_at(classes, at + 4),
                _ => Some(0),
            }
        }
        _ => None,
    }
}

/// The position of the last of `count` records whose leading glyph id is not after `glyph`.
/// Records start at `start`, are `stride` bytes long and are sorted by that id.
pub(crate) fn last_not_after(
    data: &[u8],
    start: usize,
    stride: usize,
    count: usize,
    glyph: u16,
) -> Option<usize> {
    let mut low = 0;
    let mut high = count;
    while low < high {
        let middle = low + (high - low) / 2;
        if u16_at(data, start + middle * stride)? <= glyph {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    Some(start + low.checked_sub(1)? * stride)
}
