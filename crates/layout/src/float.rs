// Ported from starfish-rs crates/layout/src/{float,block}.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The floats of a block formatting context (CSS 2.1 §9.5), and where the next one goes.

use starfish_style::{Clear, Float, StyledTree};

use crate::Cx;
use crate::absolute::{move_relative, set_static_position};
use crate::block::{Given, Pass, layout_fitted};
use crate::boxtree::{BoxId, BoxTree, Level, style_of, translate};
use crate::dimensions::{Dimensions, Rect};
use crate::measure::TextMeasurer;

/// How far too wide a float may be: parts of a whole (3 × 33.3333%) can add up to a bit more.
pub(crate) const FITS: f32 = 0.01;

/// The floats of one block formatting context: whether each is a left one, its margin box in page
/// coordinates, and the lowest bottom edge of those up to it.
#[derive(Debug, Default)]
pub(crate) struct FloatContext {
    floats: Vec<(bool, Rect, f32)>,
    /// The lowest bottom edge of the left ones and of the right ones, and the lowest top edge.
    bottoms: [Option<f32>; 2],
    top: Option<f32>,
    /// The floats that hang on a top edge whose margins are still open. `None` when no edge is.
    adjoining: Option<Adjoining>,
}

/// The floats that the next margin moves, along with the top edge they are at.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Adjoining {
    left: bool,
    right: bool,
    /// What they leave between them, across the page.
    start: f32,
    end: f32,
}

impl Default for Adjoining {
    fn default() -> Adjoining {
        Adjoining {
            left: false,
            right: false,
            start: f32::NEG_INFINITY,
            end: f32::INFINITY,
        }
    }
}

impl Adjoining {
    /// `x` and `width` are those of the margin box.
    pub(crate) fn add(&mut self, left: bool, x: f32, width: f32) {
        self.left |= left;
        self.right |= !left;
        if width <= 0.0 {
            return;
        }
        if left {
            self.start = self.start.max(x + width);
        } else {
            self.end = self.end.min(x);
        }
    }

    /// Add one in a box from `left` to `right`, next to the others if there is room. Else it is below
    /// them and only counts for `clear`.
    pub(crate) fn add_beside(&mut self, is_left: bool, left: f32, right: f32, width: f32) {
        let (start, end) = (self.start.max(left), self.end.min(right));
        let fits = width <= end - start + FITS || (start, end) == (left, right);
        let x = if is_left { start } else { end - width };
        self.add(is_left, x, if fits { width } else { 0.0 });
    }

    /// Whether a box that keeps clear of them fits beside them in `left..right`, where it is `width`
    /// wide between its `margins`.
    pub(crate) fn has_room(self, left: f32, right: f32, margins: [f32; 2], width: f32) -> bool {
        if self.start <= left && self.end >= right {
            return true;
        }
        let room = self.end.min(right - margins[1]) - self.start.max(left + margins[0]);
        room > 0.0 && width <= room + FITS
    }

    /// Whether `clear` names one of them.
    pub(crate) fn named(self, clear: Clear) -> bool {
        match clear {
            Clear::None => false,
            Clear::Left => self.left,
            Clear::Right => self.right,
            Clear::Both => self.left || self.right,
        }
    }
}

/// Whether the margin box `r` keeps others away. One without a width or a height does not, but
/// still counts for `clear` and `lowest_top` (as in Chrome).
fn is_obstacle(r: &Rect) -> bool {
    r.width > 0.0 && r.height > 0.0
}

/// Whether `r` is in the band `[y, y + height)`. One without a height is a point.
fn overlaps(r: &Rect, y: f32, height: f32) -> bool {
    let bottom = r.y + r.height;
    if height <= 0.0 {
        r.y <= y && bottom > y
    } else {
        r.y < y + height && bottom > y
    }
}

impl FloatContext {
    /// Without the first ones, as long as all of them end at `y` or above.
    // shortcut: one float that goes far down keeps all after it here; index them by their edges when
    // a page has a lot of floats beside such a one.
    fn below(&self, y: f32) -> &[(bool, Rect, f32)] {
        &self.floats[self.floats.partition_point(|f| f.2 <= y)..]
    }

    /// The part of `left..right` that no float takes in the band `[y, y + height)`, as `(left,
    /// right)`. A band without a height is a point. Where floats meet, the right end is before the left.
    pub(crate) fn band(&self, y: f32, height: f32, left: f32, right: f32) -> (f32, f32) {
        let (mut l, mut r) = (left, right);
        for (is_left, rect, _) in self.below(y) {
            if !is_obstacle(rect) || !overlaps(rect, y, height) {
                continue;
            }
            if *is_left {
                l = l.max(rect.x + rect.width);
            } else {
                r = r.min(rect.x);
            }
        }
        (l, r)
    }

    /// The lowest bottom edge of the floats `clear` names, at least `y`.
    pub(crate) fn clearance(&self, clear: Clear, y: f32) -> f32 {
        let [left, right] = self.bottoms;
        let named = match clear {
            Clear::None => [None, None],
            Clear::Left => [left, None],
            Clear::Right => [None, right],
            Clear::Both => [left, right],
        };
        named.into_iter().flatten().fold(y, f32::max)
    }

    /// The nearest bottom edge below `y`, where there may be more room.
    pub(crate) fn next_bottom(&self, y: f32) -> Option<f32> {
        let obstacles = self.below(y).iter().filter(|f| is_obstacle(&f.1));
        let bottoms = obstacles.map(|f| f.1.y + f.1.height);
        bottoms.filter(|b| *b > y).min_by(f32::total_cmp)
    }

    /// The lowest top edge, at least `y`: no float is above an earlier one.
    pub(crate) fn lowest_top(&self, y: f32) -> f32 {
        self.top.map_or(y, |top| y.max(top))
    }

    /// The top edge of a block begins, and floats go with it until `settle`.
    pub(crate) fn open_edge(&mut self) {
        self.adjoining = self.adjoining.or(Some(Adjoining::default()));
    }

    /// No margin that follows moves a float any more.
    pub(crate) fn settle(&mut self) {
        self.adjoining = None;
    }

    pub(crate) fn adjoining(&self) -> Adjoining {
        self.adjoining.unwrap_or_default()
    }

    pub(crate) fn add(&mut self, left: bool, margin_box: Rect) {
        let bottom = margin_box.y + margin_box.height;
        let lowest = self.floats.last().map_or(bottom, |f| bottom.max(f.2));
        self.floats.push((left, margin_box, lowest));
        let side = &mut self.bottoms[usize::from(!left)];
        *side = Some(side.map_or(bottom, |b| b.max(bottom)));
        self.top = Some(self.lowest_top(margin_box.y));
        if let Some(adjoining) = &mut self.adjoining {
            let obstacle = is_obstacle(&margin_box);
            let width = if obstacle { margin_box.width } else { 0.0 };
            adjoining.add(left, margin_box.x, width);
        }
    }
}

/// Find the place of the float `id`, which is laid out: heed its `clear`, move it to the first band
/// in the content area of `containing` that has room for it, at `y` (in page coordinates) or below,
/// and add it to `floats`. The caller lays it out, once, with `layout_fitted`.
pub(crate) fn place_float(
    tree: &mut BoxTree,
    id: BoxId,
    styled: &StyledTree,
    containing: Dimensions,
    y: f32,
    floats: &mut FloatContext,
) {
    let style = style_of(styled, tree.get(id).style);
    let is_left = style.float != Float::Right;
    let margin_box = tree.get(id).dimensions.margin_box();
    let (left, right) = (
        containing.content.x,
        containing.content.x + containing.content.width,
    );
    let mut y = floats.clearance(style.clear, floats.lowest_top(y));
    let (l, r) = loop {
        let (l, r) = floats.band(y, margin_box.height, left, right);
        // One without a width fits where nothing is left, too.
        let r = r.max(l);
        // Nor does one that is too wide for the box go below floats that are not beside it.
        if margin_box.width <= r - l + FITS || (l, r) == (left, right) {
            break (l, r);
        }
        // Below all floats it goes over the edge.
        let Some(next) = floats.next_bottom(y) else {
            break (l, r);
        };
        y = next;
    };
    let x = if is_left { l } else { r - margin_box.width };
    translate(tree, id, x - margin_box.x, y - margin_box.y);
    floats.add(is_left, tree.get(id).dimensions.margin_box());
}

/// Lay out a float and give it its place, or leave a `Positioned` box at its static position: `y`
/// below the top of `cb`, the content box of its containing block, at the left edge.
pub(crate) fn place_out_of_flow<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    cb: Dimensions,
    y: f32,
    given: Given,
    floats: &mut FloatContext,
    cx: &Cx<M>,
) {
    let place = given.pass == Pass::Place;
    if tree.get(id).level == Level::Positioned {
        if place {
            set_static_position(tree, id, cb.content.x, cb.content.y + y);
        }
        return;
    }
    let mut at = cb;
    at.content.height = y;
    layout_fitted(tree, id, at, cb.content.width, given, cx);
    place_float(tree, id, cx.styled, cb, cb.content.y + y, floats);
    if place {
        move_relative(tree, id, cb.content.width, given.cb_height, cx.styled);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DefaultMeasurer, ImageSizes, Viewport, layout};

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    /// A left float 30 x 20 at (10, 10), and right ones at (80, 15) and (90, 5) up to 100, down to
    /// 25 and 45.
    fn three() -> FloatContext {
        let mut floats = FloatContext::default();
        floats.add(true, rect(10.0, 10.0, 30.0, 20.0));
        floats.add(false, rect(80.0, 15.0, 20.0, 10.0));
        floats.add(false, rect(90.0, 5.0, 10.0, 40.0));
        floats
    }

    #[test]
    fn a_band_is_what_floats_leave() {
        let floats = three();
        for (y, height, want) in [
            (0.0, 5.0, (10.0, 100.0)),
            (0.0, 6.0, (10.0, 90.0)),
            (0.0, 11.0, (40.0, 90.0)),
            (15.0, 1.0, (40.0, 80.0)),
            (25.0, 100.0, (40.0, 90.0)),
            (30.0, 10.0, (10.0, 90.0)),
            (45.0, 10.0, (10.0, 100.0)),
            // A point is in a float from its top on, and no longer at its bottom.
            (10.0, 0.0, (40.0, 90.0)),
            (30.0, 0.0, (10.0, 90.0)),
        ] {
            assert_eq!(floats.band(y, height, 10.0, 100.0), want, "{y} {height}");
        }
        // Of a narrower box: floats beside it do not count, and nothing may be left.
        assert_eq!(floats.band(15.0, 1.0, 50.0, 70.0), (50.0, 70.0));
        assert_eq!(floats.band(15.0, 1.0, 20.0, 30.0), (40.0, 30.0));
        // Nor do those without a width or a height, in the middle of the band.
        let mut empty = FloatContext::default();
        empty.add(true, rect(0.0, 5.0, 50.0, 0.0));
        empty.add(true, rect(60.0, 5.0, 0.0, 9.0));
        empty.add(false, rect(40.0, 5.0, 0.0, 9.0));
        assert_eq!(empty.band(0.0, 20.0, 0.0, 100.0), (0.0, 100.0));
        assert_eq!(empty.next_bottom(0.0), None);
        assert_eq!(FloatContext::default().band(0.0, 9.0, 1.0, 2.0), (1.0, 2.0));
    }

    #[test]
    fn edges_of_floats() {
        let floats = three();
        let of = |y: f32| {
            [Clear::None, Clear::Left, Clear::Right, Clear::Both].map(|c| floats.clearance(c, y))
        };
        assert_eq!(of(0.0), [0.0, 30.0, 45.0, 45.0]);
        assert_eq!(of(40.0), [40.0, 40.0, 45.0, 45.0]);
        assert_eq!(
            [0.0, 25.0, 30.0, 45.0].map(|y| floats.next_bottom(y)),
            [Some(25.0), Some(30.0), Some(45.0), None]
        );
        assert_eq!([0.0, 20.0].map(|y| floats.lowest_top(y)), [15.0, 20.0]);
    }

    /// The border boxes of the children of `<body>`, which is 100 px wide with 10 px lines.
    fn boxes(html: &str) -> Vec<Rect> {
        let doc = starfish_html::parse(&format!("<!DOCTYPE html>{html}"));
        let css = "body{margin:0;font-size:10px;line-height:10px} p{margin:0}
            .l{float:left} .r{float:right} .cl{clear:left} .cr{clear:right} .cb{clear:both}
            .w30{width:30px} .w60{width:60px} .w80{width:80px} .w150{width:150px} .w0{width:0} .w20{width:20px} .h0{height:0}
            .h10{height:10px} .h20{height:20px} .third{width:33.3333%} .m{margin:3px 4px 5px 6px}
            .auto{margin:0 auto} .up{margin-top:-20px} .rel{position:relative;left:7px;top:9px}";
        let styled = starfish_style::style_tree(&doc, &[starfish_css::parse_stylesheet(css)]);
        let tree = layout(
            &doc,
            &styled,
            Viewport::from_width(100.0),
            &ImageSizes::new(),
            &DefaultMeasurer,
        );
        let body = tree
            .preorder()
            .into_iter()
            .find(|b| doc.tag_name(tree.get(*b).style.node()) == Some("body"));
        tree.get(body.unwrap())
            .children
            .iter()
            .map(|c| tree.get(*c).dimensions.border_box())
            .collect()
    }

    #[test]
    fn floats_go_to_the_first_place_with_room() {
        for (html, want) in [
            // Beside each other, on both sides.
            (
                "<p class='l w30 h20'></p><p class='l w30 h10'></p><p class='r w30 h10'></p>",
                vec![
                    rect(0.0, 0.0, 30.0, 20.0),
                    rect(30.0, 0.0, 30.0, 10.0),
                    rect(70.0, 0.0, 30.0, 10.0),
                ],
            ),
            // Down until there is room, which may still be beside the first.
            (
                "<p class='l w30 h20'></p><p class='l w60 h10'></p><p class='l w60 h10'></p>",
                vec![
                    rect(0.0, 0.0, 30.0, 20.0),
                    rect(30.0, 0.0, 60.0, 10.0),
                    rect(30.0, 10.0, 60.0, 10.0),
                ],
            ),
            (
                "<p class='l w30 h20'></p><p class='r w80 h10'></p>",
                vec![rect(0.0, 0.0, 30.0, 20.0), rect(20.0, 20.0, 80.0, 10.0)],
            ),
            // Never above an earlier one, though there is room.
            (
                "<p class='l w80 h10'></p><p class='l w30 h10'></p><p class='r w30 h10'></p>",
                vec![
                    rect(0.0, 0.0, 80.0, 10.0),
                    rect(0.0, 10.0, 30.0, 10.0),
                    rect(70.0, 10.0, 30.0, 10.0),
                ],
            ),
            (
                "<p class='l w80 h10'></p><p class='l w30 h10'></p><p class='r w20 h10'></p>",
                vec![
                    rect(0.0, 0.0, 80.0, 10.0),
                    rect(0.0, 10.0, 30.0, 10.0),
                    rect(80.0, 10.0, 20.0, 10.0),
                ],
            ),
            // One without a width or a height takes no room,
            (
                "<p class='l w0 h20'></p><p class='l w60 h0'></p><p class='l w150 h10'></p>",
                vec![
                    rect(0.0, 0.0, 0.0, 20.0),
                    rect(0.0, 0.0, 60.0, 0.0),
                    rect(0.0, 0.0, 150.0, 10.0),
                ],
            ),
            // but the next is not above it, nor beside it with `clear`;
            (
                "<p class='l w80 h10'></p><p class='l cl w0 h20'></p><p class='r w20 h10'></p><p class='r cl w20 h10'></p>",
                vec![
                    rect(0.0, 0.0, 80.0, 10.0),
                    rect(0.0, 10.0, 0.0, 20.0),
                    rect(80.0, 10.0, 20.0, 10.0),
                    rect(80.0, 30.0, 20.0, 10.0),
                ],
            ),
            // and without a width it fits where there is no room, at the edge of what is there.
            (
                "<p class='l w150 h20'></p><p class='r w0 h10'></p><p class='l w0 h10'></p>",
                vec![
                    rect(0.0, 0.0, 150.0, 20.0),
                    rect(150.0, 0.0, 0.0, 10.0),
                    rect(150.0, 0.0, 0.0, 10.0),
                ],
            ),
            // Too wide for all: below the others, over the edge away from its side.
            (
                "<p class='l w30 h10'></p><p class='l w150 h10'></p><p class='r w150 h10'></p>",
                vec![
                    rect(0.0, 0.0, 30.0, 10.0),
                    rect(0.0, 10.0, 150.0, 10.0),
                    rect(-50.0, 20.0, 150.0, 10.0),
                ],
            ),
            // By the margin box, with `auto` as 0.
            (
                "<p class='l w30 h10 m'></p><p class='l w30 h10 auto'></p><p class='r w30 h10 m'></p>",
                vec![
                    rect(6.0, 3.0, 30.0, 10.0),
                    rect(40.0, 0.0, 30.0, 10.0),
                    rect(66.0, 13.0, 30.0, 10.0),
                ],
            ),
            // `clear` on a float, below those of that side.
            (
                "<p class='l w30 h20'></p><p class='r w30 h10'></p><p class='r cr w30 h10'></p><p class='l cl w30 h10'></p>",
                vec![
                    rect(0.0, 0.0, 30.0, 20.0),
                    rect(70.0, 0.0, 30.0, 10.0),
                    rect(70.0, 10.0, 30.0, 10.0),
                    rect(0.0, 20.0, 30.0, 10.0),
                ],
            ),
            // The next one goes by where a relative one was.
            (
                "<p class='l w30 h20 rel'></p><p class='l w30 h10'></p>",
                vec![rect(7.0, 9.0, 30.0, 20.0), rect(30.0, 0.0, 30.0, 10.0)],
            ),
            // Nor does one whose margin takes all of its height.
            (
                "<p class='l w80 h20 up'></p><p class='l w30 h10'></p>",
                vec![rect(0.0, -20.0, 80.0, 20.0), rect(0.0, 0.0, 30.0, 10.0)],
            ),
        ] {
            assert_eq!(boxes(html), want, "{html}");
        }
        let thirds = boxes(&"<p class='l third h10'></p>".repeat(3));
        assert!(thirds.iter().all(|r| r.y == 0.0), "{thirds:?}");
    }

    #[test]
    fn a_float_is_beside_the_flow() {
        // It starts below the margin of the block before it, and the next block does not see it.
        let got = boxes("<p class='h10 m'></p><p class='l w30 h20'></p><p class='h10 w60'></p>");
        let want = [
            rect(6.0, 3.0, 90.0, 10.0),
            rect(0.0, 18.0, 30.0, 20.0),
            rect(0.0, 18.0, 60.0, 10.0),
        ];
        assert_eq!(got, want);
    }

    #[test]
    fn two_thousand_floats() {
        // Each finds its place by those before it, but never looks above the last one.
        let got = boxes(&"<p class='l w60 h10'></p><p class='r w60 h20'></p>".repeat(1_000));
        assert_eq!(got.len(), 2_000);
        assert_eq!(got[1_999], rect(40.0, 29_980.0, 60.0, 20.0));
    }
}
