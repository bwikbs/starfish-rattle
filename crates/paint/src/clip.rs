//! What `overflow` cuts off (CSS 2.1 §11.1.1). Not from starfish-rs, whose clips are nested commands: boxes are
//! not painted in the order they are nested in, and a positioned one can leave the clip it is in.

use std::collections::BTreeMap;

use starfish_dom::{Document, NodeId};
use starfish_layout::{BoxId, BoxKind, BoxTree, Rect, transform_of};
use starfish_style::{Overflow, Position, StyledTree};

use crate::display::{Corners, PaintCmd};
use crate::effects::padding_shape;
use crate::order::own_style;

/// How many round boxes cut one box.
// shortcut: those further out are square; each takes time for every pixel in its corners. Raise it if a page needs more.
const MAX_ROUND: usize = 8;

/// The boxes of a page that cut what is in them.
pub(crate) struct Clips {
    /// By box index: the nearest box that cuts it. Empty if no element of the page cuts anything.
    of_box: Vec<Option<BoxId>>,
    /// By the index of a box that cuts.
    cuts: BTreeMap<usize, Cut>,
}

struct Cut {
    /// What is in the padding boxes of this box and of all that cut it.
    rect: Rect,
    /// The padding box of this one, if it is round.
    round: Option<(Rect, Corners)>,
    /// The nearest box that cuts this one and is round.
    around: Option<BoxId>,
}

/// A box to look at.
struct Spot {
    id: BoxId,
    /// What cuts it in the flow, and as an `absolute` and a `fixed` box.
    flow: Option<BoxId>,
    absolute: Option<BoxId>,
    fixed: Option<BoxId>,
    /// What cuts the content of the nearest `<li>`.
    item: Option<BoxId>,
}

impl Clips {
    pub fn new(tree: &BoxTree, doc: &Document, styled: &StyledTree) -> Clips {
        let mut clips = Clips { of_box: Vec::new(), cuts: BTreeMap::new() };
        let hides = |n: NodeId| styled.get(n).is_some_and(|s| s.overflow == Overflow::Hidden);
        if !(0..doc.len()).any(|i| hides(NodeId::from_index(i))) {
            return clips;
        }
        clips.of_box = vec![None; tree.len()];
        let root = tree.root();
        // The `overflow` of the root is that of the viewport, or the body's is, and the picture is all of the page.
        let is_body = |id: &BoxId| doc.tag_name(tree.get(*id).style.node()) == Some("body");
        let body = tree.get(root).children.iter().copied().find(is_body).filter(|_| !hides(tree.get(root).style.node()));

        // What cuts the inline elements that are containing blocks, by their index.
        let mut holders = BTreeMap::new();
        let mut stack = vec![Spot { id: root, flow: None, absolute: None, fixed: None, item: None }];
        while let Some(Spot { id, flow, absolute, fixed, item }) = stack.pop() {
            let b = tree.get(id);
            let style = own_style(b, styled);
            let position = style.map_or(Position::Static, |s| s.position);
            let by = match position {
                // Layout puts it into the first block of its item, which may cut.
                _ if b.kind == BoxKind::Marker => item,
                Position::Fixed => fixed,
                Position::Absolute => {
                    let holder = tree.holder(b.style.node());
                    holder.and_then(|n| holders.get(&n.index()).copied()).unwrap_or(absolute)
                }
                _ => flow,
            };
            clips.of_box[id.index()] = by;
            if b.kind == BoxKind::InlineBox {
                holders.insert(b.style.node().index(), by);
            }
            let mut inside = by;
            if let Some(s) = style
                && s.overflow == Overflow::Hidden
                && matches!(b.kind, BoxKind::BlockContainer | BoxKind::InlineBlock)
                && id != root
                && Some(id) != body
            {
                let (rect, corners) = padding_shape(b, s);
                let outer = by.and_then(|by| clips.cuts.get(&by.index()));
                let cut = Cut {
                    rect: outer.map_or(rect, |outer| overlap(&outer.rect, &rect)),
                    round: (!corners.is_square()).then_some((rect, corners)),
                    around: outer.and_then(|outer| if outer.round.is_some() { by } else { outer.around }),
                };
                clips.cuts.insert(id.index(), cut);
                inside = Some(id);
            }
            let is_transformed = transform_of(b.kind, b.style, styled).is_some();
            let absolute = if is_transformed || position != Position::Static { inside } else { absolute };
            let fixed = if is_transformed { inside } else { fixed };
            let is_item = style.is_some() && doc.tag_name(b.style.node()) == Some("li");
            let item = if is_item { inside } else { item };
            // In document order, as an inline element comes before what is in it.
            stack.extend(b.children.iter().rev().map(|&id| Spot { id, flow: inside, absolute, fixed, item }));
        }
        clips
    }

    /// The nearest box that cuts `id`.
    pub fn of(&self, id: BoxId) -> Option<BoxId> {
        *self.of_box.get(id.index())?
    }

    /// The nearest box that cuts the joined borders of the table `id`: itself, if it is round.
    pub fn of_lines(&self, id: BoxId) -> Option<BoxId> {
        let is_round = self.cuts.get(&id.index()).is_some_and(|cut| cut.round.is_some());
        if is_round { Some(id) } else { self.of(id) }
    }

    /// The command for what `by` leaves, with all that cuts it.
    pub fn command(&self, by: Option<BoxId>) -> PaintCmd {
        let get = |id: BoxId| self.cuts.get(&id.index());
        let mut round = Vec::new();
        let mut next = by;
        while let Some(cut) = next.and_then(get).filter(|_| round.len() < MAX_ROUND) {
            round.extend(cut.round);
            next = cut.around;
        }
        // The outermost first.
        round.reverse();
        PaintCmd::Clip { rect: by.and_then(get).map(|cut| cut.rect), round }
    }
}

/// What is in both. It has no size if there is nothing.
pub(crate) fn overlap(a: &Rect, b: &Rect) -> Rect {
    // Not `max`: the compilers differ in the sign of the larger one of 0 and -0.
    let (x, y) = (if a.x > b.x { a.x } else { b.x }, if a.y > b.y { a.y } else { b.y });
    let (right, bottom) = ((a.x + a.width).min(b.x + b.width), (a.y + a.height).min(b.y + b.height));
    Rect { x, y, width: (right - x).max(0.0), height: (bottom - y).max(0.0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{fonts, page};
    use crate::{ImageStore, build_display_list};

    #[test]
    fn an_overlap_has_the_same_zero_in_both_compilers() {
        let at = |x: f32| Rect { x, y: x, width: 9.0, height: 9.0 };
        for (a, b) in [(0.0, -0.0), (-0.0, 0.0)] {
            let r = overlap(&at(a), &at(b));
            assert_eq!([r.x.to_bits(), r.y.to_bits()], [b.to_bits(); 2]);
        }
    }

    /// The commands of a page: `F10` for a fill whose color has a red of 10, a word, `C x y width height` with a
    /// `~radius` for each round box, or `C -`.
    fn drawn(html: &str) -> String {
        let fonts = fonts();
        let css = "html,body,p{margin:0} .o{overflow:hidden;width:50px;height:40px} .r{position:relative} \
                   .a{position:absolute} .x{width:99px;height:9px}";
        let (doc, styled, tree) = page(html, css, 400.0, &fonts);
        names(&build_display_list(&tree, &doc, &styled, &fonts, &ImageStore::new(), (400.0, 300.0)))
    }

    fn names(cmds: &[PaintCmd]) -> String {
        let name = |cmd: &PaintCmd| match cmd {
            PaintCmd::FillRect { color, .. } | PaintCmd::FillRound { color, .. } => format!("F{}", color.r),
            PaintCmd::GlyphRun { text, .. } => text.clone(),
            PaintCmd::Clip { rect: None, round } if round.is_empty() => "C -".to_string(),
            PaintCmd::Clip { rect: Some(r), round } => {
                let round: String = round.iter().map(|(_, c)| format!("~{}", c.x[0])).collect();
                format!("C {} {} {} {}{round}", r.x, r.y, r.width, r.height)
            }
            PaintCmd::PushLayer { .. } => "(".to_string(),
            PaintCmd::PopLayer => ")".to_string(),
            other => format!("{other:?}"),
        };
        cmds.iter().map(name).collect::<Vec<_>>().join(", ")
    }

    /// A box with this class and style, whose color has a red of `red`.
    fn div(class: &str, red: u8, style: &str, inside: &str) -> String {
        format!("<div class='{class}' style='background:rgb({red},0,0);{style}'>{inside}</div>")
    }

    #[test]
    fn overflow_cuts_the_padding_box() {
        let html = div("o", 1, "border:3px solid rgb(9,0,0);padding:2px", &div("x", 2, "", "a")) + &div("x", 3, "", "b");
        assert_eq!(drawn(&html), "F1, F9, F9, F9, F9, C 3 3 54 44, F2, C -, F3, C 3 3 54 44, a, C -, b");
        // One in another cuts to what is in both.
        let html = div("o", 1, "", &div("o", 2, "margin:30px 0 0 20px", &div("x", 3, "", "")));
        assert_eq!(drawn(&html), "F1, C 0 0 50 40, F2, C 20 30 30 10, F3");
        let html = div("o", 1, "", &div("o", 2, "margin-left:70px", &div("x", 3, "", "")));
        assert_eq!(drawn(&html), "F1, C 0 0 50 40, F2, C 70 0 0 40, F3");
        // An inline block does, too.
        let html = format!("<b class=o style='display:inline-block'>{}</b>", div("x", 1, "", ""));
        assert_eq!(drawn(&html), "C 0 0 50 40, F1");
    }

    #[test]
    fn a_positioned_box_is_cut_with_its_containing_block() {
        let inner = |class: &str, style: &str| div("o", 1, "", &div(class, 2, style, &div("x", 3, "", "")));
        assert_eq!(drawn(&inner("x r", "")), "F1, C 0 0 50 40, F2, F3");
        assert_eq!(drawn(&inner("x a", "")), "F1, F2, F3");
        assert_eq!(drawn(&inner("x", "position:fixed")), "F1, F2, F3");
        // If the box that cuts is itself the containing block, or one in it.
        let html = div("o r", 1, "", &div("x a", 2, "", ""));
        assert_eq!(drawn(&html), "F1, C 0 0 50 40, F2");
        let html = div("o r", 1, "", &div("x", 2, "position:fixed", ""));
        assert_eq!(drawn(&html), "F1, F2");
        let html = div("o", 1, "", &div("x r", 2, "", &div("x a", 3, "", "")));
        assert_eq!(drawn(&html), "F1, C 0 0 50 40, F2, F3");
        let html = div("r", 1, "height:50px", &div("o", 2, "", &div("x a", 3, "", "")));
        assert_eq!(drawn(&html), "F1, F2, F3");
        // That one can be an inline element.
        let html = format!("<div class=o><b class=r><b>{}</b></b></div>", div("x a", 2, "", ""));
        assert_eq!(drawn(&html), "C 0 0 50 40, F2");
        let html = format!("<div class=o><b><b>{}</b></b></div>", div("x a", 2, "", ""));
        assert_eq!(drawn(&html), "F2");
        // With a block between the two, which may cut, too.
        let html = format!("<div class=o><b class=r>{}</b></div>", div("", 1, "", &div("x a", 2, "", "")));
        assert_eq!(drawn(&html), "C 0 0 50 40, F1, F2");
        let html = format!("<b class=r>{}</b>", div("o", 1, "", &div("x a", 2, "", "")));
        assert_eq!(drawn(&html), "F1, F2");
        // One that floats has a box as any other.
        let html = format!("<b class=r style='float:left'>{}</b>", div("o", 1, "", &div("x a", 2, "", "")));
        assert_eq!(drawn(&html), "F1, F2");
    }

    #[test]
    fn a_transform_and_what_cuts() {
        // A box is cut where it has moved to, and one that cuts takes that along.
        let html = div("o", 1, "", &div("x", 2, "transform:translate(9px,8px)", ""));
        assert_eq!(drawn(&html), "F1, C 0 0 50 40, F2");
        let html = div("o", 1, "transform:translate(9px,8px)", &div("x", 2, "", ""));
        assert_eq!(drawn(&html), "F1, C 9 8 50 40, F2");
        // It cuts all that goes by it.
        for position in ["position:absolute", "position:fixed"] {
            let inner = div("x", 3, position, "");
            assert_eq!(drawn(&div("o", 1, "transform:scale(1)", &inner)), "F1, C 0 0 50 40, F3", "{position}");
            // Also what cuts only the box around, but not what is between the two.
            let html = div("o", 1, "", &div("", 2, "transform:scale(1);height:9px", &inner));
            assert_eq!(drawn(&html), "F1, C 0 0 50 40, F2, F3", "{position}");
            let html = div("", 1, "transform:scale(1)", &div("o", 2, "", &inner));
            assert_eq!(drawn(&html), "F1, F2, F3", "{position}");
        }
        // A relative one between them does not cut a fixed one.
        let html = div("", 1, "transform:scale(1)", &div("o r", 2, "", &div("x", 3, "position:fixed", "")));
        assert_eq!(drawn(&html), "F1, F2, F3");
    }

    #[test]
    fn round_boxes_cut_with_their_inner_corners() {
        let html = div("o", 1, "border-radius:9px;border:2px solid rgb(1,0,0)", &div("o", 2, "", &div("o", 3, "border-radius:5px", "a")));
        assert!(drawn(&html).ends_with("C 2 2 50 40~7, F2, C 2 2 50 40~7, F3, C 2 2 50 40~7~5, a"), "{}", drawn(&html));
        // The nearest 8 of them, in 500 boxes.
        let round = |i: usize| format!("<div class=o style='border-radius:{}px'>", i % 13);
        let html: String = (0..500).map(round).collect::<String>() + "a";
        // 499 % 13 is 5, and those with a radius of 0 are square.
        assert_eq!(drawn(&html), "C 0 0 50 40~10~11~12~1~2~3~4~5, a");
    }

    #[test]
    fn the_overflow_of_the_page_cuts_nothing() {
        let of = |css: &str| {
            let fonts = fonts();
            let css = format!("html,body{{margin:0}} div{{width:99px;height:9px;background:red}} {css}");
            let (doc, styled, tree) = page("<body><div>", &css, 400.0, &fonts);
            names(&build_display_list(&tree, &doc, &styled, &fonts, &ImageStore::new(), (400.0, 300.0)))
        };
        assert_eq!(of("body{overflow:hidden;width:20px;height:9px}"), "F255");
        assert_eq!(of("html{overflow:hidden;width:20px}"), "F255");
        // That of the body is its own then.
        assert_eq!(of("html{overflow:hidden} body{overflow:hidden;width:20px;height:9px}"), "C 0 0 20 9, F255");
    }

    #[test]
    fn a_marker_is_cut_with_the_content_of_its_item() {
        let list = |style: &str, inside: &str| format!("<ul style='margin:0;padding:0 0 0 30px'><li style='{style}'>{inside}</ul>");
        let two = div("o", 1, "", &div("o", 2, "height:20px", "a"));
        assert_eq!(drawn(&list("", &two)), "F1, C 30 0 50 40, F2, C -, F0, C 30 0 50 20, a");
        // An item that cuts, and what is around it.
        assert_eq!(drawn(&list("overflow:hidden", &two)), "C 30 0 370 40, F1, C 30 0 50 40, F2, C 30 0 370 40, F0, C 30 0 50 20, a");
        let html = div("o", 3, "", &list("", &div("o", 1, "", "a")));
        assert_eq!(drawn(&html), "F3, C 0 0 50 40, F1, F0, C 30 0 20 40, a");
        // Each goes by its own item.
        let html = list("overflow:hidden;width:50px", &("a".to_string() + &list("list-style:disc", &div("o", 1, "", "b"))));
        assert_eq!(drawn(&html), "C 30 0 50 59, F1, F0, a, F0, C 60 19 20 40, b");
    }

    #[test]
    fn a_layer_comes_after_its_clip() {
        let html = div("o", 1, "", &(div("x", 2, "opacity:.5", "") + &div("o", 3, "opacity:.5", &div("x", 4, "", ""))));
        assert_eq!(drawn(&html), "F1, C 0 0 50 40, (, F2, ), (, F3, C 0 9 50 31, F4, )");
    }
}
