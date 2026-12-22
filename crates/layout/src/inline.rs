// Ported from starfish-rs crates/layout/src/inline.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Inline layout: greedy word-wrap into `LineBox` children with `TextRun`
//! fragments. text-align Left/Center/Right honored (Justify → Left). Line
//! heights and baselines are those of starfish-rs 8866dd1.

use starfish_style::{ComputedStyle, LineHeight, StyledTree, TextAlign};

use crate::boxtree::{BoxId, BoxKind, BoxStyleRef, BoxTree, LayoutBox, style_of};
use crate::dimensions::Rect;
use crate::measure::{FontQuery, LineMetrics, TextMeasurer};

/// How far over the end of a line counts as rounding.
const FITS: f32 = 1.0 / 64.0;

/// Used line height in px.
pub fn used_line_height(style: &ComputedStyle, lm: &LineMetrics) -> f32 {
    match style.line_height {
        LineHeight::Px(v) => v,
        LineHeight::Number(n) => n * style.font_size,
        LineHeight::Normal => lm.normal_line_height(),
    }
}

/// What a line of this style takes above its baseline, and below it. Above is the
/// ascent and half the leading, in whole pixels as browsers do.
fn extent(style: &ComputedStyle, lm: &LineMetrics) -> (f32, f32) {
    let line_height = used_line_height(style, lm);
    let above = lm.ascent + ((line_height - lm.ascent - lm.descent) / 2.0).floor();
    (above, line_height - above)
}

/// A word of the flattened inline run.
struct Word {
    text: String,
    style: BoxStyleRef,
    /// The run whose collapsed whitespace is right before this word.
    space_before: Option<BoxStyleRef>,
}

/// A word placed on a line.
struct PlacedWord {
    text: String,
    style: BoxStyleRef,
    /// From the inline container's content edge.
    x: f32,
    width: f32,
    metrics: LineMetrics,
    /// What its line height takes above and below the baseline.
    above: f32,
    below: f32,
}

/// Flatten the inline subtree of `id` into words in document order. Inline
/// boxes only pass on their text (their box model is ignored in M1).
///
/// `pending_space` threads collapsed whitespace across run boundaries: a run's
/// leading/trailing space sets it so the next word records the space, even
/// though that word may live in a different run. Of spaces that meet, the first
/// one stays (CSS Text 3 §4.1.1).
fn collect_words(
    tree: &BoxTree,
    id: BoxId,
    out: &mut Vec<Word>,
    pending_space: &mut Option<BoxStyleRef>,
) {
    for child in &tree.get(id).children {
        let child_box = tree.get(*child);
        match child_box.kind {
            BoxKind::TextRun => {
                let text = child_box.text.as_deref().unwrap_or_default();
                if text.starts_with(' ') && pending_space.is_none() {
                    *pending_space = Some(child_box.style);
                }
                for word in text.split(' ').filter(|w: &&str| !w.is_empty()) {
                    out.push(Word {
                        text: word.to_string(),
                        style: child_box.style,
                        // Words inside a run are single-space separated.
                        space_before: pending_space.replace(child_box.style),
                    });
                }
                if !text.ends_with(' ') {
                    // The next run's first word abuts directly.
                    *pending_space = None;
                }
            }
            BoxKind::InlineBox => collect_words(tree, *child, out, pending_space),
            // `build_children` leaves no block in an inline box.
            _ => {}
        }
    }
}

/// Break the inline children of `container` (a block whose content x, y and
/// width are set) into lines. Afterwards its children are `LineBox`es, each
/// with one `TextRun` per word. Returns the sum of the line heights.
pub(crate) fn layout_inline<M: TextMeasurer>(
    tree: &mut BoxTree,
    container: BoxId,
    styled: &StyledTree,
    m: &M,
) -> f32 {
    let element = tree.get(container).style.node();
    let origin = tree.get(container).dimensions.content;
    let avail = origin.width;
    // What is read of it is inherited, so an anonymous block has its element's.
    let inherited = style_of(styled, BoxStyleRef::Node(element));
    let strut = extent(&inherited, &m.line_metrics(&FontQuery::of(&inherited)));

    let mut words: Vec<Word> = Vec::new();
    collect_words(tree, container, &mut words, &mut None);

    let widths: Vec<f32> = words
        .iter()
        .map(|w| m.measure(&w.text, &FontQuery::of(&style_of(styled, w.style))))
        .collect();
    // A line breaks only at a space, so what has to fit is a word together with
    // all that are joined to it.
    let mut joined = widths.clone();
    for i in (1..words.len()).rev() {
        if words[i].space_before.is_none() {
            joined[i - 1] += joined[i];
        }
    }

    // Greedy line breaking.
    let mut lines: Vec<Vec<PlacedWord>> = Vec::new();
    let mut cur: Vec<PlacedWord> = Vec::new();
    let mut cursor_x = 0.0f32;
    for (i, word) in words.into_iter().enumerate() {
        let word_style = style_of(styled, word.style);
        let font = FontQuery::of(&word_style);
        let width = widths[i];
        let space = word.space_before.map_or(0.0, |run| {
            m.measure(" ", &FontQuery::of(&style_of(styled, run)))
        });
        let metrics = m.line_metrics(&font);
        let (above, below) = extent(&word_style, &metrics);

        let x = if cur.is_empty() {
            0.0
        } else if word.space_before.is_none() || cursor_x + space + joined[i] <= avail + FITS {
            cursor_x + space
        } else {
            lines.push(std::mem::take(&mut cur));
            0.0
        };
        cursor_x = x + width;
        cur.push(PlacedWord {
            text: word.text,
            style: word.style,
            x,
            width,
            metrics,
            above,
            below,
        });
    }
    if !cur.is_empty() {
        lines.push(cur);
    }

    // Build LineBox children with absolute geometry.
    let mut line_y = 0.0f32;
    let mut line_boxes: Vec<BoxId> = Vec::new();
    for line in lines {
        // The strut: a line is at least as high as one in the container's font
        // (CSS 2.1 §10.8.1).
        let baseline = line.iter().map(|w| w.above).fold(strut.0, f32::max);
        let below = line.iter().map(|w| w.below).fold(strut.1, f32::max);
        let height = baseline + below;

        let used_width = line.iter().map(|w| w.x + w.width).fold(0.0f32, f32::max);
        let slack = (avail - used_width).max(0.0);
        let offset = match inherited.text_align {
            TextAlign::Right => slack,
            TextAlign::Center => slack / 2.0,
            TextAlign::Left | TextAlign::Justify => 0.0,
        };

        let top = origin.y + line_y;
        let mut line_box = LayoutBox::new(BoxKind::LineBox, BoxStyleRef::Anonymous(element));
        line_box.baseline = baseline;
        line_box.dimensions.content = Rect {
            x: origin.x,
            y: top,
            width: avail,
            height,
        };
        for w in line {
            let mut run = LayoutBox::new(BoxKind::TextRun, w.style);
            run.text = Some(w.text);
            run.dimensions.content = Rect {
                x: origin.x + offset + w.x,
                y: top + (baseline - w.metrics.ascent),
                width: w.width,
                height: w.metrics.ascent + w.metrics.descent,
            };
            line_box.children.push(tree.push(run));
        }
        line_boxes.push(tree.push(line_box));
        line_y += height;
    }

    tree.get_mut(container).children = line_boxes;
    line_y
}
