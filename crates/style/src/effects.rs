// Ported from starfish-rs crates/style/src/properties.rs @ 1a56606 (MIT, Copyright (c) 2026 bwikbs).
//! The background, `border-radius` and `box-shadow`.

use starfish_css::{Component, Value};

use crate::computed::ComputedStyle;
use crate::properties::set;

/// What waits for the final `color`.
#[derive(Default)]
pub(crate) struct Pending {
    /// `box-shadow` has no color of its own.
    pub shadow_is_current_color: bool,
}

/// Applies `name` if it is one of these properties. `em` and `rem` are in px.
pub(crate) fn apply(
    style: &mut ComputedStyle,
    name: &str,
    value: &Value,
    _em: f32,
    _rem: f32,
    _pending: &mut Pending,
) {
    match name {
        // The first color of any value, so that a background with an image keeps its color.
        "background-color" | "background" => {
            let color = value.components.iter().find_map(|c| match c {
                Component::Color(rgba) => Some(*rgba),
                _ => None,
            });
            set(&mut style.background_color, color);
        }
        _ => {}
    }
}

/// Runs after all declarations of the element.
pub(crate) fn finish(style: &mut ComputedStyle, pending: &Pending) {
    if pending.shadow_is_current_color && let Some(shadow) = &mut style.box_shadow {
        shadow.color = style.color;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::computed::{BoxShadow, Rgba};

    #[test]
    fn a_shadow_without_a_color_has_the_final_one() {
        let color = Rgba { r: 1, g: 2, b: 3, a: 4 };
        let mut style = ComputedStyle::initial();
        let shadow = BoxShadow { offset_x: 1.0, offset_y: 1.0, blur: 0.0, spread: 0.0, color: style.color };
        style.box_shadow = Some(shadow);
        style.color = color;
        finish(&mut style, &Pending::default());
        assert_eq!(style.box_shadow, Some(shadow));
        finish(&mut style, &Pending { shadow_is_current_color: true });
        assert_eq!(style.box_shadow, Some(BoxShadow { color, ..shadow }));
    }
}
