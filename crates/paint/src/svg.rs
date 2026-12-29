//! Draws the shapes of an inline `<svg>`.

/// The most lines that all the shapes of a page have, which take 16 MB in the display list.
pub(crate) const MAX_LINES: usize = 1 << 20;

/// What may still be drawn on this page.
pub(crate) struct Budget {
    lines: usize,
}

impl Budget {
    pub(crate) fn new() -> Budget {
        Budget::with_lines(MAX_LINES)
    }

    pub(crate) fn with_lines(lines: usize) -> Budget {
        Budget { lines }
    }

    /// Whether there are so many lines left. If not, there are none for what follows either.
    pub(crate) fn take_lines(&mut self, count: usize) -> bool {
        let left = self.lines.checked_sub(count);
        self.lines = left.unwrap_or(0);
        left.is_some()
    }
}
