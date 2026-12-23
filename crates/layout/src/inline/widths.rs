//! The widths of inline content, without making lines.

use starfish_style::{BoxSizing, Clear, ComputedStyle, Float, Length};

use super::Pen;
use super::align::Inlines;
use super::run::{Piece, Run, What};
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
    let mut run = Run::of(tree, container, cx.doc);
    let mut inlines = Inlines::new(tree.get(container).style.node(), (0.0, None), cx);
    // The words that stay together, the line so far, the floats beside each other since the last
    // `clear`, and the widest such row on the line.
    let (mut together, mut line) = (Pen::default(), Pen::default());
    let (mut row, mut beside) = (0.0f32, 0.0f32);
    let (mut min, mut max) = (0.0f32, 0.0f32);
    let mut last_float = Clear::None;
    let mut asides = run.asides.iter().peekable();
    let mut starts = true;
    for i in 0..=run.words.len() {
        while let Some(aside) = asides.next_if(|a| a.word == i) {
            let What::Out(id) = aside.what else { continue };
            if tree.get(id).level != Level::Float {
                continue;
            }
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
            max = max.max(line.end() + beside);
        }
        let glued = i < run.words.len() && run.is_glued(i);
        let Some(word) = run.words.get_mut(i) else {
            break;
        };
        if matches!(word.piece, Piece::Break) {
            (line, row, beside) = (Pen::default(), 0.0, 0.0);
            (last_float, starts) = (Clear::None, true);
            continue;
        }
        inlines.size(word, cx);
        let (narrow, wide) = match word.piece {
            Piece::Atom(id, _) => outer_widths(tree, id, height, None, cx),
            _ => (word.width, word.width),
        };
        if !glued {
            together = Pen::default();
        }
        together.put(word, narrow);
        min = min.max(together.end());
        if !starts && word.space_before.is_some() {
            line.space(word);
        }
        line.put(word, wide);
        max = max.max(line.end() + beside);
        starts = false;
    }
    (min, max.max(min))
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
