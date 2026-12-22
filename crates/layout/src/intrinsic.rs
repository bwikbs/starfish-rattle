// Ported from starfish-rs crates/layout/src/intrinsic.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The widths of a box's content.

use crate::Cx;
use crate::boxtree::{BoxId, BoxTree};
use crate::inline::inline_widths;
use crate::measure::TextMeasurer;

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
/// as it was built and leaves the result in `Memo::widths`.
// shortcut: all content is as wide as there is room; the package FIT measures it.
pub(crate) fn content_widths<M: TextMeasurer>(
    tree: &mut BoxTree,
    id: BoxId,
    cx: &Cx<M>,
) -> ContentWidths {
    let (min, max) = inline_widths(tree, id, cx);
    ContentWidths { min, max }
}

#[cfg(test)]
mod tests {
    use super::*;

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
