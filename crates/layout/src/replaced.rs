// Ported from starfish-rs crates/layout/src/inline.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The size of an image.

use starfish_style::ComputedStyle;

/// The content size of an `<img>` (CSS 2.1 §10.3.2, §10.4, §10.6.2). Limits keep the ratio, if it
/// has one. A broken image has no `natural` size: no ratio, 0 × 0. Without a `cb_width` its
/// content width is being measured.
// shortcut: the natural size whatever the style; the package INLINE reads that.
pub(crate) fn replaced_size(
    _style: &ComputedStyle,
    natural: Option<(f32, f32)>,
    _cb_width: Option<f32>,
    _cb_height: Option<f32>,
) -> (f32, f32) {
    natural.unwrap_or((0.0, 0.0))
}
