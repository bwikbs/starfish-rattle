// Glyph substitution, from the OpenType specification ("GSUB"). The order of application follows
// rustybuzz 0.20.1 (MIT, Copyright (c) HarfBuzz developers).

use crate::GlyphInfo;
use crate::common::{charge, coverage_index, feature_lookups, subtables, table_at, u16_at, work_budget};

const LIGATURE: u16 = 4;
const EXTENSION: u16 = 7;

/// The longest sequence HarfBuzz matches. It also bounds the work of one comparison.
const MAX_COMPONENTS: usize = 64;

pub(crate) fn substitute(gsub: &[u8], glyphs: &mut Vec<GlyphInfo>) {
    let mut budget = work_budget(glyphs.len());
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
    charge(budget)?;
    if u16_at(table, 0)? != 1 {
        return None;
    }
    let index = coverage_index(table_at(table, 2)?, run.first()?.glyph_id)?;
    if index >= usize::from(u16_at(table, 4)?) {
        return None;
    }
    let set = table_at(table, 6 + 2 * index)?;
    for i in 0..usize::from(u16_at(set, 0)?) {
        charge(budget)?;
        let Some(ligature) = table_at(set, 2 + 2 * i) else { continue };
        let Some(count) = u16_at(ligature, 2) else { continue };
        let count = usize::from(count);
        if count == 0 || count > run.len() || count > MAX_COMPONENTS {
            continue;
        }
        // The first component is implied by the coverage, so the list starts at the second.
        if (1..count).all(|k| u16_at(ligature, 2 + 2 * k) == Some(run[k].glyph_id)) {
            return Some((u16_at(ligature, 0)?, count));
        }
    }
    None
}
