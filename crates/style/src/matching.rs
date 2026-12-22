// Ported from starfish-rs crates/style/src/matching.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! Selector matching against the DOM, right to left with backtracking.

use starfish_css::{Combinator, Compound, Selector, SelectorPart};
use starfish_dom::{Document, NodeId};

/// Whether `element` (an element node) matches `selector`.
///
/// Only the leftmost descendant combinator passed so far is ever retried: moving an earlier one up
/// leaves the rest of the selector fewer ancestors, so it can't turn a failure into a match. This
/// keeps the work at tree depth times selector length, where trying every combination is exponential.
pub fn matches(doc: &Document, element: NodeId, selector: &Selector) -> bool {
    let parts = &selector.parts;
    if parts.is_empty() {
        return false;
    }
    let mut node = element;
    let mut i = parts.len() - 1;
    // The ancestor tried last for a descendant combinator, and the index of its compound.
    let mut retry: Option<(NodeId, usize)> = None;
    loop {
        if compound_matches(doc, node, compound_at(parts, i)) {
            if i == 0 {
                return true;
            }
            let parent = parent_element(doc, node);
            match (combinator_at(parts, i - 1), parent) {
                (Combinator::Descendant, Some(p)) => {
                    node = p;
                    i -= 2;
                    retry = Some((node, i));
                    continue;
                }
                (Combinator::Child, Some(p)) => {
                    node = p;
                    i -= 2;
                    continue;
                }
                (_, None) => return false,
            }
        }
        let Some((tried, at)) = retry else { return false };
        let Some(p) = parent_element(doc, tried) else { return false };
        node = p;
        i = at;
        retry = Some((node, i));
    }
}

fn parent_element(doc: &Document, node: NodeId) -> Option<NodeId> {
    doc.parent(node).filter(|p| doc.tag_name(*p).is_some())
}

fn compound_at(parts: &[SelectorPart], i: usize) -> &Compound {
    match &parts[i] {
        SelectorPart::Compound(c) => c,
        SelectorPart::Combinator(_) => unreachable!("expected compound at index {i}"),
    }
}

fn combinator_at(parts: &[SelectorPart], i: usize) -> &Combinator {
    match &parts[i] {
        SelectorPart::Combinator(c) => c,
        SelectorPart::Compound(_) => unreachable!("expected combinator at index {i}"),
    }
}

/// All simple selectors in `c` must hold (AND).
fn compound_matches(doc: &Document, element: NodeId, c: &Compound) -> bool {
    // tag (both already lowercased). `universal`/`None` impose no constraint.
    if let Some(t) = &c.tag {
        if doc.tag_name(element) != Some(t.as_str()) {
            return false;
        }
    }
    // ids: each requested id must equal the single id attribute.
    if !c.ids.is_empty() {
        match doc.get_attribute(element, "id") {
            Some(id) => {
                if c.ids.iter().any(|want| want != id) {
                    return false;
                }
            }
            None => return false,
        }
    }
    // classes: every requested class present in the space-split set.
    if !c.classes.is_empty() {
        let attr = doc.get_attribute(element, "class").unwrap_or("");
        for want in &c.classes {
            if !attr.split_ascii_whitespace().any(|cls| cls == want) {
                return false;
            }
        }
    }
    true
}
