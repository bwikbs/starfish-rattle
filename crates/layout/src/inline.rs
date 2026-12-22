// Ported from starfish-rs crates/layout/src/inline.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Inline layout: greedy word-wrap into `LineBox` children with `TextRun`
//! fragments and atomic boxes. text-align Left/Center/Right honored (Justify → Left). Line
//! heights and baselines are those of starfish-rs 8866dd1.

use starfish_dom::NodeId;
use starfish_style::{ComputedStyle, LineHeight, TextAlign};

use crate::Cx;
use crate::absolute::{move_relative, set_static_position};
use crate::block::{Content, Given, Pass, layout_fitted};
use crate::boxtree::{BoxId, BoxKind, BoxStyleRef, BoxTree, LayoutBox, Level, style_of, translate};
use crate::dimensions::{Dimensions, Rect};
use crate::float::{FloatContext, place_float};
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

/// What a line is filled with.
enum Piece {
    Text(String),
    /// An `InlineBlock` or `Image`.
    Atom(BoxId),
}

/// A word or atomic box of the flattened inline run.
struct Word {
    piece: Piece,
    style: BoxStyleRef,
    /// The run whose collapsed whitespace is right before this word.
    space_before: Option<BoxStyleRef>,
}

/// The inline children of a block, flattened, in document order.
#[derive(Default)]
struct Run {
    words: Vec<Word>,
    /// The `Float` and `Positioned` boxes, each with the index of the word after it.
    out_of_flow: Vec<(usize, BoxId)>,
    marker: Option<BoxId>,
    /// Threads collapsed whitespace across the text boxes: a leading or trailing space sets it so
    /// that the next word records the space, even though that word may live in a different box. Of
    /// spaces that meet, the first one stays (CSS Text 3 §4.1.1).
    pending_space: Option<BoxStyleRef>,
}

/// A word placed on a line.
struct PlacedWord {
    piece: Piece,
    style: BoxStyleRef,
    /// From the inline container's content edge.
    x: f32,
    width: f32,
    /// From the baseline up to the top of the box, and its height.
    ascent: f32,
    height: f32,
    /// What it takes of the line above and below the baseline.
    above: f32,
    below: f32,
}

struct Line {
    words: Vec<PlacedWord>,
    /// From the top of the container's content box.
    top: f32,
    baseline: f32,
    height: f32,
}

/// Flatten the inline subtree of `id`. Inline boxes only pass on their content (they have no box
/// model of their own).
fn collect(tree: &BoxTree, id: BoxId, run: &mut Run) {
    for child in &tree.get(id).children {
        let b = tree.get(*child);
        if matches!(b.level, Level::Float | Level::Positioned) {
            run.out_of_flow.push((run.words.len(), *child));
            continue;
        }
        match b.kind {
            BoxKind::TextRun => {
                let text = b.text.as_deref().unwrap_or_default();
                if text.starts_with(' ') && run.pending_space.is_none() {
                    run.pending_space = Some(b.style);
                }
                for word in text.split(' ').filter(|w: &&str| !w.is_empty()) {
                    run.words.push(Word {
                        piece: Piece::Text(word.to_string()),
                        style: b.style,
                        // Words inside a text box are single-space separated.
                        space_before: run.pending_space.replace(b.style),
                    });
                }
                if !text.ends_with(' ') {
                    // The next box's first word abuts directly.
                    run.pending_space = None;
                }
            }
            BoxKind::InlineBox => collect(tree, *child, run),
            BoxKind::InlineBlock | BoxKind::Image => run.words.push(Word {
                piece: Piece::Atom(*child),
                style: b.style,
                space_before: run.pending_space.take(),
            }),
            BoxKind::Marker => run.marker = Some(*child),
            // `build_children` leaves no block in an inline box.
            _ => {}
        }
    }
}

/// Break the inline children of `container` (a block whose content x, y and width are set) into
/// lines. `Place` turns its `children` into `LineBox`es, each with one `TextRun` per word and the
/// atomic boxes; the other passes only return the height and the baselines. Floats do not count in
/// the height. `cb_height` is the height that percentages in it are of.
// shortcut: no line makes room for a float, each of which goes to the line it is met on, atomic
// boxes have their bottom on the baseline, `<br>` breaks no line and markers are not moved to the
// left; the package INLINE does all that.
pub(crate) fn layout_inline<M: TextMeasurer>(
    tree: &mut BoxTree,
    container: BoxId,
    cb_height: Option<f32>,
    pass: Pass,
    floats: &mut FloatContext,
    cx: &Cx<M>,
) -> Content {
    let is_line = |c: &BoxId| tree.get(*c).kind == BoxKind::LineBox;
    debug_assert!(
        !tree.get(container).children.iter().any(is_line),
        "a box is placed only once"
    );
    let mut cb = tree.get(container).dimensions;
    cb.content.height = 0.0;
    let avail = cb.content.width;
    let given = Given {
        pass,
        cb_height,
        ..Given::default()
    };
    let mut run = Run::default();
    collect(tree, container, &mut run);

    let mut sizes: Vec<PlacedWord> = Vec::with_capacity(run.words.len());
    let mut spaces: Vec<Option<f32>> = Vec::with_capacity(run.words.len());
    for word in run.words {
        spaces.push(word.space_before.map(|run| space_width(run, cx)));
        if let Piece::Atom(id) = word.piece {
            layout_fitted(tree, id, cb, avail, given, cx);
        }
        sizes.push(size_word(tree, word, cx));
    }
    // A line breaks only at a space or an atomic box, so what has to fit is a word together with
    // all that are joined to it.
    let is_text = |w: &PlacedWord| matches!(w.piece, Piece::Text(_));
    let glued = |i: usize| spaces[i].is_none() && is_text(&sizes[i]) && is_text(&sizes[i - 1]);
    let glued: Vec<bool> = (0..sizes.len()).map(|i| i > 0 && glued(i)).collect();
    let mut joined: Vec<f32> = sizes.iter().map(|w| w.width).collect();
    for i in (1..joined.len()).rev() {
        if glued[i] {
            joined[i - 1] += joined[i];
        }
    }

    // Greedy line breaking.
    let element = tree.get(container).style.node();
    let strut = strut(element, cx);
    let mut lines: Vec<Line> = Vec::new();
    let mut cur: Vec<PlacedWord> = Vec::new();
    let (mut cursor_x, mut y) = (0.0f32, 0.0f32);
    let mut out_of_flow = run.out_of_flow.iter().peekable();
    for (i, mut word) in sizes.into_iter().enumerate() {
        while let Some((_, id)) = out_of_flow.next_if(|o| o.0 == i) {
            place_out_of_flow(tree, *id, cb, y, given, floats, cx);
        }
        let space = spaces[i].unwrap_or(0.0);
        let x = if cur.is_empty() {
            0.0
        } else if glued[i] || cursor_x + space + joined[i] <= avail + FITS {
            cursor_x + space
        } else {
            y += end_line(&mut lines, &mut cur, y, strut);
            0.0
        };
        cursor_x = x + word.width;
        word.x = x;
        cur.push(word);
    }
    for (_, id) in out_of_flow {
        place_out_of_flow(tree, *id, cb, y, given, floats, cx);
    }
    // A marker makes a line, too.
    if !cur.is_empty() || lines.is_empty() && run.marker.is_some() {
        y += end_line(&mut lines, &mut cur, y, strut);
    }

    let baseline = |l: Option<&Line>| l.map(|l| l.top + l.baseline);
    let content = Content {
        height: y,
        first: baseline(lines.first()),
        last: baseline(lines.last()),
    };
    if pass == Pass::Place {
        let mut children = place_lines(tree, container, lines, run.marker, cb_height, cx);
        children.extend(run.out_of_flow.iter().map(|o| o.1));
        tree.get_mut(container).children = children;
    }
    content
}

/// The space the text of `run` has between words.
fn space_width<M: TextMeasurer>(run: BoxStyleRef, cx: &Cx<M>) -> f32 {
    cx.m.measure(" ", &FontQuery::of(&style_of(cx.styled, run)))
}

/// What a line in the font of the container takes above and below the baseline, which all of its
/// lines do at least (CSS 2.1 §10.8.1).
fn strut<M: TextMeasurer>(element: NodeId, cx: &Cx<M>) -> (f32, f32) {
    // What is read of it is inherited, so an anonymous block has its element's.
    let style = style_of(cx.styled, BoxStyleRef::Node(element));
    extent(&style, &cx.m.line_metrics(&FontQuery::of(&style)))
}

/// `word` with its sizes, still at x = 0.
fn size_word<M: TextMeasurer>(tree: &BoxTree, word: Word, cx: &Cx<M>) -> PlacedWord {
    let (width, ascent, height, above, below) = match &word.piece {
        Piece::Text(text) => {
            let style = style_of(cx.styled, word.style);
            let font = FontQuery::of(&style);
            let metrics = cx.m.line_metrics(&font);
            let (above, below) = extent(&style, &metrics);
            let height = metrics.ascent + metrics.descent;
            (
                cx.m.measure(text, &font),
                metrics.ascent,
                height,
                above,
                below,
            )
        }
        Piece::Atom(id) => {
            let r = tree.get(*id).dimensions.margin_box();
            (r.width, r.height, r.height, r.height, 0.0)
        }
    };
    PlacedWord {
        piece: word.piece,
        style: word.style,
        x: 0.0,
        width,
        ascent,
        height,
        above,
        below,
    }
}

/// Close the line `words` at `top`. Returns its height.
fn end_line(
    lines: &mut Vec<Line>,
    words: &mut Vec<PlacedWord>,
    top: f32,
    strut: (f32, f32),
) -> f32 {
    let words = std::mem::take(words);
    let baseline = words.iter().map(|w| w.above).fold(strut.0, f32::max);
    let below = words.iter().map(|w| w.below).fold(strut.1, f32::max);
    let height = baseline + below;
    lines.push(Line {
        words,
        top,
        baseline,
        height,
    });
    height
}

/// Lay out a float and give it its place, or leave a positioned box at its static position, where
/// the line at `y` is. `cb` is the content box of the container.
fn place_out_of_flow<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    cb: Dimensions,
    y: f32,
    given: Given,
    floats: &mut FloatContext,
    cx: &Cx<M>,
) {
    let place = given.pass == Pass::Place;
    if tree.get(id).level == Level::Float {
        layout_fitted(tree, id, cb, cb.content.width, given, cx);
        place_float(tree, id, cx.styled, cb, cb.content.y + y, floats);
        if place {
            move_relative(tree, id, cb.content.width, given.cb_height, cx.styled);
        }
    } else if place {
        set_static_position(tree, id, cb.content.x, cb.content.y + y);
    }
}

/// Make the `LineBox`es with absolute geometry, and move the atomic boxes to their places.
fn place_lines<M: TextMeasurer>(
    tree: &mut BoxTree,
    container: BoxId,
    lines: Vec<Line>,
    mut marker: Option<BoxId>,
    cb_height: Option<f32>,
    cx: &Cx<M>,
) -> Vec<BoxId> {
    let element = tree.get(container).style.node();
    let origin = tree.get(container).dimensions.content;
    let avail = origin.width;
    let text_align = style_of(cx.styled, BoxStyleRef::Node(element)).text_align;
    let mut line_boxes: Vec<BoxId> = Vec::with_capacity(lines.len());
    for line in lines {
        let used_width = line
            .words
            .iter()
            .map(|w| w.x + w.width)
            .fold(0.0f32, f32::max);
        let slack = (avail - used_width).max(0.0);
        let offset = match text_align {
            TextAlign::Right => slack,
            TextAlign::Center => slack / 2.0,
            TextAlign::Left | TextAlign::Justify => 0.0,
        };

        let top = origin.y + line.top;
        let mut line_box = LayoutBox::new(BoxKind::LineBox, BoxStyleRef::Anonymous(element));
        line_box.baseline = line.baseline;
        line_box.dimensions.content = Rect {
            x: origin.x,
            y: top,
            width: avail,
            height: line.height,
        };
        if let Some(id) = marker.take() {
            let style = style_of(cx.styled, tree.get(id).style);
            let m = cx.m.line_metrics(&FontQuery::of(&style));
            let y = top + (line.baseline - m.ascent);
            let content = Rect {
                x: origin.x,
                y,
                width: 0.0,
                height: m.ascent + m.descent,
            };
            tree.get_mut(id).dimensions.content = content;
            line_box.children.push(id);
        }
        for w in line.words {
            let r = Rect {
                x: origin.x + offset + w.x,
                y: top + (line.baseline - w.ascent),
                width: w.width,
                height: w.height,
            };
            let id = match w.piece {
                Piece::Text(text) => {
                    let mut run = LayoutBox::new(BoxKind::TextRun, w.style);
                    run.text = Some(text);
                    run.dimensions.content = r;
                    tree.push(run)
                }
                Piece::Atom(id) => {
                    let from = tree.get(id).dimensions.margin_box();
                    translate(tree, id, r.x - from.x, r.y - from.y);
                    move_relative(tree, id, avail, cb_height, cx.styled);
                    id
                }
            };
            line_box.children.push(id);
        }
        line_boxes.push(tree.push(line_box));
    }
    line_boxes
}

/// The `(min, max)` widths of the inline children, without making lines. For `content_widths`.
// shortcut: as wide as there is room; the package INLINE measures them.
pub(crate) fn inline_widths<M: TextMeasurer>(
    _tree: &mut BoxTree,
    _container: BoxId,
    _cx: &Cx<M>,
) -> (f32, f32) {
    (0.0, f32::INFINITY)
}
