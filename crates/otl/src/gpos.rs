// Glyph positioning, from the OpenType specification ("GPOS"). The order of application follows
// rustybuzz 0.20.1 (MIT, Copyright (c) HarfBuzz developers).

use crate::common::{
    charge, coverage_index, feature_lookups, glyph_class, last_not_after, subtables, table_at, u16_at,
};
use crate::{GlyphInfo, GlyphPosition};

const PAIR: u16 = 2;
const EXTENSION: u16 = 9;

struct Adjustment {
    first: GlyphPosition,
    /// `None` when the subtable has no values for the second glyph.
    second: Option<GlyphPosition>,
}

/// The steps for a word. Text fonts try up to 24 subtables for each glyph, few of which have it, and take 19 steps for it.
fn work_budget(glyph_count: usize, is_long: bool) -> usize {
    glyph_count.saturating_mul(if is_long { 32 } else { 96 }).saturating_add(256)
}

pub(crate) fn position(gpos: &[u8], glyphs: &[GlyphInfo], positions: &mut [GlyphPosition], is_long: bool) {
    // Most calls are for one letter, which has nothing to be kerned with.
    if positions.len() != glyphs.len() || glyphs.len() < 2 {
        return;
    }
    let mut budget = work_budget(glyphs.len(), is_long);
    let Some(lookups) = feature_lookups(gpos, b"kern", &mut budget) else { return };
    for lookup in lookups {
        let Some(tables) = subtables(gpos, lookup, PAIR, EXTENSION, &mut budget) else { continue };
        if tables.is_empty() {
            continue;
        }
        let mut i = 0;
        while i + 1 < glyphs.len() && budget > 0 {
            let (first, second) = (glyphs[i].glyph_id, glyphs[i + 1].glyph_id);
            let found = tables.iter().find_map(|table| find_pair(table, first, second, &mut budget));
            i += 1;
            if let Some(adjustment) = found {
                add(&mut positions[i - 1], adjustment.first);
                if let Some(second) = adjustment.second {
                    add(&mut positions[i], second);
                    // A second glyph with values of its own does not start the next pair.
                    i += 1;
                }
            }
        }
    }
}

fn add(position: &mut GlyphPosition, change: GlyphPosition) {
    position.x_advance = position.x_advance.saturating_add(change.x_advance);
    position.x_offset = position.x_offset.saturating_add(change.x_offset);
    position.y_offset = position.y_offset.saturating_add(change.y_offset);
}

/// A pair of classes without an adjustment still counts as found, with zero values: it keeps the
/// later subtables of the lookup from applying.
fn find_pair(table: &[u8], first: u16, second: u16, budget: &mut usize) -> Option<Adjustment> {
    charge(budget, 1)?;
    let index = coverage_index(table_at(table, 2)?, first)?;
    charge(budget, 4)?;
    let formats = (value_format(table, 4)?, value_format(table, 6)?);
    let first_size = value_size(formats.0);
    let size = first_size + value_size(formats.1);
    let (data, at) = match u16_at(table, 0)? {
        1 => {
            if index >= usize::from(u16_at(table, 8)?) {
                return None;
            }
            let set = table_at(table, 10 + 2 * index)?;
            let at = last_not_after(set, 2, 2 + size, usize::from(u16_at(set, 0)?), second)?;
            if u16_at(set, at)? != second {
                return None;
            }
            (set, at + 2)
        }
        2 => {
            let row = glyph_class(table_at(table, 8)?, first)?;
            let column = glyph_class(table_at(table, 10)?, second)?;
            let columns = u16_at(table, 14)?;
            if row >= u16_at(table, 12)? || column >= columns {
                return None;
            }
            let cell = usize::from(row).checked_mul(usize::from(columns))?;
            let cell = cell.checked_add(usize::from(column))?;
            (table, cell.checked_mul(size)?.checked_add(16)?)
        }
        _ => return None,
    };
    let first = read_value(data, at, formats.0)?;
    let second = match formats.1 {
        0 => None,
        format => Some(read_value(data, at.checked_add(first_size)?, format)?),
    };
    Some(Adjustment { first, second })
}

/// The high byte is reserved.
fn value_format(table: &[u8], at: usize) -> Option<u16> {
    Some(u16_at(table, at)? & 0xff)
}

/// Every format bit stands for one 16-bit field.
fn value_size(format: u16) -> usize {
    2 * format.count_ones() as usize
}

/// Skips the vertical advance and the device tables, which fine-tune one pixel size or a variable
/// font and are not used for unscaled horizontal text.
fn read_value(data: &[u8], mut at: usize, format: u16) -> Option<GlyphPosition> {
    let mut value = GlyphPosition::default();
    for field in 0..3 {
        if format & (1 << field) == 0 {
            continue;
        }
        let number = i32::from(u16_at(data, at)? as i16);
        at += 2;
        match field {
            0 => value.x_offset = number,
            1 => value.y_offset = number,
            _ => value.x_advance = number,
        }
    }
    Some(value)
}
