// Ported from starfish-rs crates/layout/src/intrinsic.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The widths of a box's content.

use starfish_style::{AlignItems, AlignSelf, BoxSizing, Clear, Control, FlexWrap, Float, Length};

use crate::Cx;
use crate::boxtree::{BoxId, BoxKind, BoxTree, Level, TablePart, control_of, is_flex, is_grid, own_context, style_of};
use crate::grid::grid_widths;
use crate::inline::{inline_widths, outer_widths};
use crate::measure::TextMeasurer;
use crate::replaced::cuts_picture;
use crate::sizes::{Limits, edges, gap, height_limits, width_limits};
use crate::table::table_widths;

/// The min-content and max-content width of the content box (CSS Sizing 3 §5.1). `min <= max`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ContentWidths {
    pub min: f32,
    pub max: f32,
}

impl ContentWidths {
    /// `min(max(min, available), max)` (CSS 2.1 §10.3.5).
    pub(crate) fn fit(self, available: f32) -> f32 {
        self.min.max(available).min(self.max)
    }
}

/// The widths of the content of `id`, whatever its own `width`. Lays nothing out: it reads the tree
/// as it was built and leaves the result in `Memo::widths`. `height` is that of its content as far
/// as it is known without that, for the percentages in it. An image has no content here: its size
/// is that of `replaced_size`. Recursion depth is that of the box tree.
pub(crate) fn content_widths<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    height: Option<f32>,
    cx: &Cx<M>,
) -> ContentWidths {
    let memo = &tree.memo[id.index()];
    let in_sized = tree.in_sized || memo.sizes_table;
    let key = (height.filter(|_| memo.reads_height), in_sized);
    if let Some((of, known)) = memo.widths
        && of == key
    {
        return known;
    }
    #[cfg(test)]
    {
        tree.memo[id.index()].finds += 1;
    }
    let was = std::mem::replace(&mut tree.in_sized, in_sized);
    let widths = find_widths(tree, id, key.0, cx);
    tree.in_sized = was;
    tree.memo[id.index()].widths = Some((key, widths));
    widths
}

fn find_widths<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    height: Option<f32>,
    cx: &Cx<M>,
) -> ContentWidths {
    let is_inline = |c: &BoxId| tree.get(*c).is_inline_level();
    let (mut min, mut max) = if tree.get(id).part == Some(TablePart::Table) {
        let ignores_percent = tree.in_sized;
        return table_widths(tree, id, ignores_percent, cx);
    } else if is_flex(tree, id, cx.styled) {
        flex_widths(tree, id, height, cx)
    } else if is_grid(tree, id, cx.styled) {
        grid_widths(tree, id, cx)
    } else if tree.get(id).children.iter().any(is_inline) {
        inline_widths(tree, id, height, cx)
    } else {
        block_widths(tree, id, height, cx)
    };
    let control = control_of(tree, id, cx.styled);
    if control == Control::Field {
        max = max.ceil();
    }
    if matches!(control, Control::Field | Control::Area) {
        // It gives way to a percentage, as an image does (CSS Sizing 3 §5.2.2).
        let gives_way = cx
            .styled
            .get(tree.get(id).style.node())
            .is_some_and(|s| s.width.has_percent() || s.max_width.has_percent());
        min = if gives_way { 0.0 } else { max };
    }
    ContentWidths {
        min,
        max: max.max(min),
    }
}

/// The `(min, max)` widths of children that are blocks and floats: the widest one, but in `max`
/// floats in a row are beside each other, and beside a box after them that keeps clear of them.
/// starfish-rs takes the widest of these, too, and then has no room for them.
fn block_widths<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    height: Option<f32>,
    cx: &Cx<M>,
) -> (f32, f32) {
    let (mut min, mut max) = (0.0f32, 0.0f32);
    // The floats of the row so far, on the left and on the right.
    let mut row = [0.0f32; 2];
    for i in 0..tree.get(id).children.len() {
        let child = tree.get(id).children[i];
        if tree.get(child).level == Level::Positioned {
            continue;
        }
        let side = side_of(tree, child, cx);
        let (narrow, wide) = outer_widths(tree, child, height, None, cx);
        min = min.max(narrow);
        if matches!(side.clear, Clear::Left | Clear::Both) {
            row[0] = 0.0;
        }
        if matches!(side.clear, Clear::Right | Clear::Both) {
            row[1] = 0.0;
        }
        if tree.get(child).level == Level::Float {
            // What a negative margin takes to the outside takes nothing from the others.
            row[usize::from(side.float == Float::Right)] += wide.max(0.0);
            max = max.max(row[0] + row[1]);
            continue;
        }
        let mut beside = 0.0;
        if own_context(tree, child, cx.styled) {
            // Its margins can be under the floats.
            let left = (row[0] - side.margins[0].max(0.0)).max(0.0);
            beside = left + (row[1] - side.margins[1].max(0.0)).max(0.0);
        }
        max = max.max(wide + beside);
        row = [0.0; 2];
    }
    (min, max)
}

struct Side {
    float: Float,
    clear: Clear,
    /// Left and right, percentages and `auto` as 0.
    margins: [f32; 2],
}

// Apart from what nests: a style takes a lot of stack.
fn side_of<M: TextMeasurer>(tree: &BoxTree, id: BoxId, cx: &Cx<M>) -> Side {
    let style = style_of(cx.styled, tree.get(id).style);
    let margin = edges(&style, 0.0).margin;
    Side {
        float: style.float,
        clear: style.clear,
        margins: [margin.left, margin.right],
    }
}

/// The `(min, max)` widths of the items of a flex container: in a row their sum with the gaps, but
/// for `min` only if they cannot wrap, and else the widest one.
// shortcut: a column that wraps counts as one line; its lines depend on heights, which are not
// known here.
fn flex_widths<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    height: Option<f32>,
    cx: &Cx<M>,
) -> (f32, f32) {
    let (in_row, wraps, gap) = flex_row(tree, id, cx);
    let (mut min, mut max) = (0.0f32, 0.0f32);
    let mut gap_before = 0.0;
    for i in 0..tree.get(id).children.len() {
        let child = tree.get(id).children[i];
        if tree.get(child).level == Level::Positioned {
            continue;
        }
        let line = height.filter(|_| in_row && !wraps);
        let stretched = line.and_then(|h| stretched_height(tree, id, child, h, cx));
        let (narrow, wide) = outer_widths(tree, child, height, stretched, cx);
        let of_basis = in_row.then(|| basis_of(tree, child, height, cx)).flatten();
        let (flexed, wide) = match of_basis {
            Some(basis) => {
                let content = match tree.get(child).kind {
                    // shortcut: that of an image with a `width` can be less, by its ratio; use
                    // `replaced_size` without it when pages need it.
                    BoxKind::Image => f32::INFINITY,
                    _ => {
                        let inner = stretched.or(basis.height);
                        content_widths(tree, child, inner, cx).min
                    }
                };
                (basis.limit(narrow, content), basis.limit(wide, content))
            }
            None => (narrow, wide),
        };
        if in_row && !wraps {
            min += gap_before + flexed;
        } else {
            min = min.max(narrow);
        }
        if in_row {
            max += gap_before + wide;
        } else {
            max = max.max(wide);
        }
        gap_before = gap;
    }
    // The margins of the items can be negative. `max` is no less than `min`.
    (min.max(0.0), max)
}

/// The content height of an item that is stretched to that of the only line of the row `id`,
/// `line`.
// Apart from what nests: a style takes a lot of stack.
fn stretched_height<M: TextMeasurer>(
    tree: &BoxTree,
    id: BoxId,
    item: BoxId,
    line: f32,
    cx: &Cx<M>,
) -> Option<f32> {
    let style = style_of(cx.styled, tree.get(item).style);
    let stretches = match style.align_self {
        AlignSelf::Auto => {
            style_of(cx.styled, tree.get(id).style).align_items == AlignItems::Stretch
        }
        own => own == AlignSelf::Stretch,
    };
    let auto_margin = [style.margin_top, style.margin_bottom].contains(&Length::Auto);
    if !stretches || style.height != Length::Auto || auto_margin {
        return None;
    }
    let d = tree.get(item).edges(&style, 0.0);
    let limits = height_limits(&style, Some(line), d.border_box().height);
    Some(limits.clamp((line - d.margin_box().height).max(0.0)))
}

/// What a `flex-basis` in px says about the width of an item.
struct Basis {
    /// Of the content box, and what is around this.
    width: f32,
    outside: f32,
    grows: bool,
    shrinks: bool,
    limits: Limits,
    /// Its minimum is `auto`.
    auto_min: bool,
    /// Its own height, as far as it is known.
    height: Option<f32>,
}

impl Basis {
    /// The width `outer` of an item in the widths of its container (CSS Flexbox 1 §9.9.3): no more
    /// than the basis if it does not grow, and no less if it does not shrink, within its limits.
    /// `content` is the min-content width, for the automatic minimum.
    fn limit(&self, outer: f32, content: f32) -> f32 {
        let mut width = outer - self.outside;
        let min = if self.auto_min {
            let own = self.limits.size.unwrap_or(f32::INFINITY);
            content.min(own).min(self.limits.max).min(width)
        } else {
            self.limits.min
        };
        if !self.grows {
            width = width.min(self.width);
        }
        if !self.shrinks {
            width = width.max(self.width);
        }
        width.min(self.limits.max).max(min) + self.outside
    }
}

/// `None` for a basis that is not in px: percentages count as `content`.
// Apart from what nests: a style takes a lot of stack.
fn basis_of<M: TextMeasurer>(
    tree: &BoxTree,
    id: BoxId,
    cb_height: Option<f32>,
    cx: &Cx<M>,
) -> Option<Basis> {
    let style = style_of(cx.styled, tree.get(id).style);
    let Length::Px(basis) = style.flex_basis else {
        return None;
    };
    let d = tree.get(id).edges(&style, 0.0);
    let pb = d.border_box().width;
    let pb_v = d.border_box().height;
    let inside = match style.box_sizing {
        BoxSizing::ContentBox => 0.0,
        BoxSizing::BorderBox => pb,
    };
    Some(Basis {
        width: (basis - inside).max(0.0),
        outside: d.margin_box().width,
        grows: style.flex_grow > 0.0,
        shrinks: style.flex_shrink > 0.0,
        limits: width_limits(&style, None, pb),
        auto_min: style.min_width == Length::Auto && !cuts_picture(tree, id, &style, cx.doc),
        height: height_limits(&style, cb_height, pb_v).known(),
    })
}

/// Whether the items are in a row, whether they wrap, and the gap between two of them.
fn flex_row<M: TextMeasurer>(tree: &BoxTree, id: BoxId, cx: &Cx<M>) -> (bool, bool, f32) {
    let style = style_of(cx.styled, tree.get(id).style);
    (
        style.flex_direction.is_row(),
        style.flex_wrap == FlexWrap::Wrap,
        gap(style.column_gap, None),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boxtree::build_box_tree;
    use crate::{DefaultMeasurer, ImageSizes, Viewport};

    #[test]
    fn each_box_is_read_once_and_none_is_changed() {
        let html = "a<b>b <i>c</i></b><u>d<p>e</p><s>f</s></u><q>g</q>".repeat(3);
        let doc = starfish_html::parse(&format!("<!DOCTYPE html>{html}"));
        let css = "b{float:left} i{display:inline-block} u{display:flex} s{position:absolute} \
            q{display:block;width:10px}";
        let styled = starfish_style::style_tree(&doc, &[starfish_css::parse_stylesheet(css)]);
        let mut tree = build_box_tree(&doc, &styled, doc.children(doc.root())[0]);
        let cx = Cx {
            doc: &doc,
            styled: &styled,
            images: &ImageSizes::new(),
            viewport: Viewport::from_width(100.0),
            m: &DefaultMeasurer,
            holders: &tree.holders.clone(),
        };
        let boxes = |tree: &BoxTree| {
            let of = |b: BoxId| format!("{b:?} {:?}", tree.get(b));
            tree.preorder().into_iter().map(of).collect::<Vec<_>>()
        };
        let before = boxes(&tree);
        let root = tree.root();
        let widths = content_widths(&mut tree, root, None, &cx);
        assert_eq!(boxes(&tree), before);
        // It keeps what it has found of all that holds others,
        for id in tree.preorder() {
            let b = tree.get(id);
            let tag = doc.tag_name(b.style.node());
            if matches!(tag, Some("b" | "i" | "u" | "p")) && b.text.is_none() {
                assert!(tree.memo[id.index()].widths.is_some(), "{b:?}");
            }
        }
        // and does not look again.
        tree.get_mut(root).children.clear();
        assert_eq!(content_widths(&mut tree, root, None, &cx), widths);
    }

    #[test]
    fn fit_is_between_the_two() {
        let w = ContentWidths {
            min: 20.0,
            max: 50.0,
        };
        assert_eq!([10.0, 30.0, 90.0].map(|a| w.fit(a)), [20.0, 30.0, 50.0]);
        let any = ContentWidths {
            min: 0.0,
            max: f32::INFINITY,
        };
        assert_eq!([-5.0, 30.0].map(|a| any.fit(a)), [0.0, 30.0]);
    }
}
