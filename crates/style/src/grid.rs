// Ported from starfish-rs crates/style/src/grid.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The tracks of a grid, its areas, and the lines of its items (CSS Grid 1 §7, §8).

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use starfish_css::{Component, parse_words};

use crate::computed::{ComputedStyle, Length};
use crate::properties::{auto, in_range, integer_of, is_slash, is_word, single};
use crate::values::{Units, positive_length};
use crate::vars::is_name;

/// The highest number of a line, a span and a `repeat()`. Chrome goes up to ten million.
pub const MAX_LINE: u32 = 10_000;

/// The longest value, in bytes. The elements of a rule share what is read, but each of them looks for its names.
// shortcut: a longer one is not read; raise it if a page needs more.
pub(crate) const MAX_VALUE: usize = 16 * 1024;

/// The most lines that the names in the `repeat()`s of a value have, each name counted by itself.
// shortcut: a list with more is not read; raise it if a page needs more.
const MAX_NAMED: usize = 100_000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Breadth {
    /// Not `Auto`.
    Length(Length),
    MinContent,
    MaxContent,
    Auto,
    /// Only a maximum.
    Fr(f32),
    /// Only a maximum: `max-content`, but no more than this.
    FitContent(Length),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackSize {
    pub min: Breadth,
    pub max: Breadth,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrackList {
    /// Track sizes, and how often they come one after the other: 0 for those of `repeat`. None of them is empty.
    pub tracks: Vec<(u32, Vec<TrackSize>)>,
    /// The lines that have a name, from 0 and in order, with the tracks of `repeat` there once.
    pub lines: BTreeMap<String, Vec<u32>>,
    pub repeat: Option<AutoRepeat>,
}

/// `repeat(auto-fill, ..)`, or `auto-fit`.
#[derive(Debug, Clone, PartialEq)]
pub struct AutoRepeat {
    /// `auto-fit`.
    pub fits: bool,
    /// The line it starts at.
    pub line: u32,
    /// The names that are at its start or end, and so between two of its repetitions.
    pub joints: BTreeSet<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Areas {
    /// The first and the last line of each, from 0, across and down.
    pub lines: BTreeMap<String, [[u32; 2]; 2]>,
    /// The columns and the rows of all.
    pub size: [u32; 2],
}

/// The numbers are within ±`MAX_LINE`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum GridLine {
    #[default]
    Auto,
    /// Not 0. From the end if it is negative.
    Number(i32),
    Span(u32),
    /// The number is 0 if there is none. Then the name can be that of an area, too.
    Name(Rc<str>, i32),
    SpanName(Rc<str>, u32),
}

/// The properties of a grid and of an item in one. The default has their initial values.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GridStyle {
    /// None is `none`.
    pub columns: Option<Rc<TrackList>>,
    pub rows: Option<Rc<TrackList>>,
    pub areas: Option<Rc<Areas>>,
    /// None is `auto`.
    pub auto_columns: Option<Rc<Vec<TrackSize>>>,
    pub auto_rows: Option<Rc<Vec<TrackSize>>>,
    /// `grid-auto-flow: column`.
    pub by_column: bool,
    /// The start and the end.
    pub column: [GridLine; 2],
    pub row: [GridLine; 2],
}

impl GridStyle {
    /// As how many components its lists and areas count, but for the lines from a `repeat()`.
    pub(crate) fn components(&self) -> usize {
        let of = |list: &TrackList| list.lines.len() + list.tracks.iter().map(|(_, sizes)| sizes.len()).sum::<usize>();
        let lists: usize = [&self.columns, &self.rows].into_iter().flatten().map(|list| of(list)).sum();
        let sizes: usize = [&self.auto_columns, &self.auto_rows].into_iter().flatten().map(|sizes| sizes.len()).sum();
        lists + sizes + self.areas.as_ref().map_or(0, |areas| areas.lines.len())
    }
}

/// Copies what the property `name` sets. `false` if it is none of a grid.
pub(crate) fn copy(style: &mut ComputedStyle, from: &GridStyle, name: &str) -> bool {
    let parts: &[&str] = match name {
        "grid" => &["grid-template", "grid-auto-columns", "grid-auto-rows", "grid-auto-flow"],
        "grid-template" => &["grid-template-columns", "grid-template-rows", "grid-template-areas"],
        "grid-area" => &["grid-column", "grid-row"],
        _ => &[],
    };
    if !parts.is_empty() {
        return parts.iter().all(|part| copy(style, from, part));
    }
    let grid = Rc::make_mut(style.grid.get_or_insert_with(Rc::default));
    match name {
        "grid-template-columns" => grid.columns = from.columns.clone(),
        "grid-template-rows" => grid.rows = from.rows.clone(),
        "grid-template-areas" => grid.areas = from.areas.clone(),
        "grid-auto-columns" => grid.auto_columns = from.auto_columns.clone(),
        "grid-auto-rows" => grid.auto_rows = from.auto_rows.clone(),
        "grid-auto-flow" => grid.by_column = from.by_column,
        "grid-column-start" => grid.column[0] = from.column[0].clone(),
        "grid-column-end" => grid.column[1] = from.column[1].clone(),
        "grid-row-start" => grid.row[0] = from.row[0].clone(),
        "grid-row-end" => grid.row[1] = from.row[1].clone(),
        "grid-column" => grid.column = from.column.clone(),
        "grid-row" => grid.row = from.row.clone(),
        _ => return false,
    }
    true
}

/// What the property `name` sets with this value, for [`copy`]. `None` if it does not take it. Adds to `named` how many
/// lines it made for the names in `repeat()`s, also then.
pub(crate) fn parse(name: &str, raw: &str, units: &Units, named: &mut usize) -> Option<GridStyle> {
    let comps = &parse_words(raw)[..];
    // A side that is left out has the name of the one before it, if that is only a name.
    let lines = |most: usize| -> Option<[GridLine; 4]> {
        let sides: Option<Vec<GridLine>> = comps.split(is_slash).map(line_of).collect();
        let mut sides = sides.filter(|s| s.len() <= most)?;
        while sides.len() < 4 {
            let before = &sides[sides.len().saturating_sub(2)];
            sides.push(if matches!(before, GridLine::Name(_, 0)) { before.clone() } else { GridLine::Auto });
        }
        sides.try_into().ok()
    };
    let is = |c: &Component, word: &str| is_word(c, word);
    let mut grid = GridStyle::default();
    match name {
        "grid-template-columns" => grid.columns = list_of(comps, units, named)?,
        "grid-template-rows" => grid.rows = list_of(comps, units, named)?,
        "grid-template-areas" if matches!(comps, [c] if is_word(c, "none")) => {}
        "grid-template-areas" if comps.iter().all(is_text) => grid.areas = Some(areas_of(comps)?),
        "grid-auto-columns" => grid.auto_columns = Some(sizes_of(comps, units)?),
        "grid-auto-rows" => grid.auto_rows = Some(sizes_of(comps, units)?),
        "grid-auto-flow" => {
            // `dense` does nothing (docs/PLAN-M6.md, 1.3).
            let axis = match comps {
                [c] if is(c, "dense") => return Some(grid),
                [c] => c,
                [c, dense] | [dense, c] if is(dense, "dense") => c,
                _ => return None,
            };
            grid.by_column = is(axis, "column");
            if !grid.by_column && !is(axis, "row") {
                return None;
            }
        }
        "grid-column-start" => [grid.column[0], ..] = lines(1)?,
        "grid-column-end" => [grid.column[1], ..] = lines(1)?,
        "grid-row-start" => [grid.row[0], ..] = lines(1)?,
        "grid-row-end" => [grid.row[1], ..] = lines(1)?,
        "grid-column" => [grid.column[0], grid.column[1], ..] = lines(2)?,
        "grid-row" => [grid.row[0], grid.row[1], ..] = lines(2)?,
        "grid-area" => [grid.row[0], grid.column[0], grid.row[1], grid.column[1]] = lines(4)?,
        "grid-template" => return template_of(comps, units, named),
        "grid" => {
            let Some(slash) = comps.iter().position(is_slash) else { return template_of(comps, units, named) };
            let (rows, columns) = (&comps[..slash], &comps[slash + 1..]);
            let sizes = |rest: &[Component]| if rest.is_empty() { Some(None) } else { sizes_of(rest, units).map(Some) };
            if let Some(rest) = after_auto_flow(rows) {
                (grid.auto_rows, grid.columns) = (sizes(rest)?, list_of(columns, units, named)?);
            } else if let Some(rest) = after_auto_flow(columns) {
                (grid.auto_columns, grid.rows, grid.by_column) = (sizes(rest)?, list_of(rows, units, named)?, true);
            } else {
                return template_of(comps, units, named);
            }
        }
        _ => return None,
    }
    Some(grid)
}

/// What is after an `auto-flow`, with which `dense` does nothing.
fn after_auto_flow(comps: &[Component]) -> Option<&[Component]> {
    let is = |c: &Component, word: &str| is_word(c, word);
    match comps {
        [a, b, rest @ ..] if is(a, "auto-flow") && is(b, "dense") || is(a, "dense") && is(b, "auto-flow") => Some(rest),
        [a, rest @ ..] if is(a, "auto-flow") => Some(rest),
        _ => None,
    }
}

fn is_text(c: &Component) -> bool {
    matches!(c, Component::Str(_))
}

fn is_raw(c: &Component, text: &str) -> bool {
    matches!(c, Component::Raw(raw) if raw == text)
}

/// `none`, sizes for rows `/` others for columns, or a text for each row of areas, which can have a size after it.
fn template_of(comps: &[Component], units: &Units, named: &mut usize) -> Option<GridStyle> {
    let mut grid = GridStyle::default();
    if matches!(comps, [c] if is_word(c, "none")) {
        return Some(grid);
    }
    let mut sides = comps.splitn(2, is_slash);
    let (rows, columns) = (sides.next()?, sides.next());
    if !rows.iter().any(is_text) {
        (grid.rows, grid.columns) = (list_of(rows, units, named)?, list_of(columns?, units, named)?);
        return Some(grid);
    }
    grid.areas = Some(areas_of(rows)?);
    let mut list = TrackList::default();
    let mut sizes = Vec::new();
    let count = rows.iter().filter(|c| is_text(c)).count();
    for (line, mut rest) in rows.split(is_text).enumerate() {
        if line > 0 {
            sizes.push(match rest.split_first() {
                Some((c, after)) if !is_raw(c, "[") => {
                    rest = after;
                    size_of(c, units)?
                }
                _ => TrackSize { min: Breadth::Auto, max: Breadth::Auto },
            });
        }
        // The row before the line and the one after it can each have names for it.
        for _ in 0..if line == 0 || line == count { 1 } else { 2 } {
            if !rest.is_empty() {
                rest = list.read_names(rest, line as u32)?;
            }
        }
        if !rest.is_empty() {
            return None;
        }
    }
    list.tracks.push((1, sizes));
    grid.rows = Some(Rc::new(list));
    if let Some(columns) = columns {
        grid.columns = Some(Rc::new(tracks_of(columns, units, None)?));
    }
    Some(grid)
}

/// The areas in the texts of `comps`, one for each row.
fn areas_of(comps: &[Component]) -> Option<Rc<Areas>> {
    let is_blank = |c: char| c.is_ascii_whitespace();
    // With how many cells each has.
    let mut found: BTreeMap<&str, ([[u32; 2]; 2], u32)> = BTreeMap::new();
    let mut size = [0, 0];
    for c in comps {
        let Component::Str(text) = c else { continue };
        let mut rest = text.trim_start_matches(is_blank);
        let mut column = 0;
        while !rest.is_empty() {
            let is_empty = rest.starts_with('.');
            let len = rest.find(|c: char| if is_empty { c != '.' } else { !is_name(c) }).unwrap_or(rest.len());
            if len == 0 {
                return None;
            }
            if !is_empty {
                let area = found.entry(&rest[..len]).or_insert(([[column, 0], [size[1], 0]], 0));
                area.0[0] = [area.0[0][0].min(column), area.0[0][1].max(column + 1)];
                area.0[1][1] = size[1] + 1;
                area.1 += 1;
            }
            column += 1;
            rest = rest[len..].trim_start_matches(is_blank);
        }
        if column == 0 || (size[1] > 0 && column != size[0]) {
            return None;
        }
        size = [column, size[1] + 1];
    }
    let mut lines = BTreeMap::new();
    for (name, (area, cells)) in found {
        let [across, down] = area.map(|[from, to]| to - from);
        if across * down != cells {
            return None;
        }
        lines.insert(name.to_string(), area);
    }
    (size[1] > 0).then(|| Rc::new(Areas { lines, size }))
}

/// `none`, or sizes with some in a `repeat()`. The outer `None` is for what is not valid.
fn list_of(comps: &[Component], units: &Units, named: &mut usize) -> Option<Option<Rc<TrackList>>> {
    if matches!(comps, [c] if is_word(c, "none")) {
        return Some(None);
    }
    Some(Some(Rc::new(tracks_of(comps, units, Some(named))?)))
}

/// Sizes, with names before and after each. Without `named`, which is for `repeat()`, they are in one part.
fn tracks_of(comps: &[Component], units: &Units, mut named: Option<&mut usize>) -> Option<TrackList> {
    let mut list = TrackList::default();
    let mut count = 0;
    let mut rest = comps;
    let mut has_names = false;
    while let Some((c, after)) = rest.split_first() {
        if !has_names && is_raw(c, "[") {
            rest = list.read_names(rest, count)?;
            has_names = true;
            continue;
        }
        (rest, has_names) = (after, false);
        if let (Some(named), Component::Function { name, raw_args }) = (&mut named, c) && name == "repeat" {
            let args = parse_words(raw_args);
            let [times, Component::Comma, args @ ..] = &args[..] else { return None };
            let auto = ["auto-fill", "auto-fit"].iter().position(|word| is_word(times, word));
            let times = match auto {
                Some(_) if list.repeat.is_some() => return None,
                Some(_) => 1,
                None => integer_of(times).filter(|n| *n > 0)?.unsigned_abs().min(MAX_LINE),
            };
            let mut inner = tracks_of(args, units, None)?;
            let (_, sizes) = inner.tracks.pop()?;
            let len = sizes.len() as u32;
            let more = inner.lines.values().map(|lines| lines.len() * times as usize).sum::<usize>();
            if **named + more > MAX_NAMED {
                return None;
            }
            **named += more;
            if let Some(auto) = auto {
                let at_edge = |(_, lines): &(&String, &Vec<u32>)| lines.contains(&0) || lines.contains(&len);
                let joints = inner.lines.iter().filter(at_edge).map(|(name, _)| name.clone()).collect();
                list.repeat = Some(AutoRepeat { fits: auto == 1, line: count, joints });
            }
            for (name, lines) in inner.lines {
                let all = list.lines.entry(name).or_default();
                for i in 0..times {
                    for line in &lines {
                        add_line(all, count + i * len + line);
                    }
                }
            }
            count += times * len;
            list.tracks.push((if auto.is_some() { 0 } else { times }, sizes));
        } else {
            let size = size_of(c, units)?;
            count += 1;
            match list.tracks.last_mut() {
                Some((1, sizes)) => sizes.push(size),
                _ => list.tracks.push((1, vec![size])),
            }
        }
    }
    // Beside an `auto-fill` each has to say how large it is.
    let is_known = |s: &TrackSize| matches!(s.min, Breadth::Length(_)) || matches!(s.max, Breadth::Length(_));
    let is_valid = count > 0 && (list.repeat.is_none() || list.tracks.iter().flat_map(|t| &t.1).all(is_known));
    is_valid.then_some(list)
}

/// Adds a line that is not before the others. A name is only once at each.
fn add_line(lines: &mut Vec<u32>, line: u32) {
    if lines.last() != Some(&line) {
        lines.push(line);
    }
}

impl TrackList {
    /// Reads the names in the `[]` that `comps` starts with, for `line`, and gives what is after it.
    fn read_names<'a>(&mut self, comps: &'a [Component], line: u32) -> Option<&'a [Component]> {
        let end = comps.iter().position(|c| is_raw(c, "]"))?;
        let ([open, names @ ..], after) = (&comps[..end], &comps[end + 1..]) else { return None };
        if !is_raw(open, "[") {
            return None;
        }
        for name in names {
            add_line(self.lines.entry(name_of(name)?.to_string()).or_default(), line);
        }
        Some(after)
    }
}

fn name_of(c: &Component) -> Option<&str> {
    let no_names = ["auto", "span", "default", "inherit", "initial", "unset", "revert", "revert-layer"];
    match c {
        Component::Keyword(name) if !no_names.iter().any(|word| is_word(c, word)) => Some(name),
        _ => None,
    }
}

fn sizes_of(comps: &[Component], units: &Units) -> Option<Rc<Vec<TrackSize>>> {
    let sizes: Option<Vec<TrackSize>> = comps.iter().map(|c| size_of(c, units)).collect();
    sizes.filter(|s| !s.is_empty()).map(Rc::new)
}

fn size_of(c: &Component, units: &Units) -> Option<TrackSize> {
    if let Component::Function { name, raw_args } = c && name == "minmax" {
        let args = parse_words(raw_args);
        let [min, Component::Comma, max] = &args[..] else { return None };
        let min = breadth_of(min, units).filter(|b| !matches!(b, Breadth::Fr(_)))?;
        return Some(TrackSize { min, max: breadth_of(max, units)? });
    }
    if let Component::Function { name, raw_args } = c && name == "fit-content" {
        let most = single(&parse_words(raw_args), |c| positive_length(c, units))?;
        return Some(TrackSize { min: Breadth::Auto, max: Breadth::FitContent(most) });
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

/// `auto`, or a number and a name in any order, and before or after them `span`.
fn line_of(comps: &[Component]) -> Option<GridLine> {
    let most = MAX_LINE as i32;
    let (span, rest) = match comps {
        [c] if auto(c).is_some() => return Some(GridLine::Auto),
        [c, rest @ ..] | [rest @ .., c] if is_word(c, "span") => (true, rest),
        _ => (false, comps),
    };
    let (number, name) = match rest {
        [a, b] if name_of(a).is_some() => (Some(integer_of(b)?), name_of(a)),
        [a, b] => (Some(integer_of(a)?), Some(name_of(b)?)),
        [c] if name_of(c).is_some() => (None, name_of(c)),
        [c] => (Some(integer_of(c)?), None),
        _ => return None,
    };
    if number == Some(0) || (span && number.is_some_and(|n| n < 0)) {
        return None;
    }
    let number = number.map(|n| n.clamp(-most, most));
    Some(match (name, number) {
        (None, number) if span => GridLine::Span(number?.unsigned_abs()),
        (None, number) => GridLine::Number(number?),
        (Some(name), number) if span => GridLine::SpanName(name.into(), number.unwrap_or(1).unsigned_abs()),
        (Some(name), number) => GridLine::Name(name.into(), number.unwrap_or(0)),
    })
}
