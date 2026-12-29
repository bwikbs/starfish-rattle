//! The widths of inline content, without making lines.

use starfish_style::{BoxSizing, Clear, ComputedStyle, Float, Length};

use super::align::Inlines;
use super::run::{Piece, Run, What, Word};
use super::{Pen, tab_width, text_indent};
use crate::Cx;
use crate::boxtree::{BoxId, BoxKind, BoxTree, Level, TablePart, style_of};
use crate::intrinsic::content_widths;
use crate::measure::TextMeasurer;
use crate::replaced::{drop_percent_limits, natural, replaced_size};
use crate::sizes::{cut_up, height_limits, width_limits};

/// The `(min, max)` widths of the inline children, without making lines. For `content_widths`.
/// `height` is what percentages of a height are of.
pub(crate) fn inline_widths<M: TextMeasurer>(
    tree: &mut BoxTree,
    container: BoxId,
    height: Option<f32>,
    cx: &Cx<M>,
) -> (f32, f32) {
    let is_block = |c: &BoxId| tree.get(*c).level == Level::Block;
    if tree.get(container).children.iter().any(is_block) {
        // Not lines: as wide as there is room.
        return (0.0, f32::INFINITY);
    }
    let mut run = Run::of(tree, container, 0.0, cx);
    run.keep_images(tree, container, cx);
    let mut inlines = Inlines::new(tree.get(container).style.node(), (0.0, None), cx);
    for word in &mut run.words {
        inlines.size(word, cx);
    }
    run.split_words(None, cx);
    let indent = Pen::at(text_indent(tree, container, 0.0, cx));
    // The words that stay together, the line so far, the floats beside each other since the last
    // `clear`, and the widest such row on the line.
    let (mut together, mut line) = (indent, indent);
    let (mut row, mut beside) = (0.0f32, 0.0f32);
    let (mut min, mut max) = (0.0f32, 0.0f32);
    // The white space at the end of `together` that takes no room there.
    let mut hang = 0.0;
    // The widest word of the text before, and the edges after that. As in Chrome, both are together
    // where a line can end after the edges, whichever word they are at.
    let mut widest = f32::NEG_INFINITY;
    let mut last_float = Clear::None;
    let mut asides = run.asides.iter().peekable();
    let mut starts = true;
    let mut after_break = false;
    for i in 0..=run.words.len() {
        let word = run.words.get(i);
        // Whether the line before the word is still to end, and its space to come.
        let mut ends = i > 0 && word.as_ref().is_none_or(|w| w.can_break);
        let glued = !ends;
        // Whether it ends after the edges, too: any space is before them, in the text they are at.
        let after_edges = word
            .as_ref()
            .is_none_or(|w| w.can_break && (w.space_before.is_none() || w.space_goes_on));
        let mut space = word.as_ref().is_some_and(|w| w.space_before.is_some());
        while let Some(aside) = asides.next_if(|a| a.word == i) {
            if let Some(word) = word.as_ref().filter(|_| space && aside.after_space) {
                put_space(word, &mut line, starts, &mut together, glued);
                space = false;
            }
            if after_break && !matches!(aside.what, What::Close { .. }) {
                (min, widest) = (min.max(widest), f32::NEG_INFINITY);
                (together, line, after_break) = (Pen::default(), Pen::default(), false);
            }
            match aside.what {
                What::Out(id) if tree.get(id).level == Level::Float => {
                    let (float, clear) = {
                        let style = style_of(cx.styled, tree.get(id).style);
                        (style.float, style.clear)
                    };
                    let (narrow, wide) = outer_widths(tree, id, height, None, cx);
                    min = min.max(narrow);
                    // Below the last one, as Chrome has it. All of the line can be beside either.
                    if last_float != Clear::None && (clear == last_float || clear == Clear::Both) {
                        row = 0.0;
                    }
                    row += wide.max(0.0);
                    beside = beside.max(row);
                    last_float = match float {
                        Float::Right => Clear::Right,
                        _ => Clear::Left,
                    };
                }
                What::Out(_) => widest = f32::NEG_INFINITY,
                What::Open { edge, .. } | What::Close { edge, .. } => {
                    let has_content = matches!(aside.what, What::Open { empty: false, .. });
                    if ends && has_content && !space {
                        (together, hang, ends) = (Pen::default(), 0.0, false);
                        if after_edges {
                            min = min.max(widest);
                        }
                        widest = f32::NEG_INFINITY;
                    }
                    if edge != 0.0 {
                        together.edge(edge);
                        line.edge(edge);
                        widest += edge;
                        min = min.max(together.end() - hang);
                    }
                }
            }
            max = max.max(line.end() + beside);
        }
        if after_edges || after_break {
            min = min.max(widest);
        }
        let Some(word) = word else {
            break;
        };
        if after_break {
            (together, line, after_break) = (Pen::default(), Pen::default(), false);
        }
        if matches!(word.piece, Piece::Break(_)) {
            after_break = true;
            (row, beside, hang) = (0.0, 0.0, 0.0);
            (last_float, starts) = (Clear::None, true);
            continue;
        }
        if space {
            put_space(word, &mut line, starts, &mut together, glued);
        }
        if ends {
            (together, hang) = (Pen::default(), 0.0);
        }
        let (narrow, wide) = match word.piece {
            Piece::Atom(id, _) => outer_widths(tree, id, height, None, cx),
            _ if word.is_tab() => (
                tab_width(together.end(), word.width),
                tab_width(line.end(), word.width),
            ),
            _ => (word.width, word.width),
        };
        together.put(word, narrow);
        // As in Chrome, the kerning with what is on the next line stays.
        if word.has_soft_hyphen() {
            together.end_line(&run, i);
        }
        if !word.goes_on || word.space_before.is_some() && !word.space_goes_on {
            widest = f32::NEG_INFINITY;
        }
        // One that is not the first on its line only counts with what is before it.
        if matches!(word.piece, Piece::Text(_)) && (!glued || together.start == 0.0) {
            widest = widest.max(cut_up(narrow - word.hang));
        }
        hang = word.hang_after(hang, narrow, glued);
        min = min.max(together.end() - hang);
        line.put(word, wide);
        max = max.max(line.end() + beside);
        starts = false;
    }
    (min, max.max(min))
}

/// Put the space before `word` on the line, which has it not at its start, and, if `glued`, between the
/// words that stay together.
fn put_space(word: &Word, line: &mut Pen, starts: bool, together: &mut Pen, glued: bool) {
    if starts {
        return;
    }
    line.space(word);
    if glued {
        together.space(word);
    }
}

/// The `(min, max)` widths of the margin box of a box whose width follows its content, for the
/// widths of the box it is in. Percentages, which are of that one, count as `auto`, and as 0 at the
/// edges. Those of a height are of `cb_height`, if it is known. `height` is a content height that is
/// given in place of its own.
pub(crate) fn outer_widths<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    cb_height: Option<f32>,
    height: Option<f32>,
    cx: &Cx<M>,
) -> (f32, f32) {
    let b = tree.get(id);
    if b.kind == BoxKind::Image {
        return image_widths(tree, id, cb_height, height, cx);
    }
    let (mut limits, outside, height) = {
        let style = style_of(cx.styled, b.style);
        let d = b.edges(&style, 0.0);
        let pb = d.padding.left + d.padding.right + d.border.left + d.border.right;
        let pb_v = d.padding.top + d.padding.bottom + d.border.top + d.border.bottom;
        let outside = d.margin.left + pb + d.margin.right;
        // Percentages in an anonymous block are of the box around it.
        let height = match b.kind {
            BoxKind::AnonymousBlock => cb_height,
            _ => height
                .or(height_limits(&style, cb_height, pb_v).known())
                .or(cb_height.filter(|_| tree.memo[id.index()].passes_height)),
        };
        (width_limits(&style, None, pb), outside, height)
    };
    if tree.get(id).part == Some(TablePart::Table) {
        // It is no narrower than its columns.
        limits.min = limits.min.max(content_widths(tree, id, height, cx).min);
    }
    let (min, max) = match limits.size {
        Some(size) => (size, size),
        None => {
            let widths = content_widths(tree, id, height, cx);
            (widths.min, widths.max)
        }
    };
    (limits.clamp(min) + outside, limits.clamp(max) + outside)
}

/// `outer_widths` of the image `id`.
// Apart from that, which nests: a style takes a lot of stack.
fn image_widths<M: TextMeasurer>(
    tree: &BoxTree,
    id: BoxId,
    cb_height: Option<f32>,
    height: Option<f32>,
    cx: &Cx<M>,
) -> (f32, f32) {
    let b = tree.get(id);
    let mut style = style_of(cx.styled, b.style);
    if tree.memo[id.index()].passes_height {
        drop_percent_limits(style.to_mut());
    }
    let d = b.edges(&style, 0.0);
    let pb = d.padding.left + d.padding.right + d.border.left + d.border.right;
    let pb_v = d.padding.top + d.padding.bottom + d.border.top + d.border.bottom;
    let outside = d.margin.left + pb + d.margin.right;
    // There is no room yet. As in Chrome, one with a percentage has the width of one without a ratio.
    let room = if style.width.has_percent() { 300.0 } else { 0.0 };
    let natural = natural(b.style.node(), cx).filled(room);
    let (width, _) = match height {
        Some(h) => replaced_size(&with_height(&style, h, pb_v), natural, None, None),
        None => replaced_size(&style, natural, None, cb_height),
    };
    // It gives way to a percentage, down to its minimum (CSS Sizing 3 §5.2.2).
    let gives_way = style.width.has_percent() || style.max_width.has_percent();
    let min = if gives_way {
        width_limits(&style, None, pb).min
    } else {
        width
    };
    (min + outside, width + outside)
}

/// The style of an image whose content is `height` high.
fn with_height(style: &ComputedStyle, height: f32, pb_v: f32) -> ComputedStyle {
    let outside = match style.box_sizing {
        BoxSizing::ContentBox => 0.0,
        BoxSizing::BorderBox => pb_v,
    };
    let mut style = style.clone();
    style.height = Length::Px(height + outside);
    (style.min_height, style.max_height) = (Length::Auto, Length::Auto);
    style
}
