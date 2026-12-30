// Glyph substitution, from the OpenType specification ("GSUB"). The order of application follows
// rustybuzz 0.20.1 (MIT, Copyright (c) HarfBuzz developers).

use crate::GlyphInfo;
use crate::common::{charge, coverage_index, feature_lookups, subtables, table_at, u16_at};

const LIGATURE: u16 = 4;
const EXTENSION: u16 = 7;

/// The longest sequence HarfBuzz matches. It also bounds the work of one comparison.
const MAX_COMPONENTS: usize = 64;

/// The steps for a word. In an icon font thousands of names can start with the same letters, and each has to
/// be tried for a word of a few glyphs. Text fonts need up to 113, and 50 for each glyph, which has to do in a long text.
fn work_budget(glyph_count: usize, is_long: bool) -> usize {
    if is_long {
        return 256 + glyph_count.saturating_mul(64);
    }
    1024 + 1024 * glyph_count.min(20) + glyph_count.saturating_mul(64)
}

pub(crate) fn substitute(gsub: &[u8], glyphs: &mut Vec<GlyphInfo>, is_long: bool) {
    let mut budget = work_budget(glyphs.len(), is_long);
    let Some(lookups) = feature_lookups(gsub, b"liga", &mut budget) else { return };
    for lookup in lookups {
        let Some(tables) = subtables(gsub, lookup, LIGATURE, EXTENSION, &mut budget) else { continue };
        if tables.is_empty() {
            continue;
        }
        let mut read = 0;
        let mut write = 0;
        while read < glyphs.len() {
            let ligature = if budget == 0 {
                None
            } else {
                tables.iter().find_map(|table| find_ligature(table, &glyphs[read..], &mut budget))
            };
            let first = glyphs[read];
            let (glyph_id, used) = ligature.unwrap_or((first.glyph_id, 1));
            glyphs[write] = GlyphInfo { glyph_id, cluster: first.cluster };
            read += used;
            write += 1;
        }
        glyphs.truncate(write);
    }
}

/// The first ligature in the font's order that starts `run`, and how many glyphs it replaces.
fn find_ligature(table: &[u8], run: &[GlyphInfo], budget: &mut usize) -> Option<(u16, usize)> {
    charge(budget, 16)?;
    if u16_at(table, 0)? != 1 {
        return None;
    }
    let index = coverage_index(table_at(table, 2)?, run.first()?.glyph_id)?;
    if index >= usize::from(u16_at(table, 4)?) {
        return None;
    }
    let set = table_at(table, 6 + 2 * index)?;
    for i in 0..usize::from(u16_at(set, 0)?) {
        charge(budget, 1)?;
        let Some(ligature) = table_at(set, 2 + 2 * i) else { continue };
        let Some(count) = u16_at(ligature, 2) else { continue };
        let count = usize::from(count);
        if count == 0 || count > run.len() || count > MAX_COMPONENTS {
            continue;
        }
        // The first component is implied by the coverage, so the list starts at the second.
        let same = (1..count).take_while(|&k| u16_at(ligature, 2 + 2 * k) == Some(run[k].glyph_id)).count();
        if same == count - 1 {
            return Some((u16_at(ligature, 0)?, count));
        }
        charge(budget, same / 4)?;
    }
    None
}
