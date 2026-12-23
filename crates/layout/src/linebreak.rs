//! Where a line can end without white space.

use starfish_style::WordBreak;

/// Whether a line can end between the chars `a` and `b`, which are next to each other. `before` is the
/// one before `a`.
// shortcut: never; the table of docs/PLAN-M2B.md 3.5 comes with the package BREAK.
pub(crate) fn may_break(_before: Option<char>, _a: char, _b: char, _how: WordBreak) -> bool {
    false
}
