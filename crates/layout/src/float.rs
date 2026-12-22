// Ported from starfish-rs crates/layout/src/{float,block}.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The floats of a block formatting context (CSS 2.1 §9.5), and where the next one goes.

use starfish_style::{Clear, Float, StyledTree};

use crate::boxtree::{BoxId, BoxTree, style_of, translate};
use crate::dimensions::{Dimensions, Rect};

/// How far too wide a float may be: parts of a whole (3 × 33.3333%) can add up to a bit more.
const FITS: f32 = 0.01;

/// The floats of one block formatting context: whether each is a left one, and its margin box in
/// page coordinates.
#[derive(Debug, Default)]
pub(crate) struct FloatContext {
    floats: Vec<(bool, Rect)>,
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
    /// The part of `left..right` that no float takes in the band `[y, y + height)`, as `(left,
    /// right)`. A band without a height is a point. Where floats meet, the right end is before the left.
    pub(crate) fn band(&self, y: f32, height: f32, left: f32, right: f32) -> (f32, f32) {
        let (mut l, mut r) = (left, right);
        for (is_left, rect) in &self.floats {
            if !overlaps(rect, y, height) {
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
        let named = |is_left: bool| match clear {
            Clear::None => false,
            Clear::Left => is_left,
            Clear::Right => !is_left,
            Clear::Both => true,
        };
        let floats = self.floats.iter().filter(|f| named(f.0));
        floats.fold(y, |y, f| y.max(f.1.y + f.1.height))
    }

    /// The nearest bottom edge below `y`.
    pub(crate) fn next_bottom(&self, y: f32) -> Option<f32> {
        let bottoms = self.floats.iter().map(|f| f.1.y + f.1.height);
        bottoms.filter(|b| *b > y).min_by(f32::total_cmp)
    }

    /// The lowest top edge, at least `y`: no float is above an earlier one.
    pub(crate) fn lowest_top(&self, y: f32) -> f32 {
        self.floats.iter().fold(y, |y, f| y.max(f.1.y))
    }

    pub(crate) fn add(&mut self, left: bool, margin_box: Rect) {
        self.floats.push((left, margin_box));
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
        if margin_box.width <= r - l + FITS {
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
