//! The widths of inline content, without making lines.

use starfish_style::{BoxSizing, Clear, ComputedStyle, Float, Length};

use super::align::Inlines;
use super::run::{Piece, Run, What, Word};
use super::{Pen, tab_width, text_indent};
use crate::Cx;
use crate::boxtree::{BoxId, BoxKind, BoxTree, Level, style_of};
use crate::intrinsic::content_widths;
use crate::measure::TextMeasurer;
use crate::replaced::replaced_size;
use crate::sizes::{edges, height_limits, width_limits};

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
    let mut inlines = Inlines::new(tree.get(container).style.node(), (0.0, None), cx);
    let indent = Pen::at(text_indent(tree, container, 0.0, cx));
    // The words that stay together, the line so far, the floats beside each other since the last
    // `clear`, and the widest such row on the line.
    let (mut together, mut line) = (indent, indent);
    let (mut row, mut beside) = (0.0f32, 0.0f32);
    let (mut min, mut max) = (0.0f32, 0.0f32);
    // The white space at the end of `together` that takes no room there.
    let mut hang = 0.0;
    let mut last_float = Clear::None;
    let mut asides = run.asides.iter().peekable();
    let mut starts = true;
    let mut after_break = false;
    for i in 0..=run.words.len() {
        let mut word = run.words.get_mut(i);
        if let Some(word) = &mut word {
            inlines.size(word, cx);
        }
        // Whether the line before the word is still to end, and its space to come.
        let mut ends = i > 0 && word.as_ref().is_none_or(|w| w.can_break);
        let glued = !ends;
        let mut space = word.as_ref().is_some_and(|w| w.space_before.is_some());
        while let Some(aside) = asides.next_if(|a| a.word == i) {
            if let Some(word) = word.as_ref().filter(|_| space && aside.after_space) {
                put_space(word, &mut line, starts, &mut together, glued);
                space = false;
            }
            if after_break && !matches!(aside.what, What::Close { .. }) {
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
                What::Out(_) => {}
                What::Open { edge, .. } | What::Close { edge, .. } => {
                    let has_content = matches!(aside.what, What::Open { empty: false, .. });
                    if ends && has_content && !space {
                        (together, hang, ends) = (Pen::default(), 0.0, false);
                    }
                    if edge != 0.0 {
                        together.edge(edge);
                        line.edge(edge);
                        min = min.max(together.end() - hang);
                    }
                }
            }
            max = max.max(line.end() + beside);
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
    let (limits, outside, height) = {
        let style = style_of(cx.styled, b.style);
        let d = edges(&style, 0.0);
        let pb = d.padding.left + d.padding.right + d.border.left + d.border.right;
        let pb_v = d.padding.top + d.padding.bottom + d.border.top + d.border.bottom;
        let outside = d.margin.left + pb + d.margin.right;
        if b.kind == BoxKind::Image {
            let natural = cx.images.get(b.style.node());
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
            return (min + outside, width + outside);
        }
        // Percentages in an anonymous block are of the box around it.
        let height = match b.kind {
            BoxKind::AnonymousBlock => cb_height,
            _ => height.or(height_limits(&style, cb_height, pb_v).known()),
        };
        (width_limits(&style, None, pb), outside, height)
    };
    let (min, max) = match limits.size {
        Some(size) => (size, size),
        None => {
            let widths = content_widths(tree, id, height, cx);
            (widths.min, widths.max)
        }
    };
    (limits.clamp(min) + outside, limits.clamp(max) + outside)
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
