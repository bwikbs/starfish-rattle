// Follows ttf-parser 0.25.1 src/tables/cmap (MIT OR Apache-2.0, Copyright (c) 2018 Yevhenii Reizner).

use crate::read::{u16_at, u32_at};

/// Where the subtable in use starts, from the start of `cmap`.
#[derive(Clone, Copy)]
pub enum Subtable {
    Format4(usize),
    Format12(usize),
}

/// The first usable Unicode subtable of format 12, or else of format 4.
pub fn choose(cmap: &[u8]) -> Option<Subtable> {
    let count = usize::from(u16_at(cmap, 2)?);
    let mut format4 = None;
    for index in 0..count {
        let record = 4 + index * 8;
        let platform = u16_at(cmap, record)?;
        let encoding = u16_at(cmap, record + 2)?;
        let start = u32_at(cmap, record + 4)? as usize;
        let Some(data) = cmap.get(start..) else {
            continue;
        };
        match (u16_at(data, 0), platform, encoding) {
            (Some(12), 0, _) | (Some(12), 3, 1 | 10) if format12_fits(data) => {
                return Some(Subtable::Format12(start));
            }
            (Some(4), 0, _) | (Some(4), 3, 1) if format4.is_none() && format4_fits(data) => {
                format4 = Some(Subtable::Format4(start));
            }
            _ => {}
        }
    }
    format4
}

pub fn glyph_index(cmap: &[u8], subtable: Subtable, c: char) -> Option<u16> {
    let glyph = match subtable {
        Subtable::Format4(start) => format4(cmap.get(start..)?, u16::try_from(u32::from(c)).ok()?),
        Subtable::Format12(start) => format12(cmap.get(start..)?, u32::from(c)),
    }?;
    if glyph == 0 { None } else { Some(glyph) }
}

fn format4_fits(data: &[u8]) -> bool {
    let segments = usize::from(u16_at(data, 6).unwrap_or(0) / 2);
    segments > 0 && 16 + segments * 8 <= data.len()
}

fn format12_fits(data: &[u8]) -> bool {
    match u32_at(data, 12) {
        Some(groups) => groups as usize <= (data.len() - 16) / 12,
        None => false,
    }
}

fn format4(data: &[u8], code: u16) -> Option<u16> {
    let segments = usize::from(u16_at(data, 6)? / 2);
    let ends = 14;
    let starts = ends + segments * 2 + 2;
    let deltas = starts + segments * 2;
    let offsets = deltas + segments * 2;

    let (mut low, mut high) = (0, segments);
    while low < high {
        let middle = (low + high) / 2;
        let start = u16_at(data, starts + middle * 2)?;
        if u16_at(data, ends + middle * 2)? < code {
            low = middle + 1;
        } else if start > code {
            high = middle;
        } else {
            let delta = u16_at(data, deltas + middle * 2)?;
            let position = offsets + middle * 2;
            let offset = u16_at(data, position)?;
            if offset == 0 {
                return Some(code.wrapping_add(delta));
            }
            // Some malformed fonts have it in the last segment.
            if offset == 0xFFFF {
                return None;
            }
            // The offset counts from its own position.
            let glyph = u16_at(
                data,
                position + usize::from(offset) + usize::from(code - start) * 2,
            )?;
            return if glyph == 0 {
                None
            } else {
                Some(glyph.wrapping_add(delta))
            };
        }
    }
    None
}

fn format12(data: &[u8], code: u32) -> Option<u16> {
    let (mut low, mut high) = (0, u32_at(data, 12)? as usize);
    while low < high {
        let middle = low + (high - low) / 2;
        let group = 16 + middle * 12;
        let start = u32_at(data, group)?;
        if u32_at(data, group + 4)? < code {
            low = middle + 1;
        } else if start > code {
            high = middle;
        } else {
            let glyph = u32_at(data, group + 8)?.checked_add(code - start)?;
            return u16::try_from(glyph).ok();
        }
    }
    None
}
