// Ported from starfish-rs crates/style/src/grid.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The tracks of a grid and the lines of its items (CSS Grid 1 §7, §8).

use std::rc::Rc;

use starfish_css::{Component, Value, parse_components};

use crate::computed::{ComputedStyle, Length};
use crate::properties::{auto, in_range, integer_of, is_slash, is_word};
use crate::values::{Units, positive_length};

/// The highest number of a line, a span and a `repeat()`. Chrome goes up to ten million.
pub const MAX_LINE: u32 = 10_000;

/// The longest value, in bytes, and the most track sizes in one. Each element that a declaration applies to reads it
/// again and has its own list.
// shortcut: a longer one is not read; raise them, or parse once as for `font-family`, if a page needs more.
const MAX_VALUE: usize = 1024;
const MAX_SIZES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Breadth {
    /// Not `Auto`.
    Length(Length),
    MinContent,
    MaxContent,
    Auto,
    /// Only a maximum.
    Fr(f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackSize {
    pub min: Breadth,
    pub max: Breadth,
}

/// Track sizes, and how often they come one after the other. None of them is empty.
pub type TrackList = Vec<(u32, Vec<TrackSize>)>;

/// The numbers are within ±`MAX_LINE`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GridLine {
    #[default]
    Auto,
    /// Not 0. From the end if it is negative.
    Number(i32),
    Span(u32),
}

/// The properties of a grid and of an item in one. The default has their initial values.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GridStyle {
    pub columns: TrackList,
    pub rows: TrackList,
    /// None is `auto`.
    pub auto_columns: Vec<TrackSize>,
    pub auto_rows: Vec<TrackSize>,
    /// The start and the end.
    pub column: [GridLine; 2],
    pub row: [GridLine; 2],
}

fn grid_of(style: &mut ComputedStyle) -> &mut GridStyle {
    Rc::make_mut(style.grid.get_or_insert_with(Rc::default))
}

/// Copies what the property `name` sets. `false` if it is none of a grid.
pub(crate) fn copy(style: &mut ComputedStyle, from: &ComputedStyle, name: &str) -> bool {
    let from = from.grid.clone().unwrap_or_default();
    match name {
        "grid-template-columns" => grid_of(style).columns = from.columns.clone(),
        "grid-template-rows" => grid_of(style).rows = from.rows.clone(),
        "grid-auto-columns" => grid_of(style).auto_columns = from.auto_columns.clone(),
        "grid-auto-rows" => grid_of(style).auto_rows = from.auto_rows.clone(),
        "grid-column-start" => grid_of(style).column[0] = from.column[0],
        "grid-column-end" => grid_of(style).column[1] = from.column[1],
        "grid-row-start" => grid_of(style).row[0] = from.row[0],
        "grid-row-end" => grid_of(style).row[1] = from.row[1],
        "grid-column" => grid_of(style).column = from.column,
        "grid-row" => grid_of(style).row = from.row,
        "grid-area" => (grid_of(style).column, grid_of(style).row) = (from.column, from.row),
        _ => return false,
    }
    true
}

/// Applies `name` if it is one of these properties. `None` if it did not take the value.
// shortcut: names of lines and areas, `auto-fill`, `auto-fit` and `fit-content()` are not valid yet.
pub(crate) fn apply(style: &mut ComputedStyle, name: &str, value: &Value, units: &Units) -> Option<()> {
    let comps = &value.components[..];
    if value.raw.len() > MAX_VALUE {
        return None;
    }
    // With a number, an end that is left out is `auto`.
    let lines = |most: usize| {
        let sides: Option<Vec<GridLine>> = comps.split(is_slash).map(line_of).collect();
        let sides = sides.filter(|s| s.len() <= most)?;
        Some([0, 1, 2, 3].map(|i| sides.get(i).copied().unwrap_or_default()))
    };
    match name {
        "grid-template-columns" => grid_of(style).columns = list_of(comps, units)?,
        "grid-template-rows" => grid_of(style).rows = list_of(comps, units)?,
        "grid-auto-columns" => grid_of(style).auto_columns = sizes_of(comps, units)?,
        "grid-auto-rows" => grid_of(style).auto_rows = sizes_of(comps, units)?,
        "grid-column-start" => grid_of(style).column[0] = lines(1)?[0],
        "grid-column-end" => grid_of(style).column[1] = lines(1)?[0],
        "grid-row-start" => grid_of(style).row[0] = lines(1)?[0],
        "grid-row-end" => grid_of(style).row[1] = lines(1)?[0],
        "grid-column" => {
            let [start, end, ..] = lines(2)?;
            grid_of(style).column = [start, end];
        }
        "grid-row" => {
            let [start, end, ..] = lines(2)?;
            grid_of(style).row = [start, end];
        }
        "grid-area" => {
            let [row, column, row_end, column_end] = lines(4)?;
            let grid = grid_of(style);
            (grid.row, grid.column) = ([row, row_end], [column, column_end]);
        }
        _ => return None,
    }
    Some(())
}

/// `none`, or sizes with some in a `repeat()`.
fn list_of(comps: &[Component], units: &Units) -> Option<TrackList> {
    let mut list = TrackList::new();
    if matches!(comps, [c] if is_word(c, "none")) {
        return Some(list);
    }
    let mut count = 0;
    let mut alone = false;
    for c in comps {
        if let Component::Function { name, raw_args } = c && name == "repeat" {
            let args = parse_components(raw_args);
            let [times, Component::Comma, rest @ ..] = &args[..] else { return None };
            let times = integer_of(times).filter(|n| *n > 0)?.unsigned_abs();
            let sizes = sizes_of(rest, units)?;
            count += sizes.len();
            list.push((times.min(MAX_LINE), sizes));
            alone = false;
        } else {
            let size = size_of(c, units)?;
            count += 1;
            match list.last_mut() {
                Some((_, sizes)) if alone => sizes.push(size),
                _ => list.push((1, vec![size])),
            }
            alone = true;
        }
    }
    (1..=MAX_SIZES).contains(&count).then_some(list)
}

fn sizes_of(comps: &[Component], units: &Units) -> Option<Vec<TrackSize>> {
    let sizes: Option<Vec<TrackSize>> = comps.iter().map(|c| size_of(c, units)).collect();
    sizes.filter(|s| (1..=MAX_SIZES).contains(&s.len()))
}

fn size_of(c: &Component, units: &Units) -> Option<TrackSize> {
    if let Component::Function { name, raw_args } = c && name == "minmax" {
        let args = parse_components(raw_args);
        let [min, Component::Comma, max] = &args[..] else { return None };
        let min = breadth_of(min, units).filter(|b| !matches!(b, Breadth::Fr(_)))?;
        return Some(TrackSize { min, max: breadth_of(max, units)? });
    }
    let max = breadth_of(c, units)?;
    Some(TrackSize { min: if matches!(max, Breadth::Fr(_)) { Breadth::Auto } else { max }, max })
}

fn breadth_of(c: &Component, units: &Units) -> Option<Breadth> {
    match c {
        Component::Dimension { value, unit } if unit == "fr" => (*value >= 0.0).then(|| Breadth::Fr(in_range(*value))),
        c if auto(c).is_some() => Some(Breadth::Auto),
        c if is_word(c, "min-content") => Some(Breadth::MinContent),
        c if is_word(c, "max-content") => Some(Breadth::MaxContent),
        c => positive_length(c, units).map(Breadth::Length),
    }
}

fn line_of(comps: &[Component]) -> Option<GridLine> {
    let most = MAX_LINE as i32;
    match comps {
        [c] if auto(c).is_some() => Some(GridLine::Auto),
        [c] => integer_of(c).filter(|n| *n != 0).map(|n| GridLine::Number(n.clamp(-most, most))),
        [span, c] | [c, span] if is_word(span, "span") => {
            integer_of(c).filter(|n| *n > 0).map(|n| GridLine::Span(n.min(most).unsigned_abs()))
        }
        _ => None,
    }
}
