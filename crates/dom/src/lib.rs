// Ported from starfish-rs crates/dom/src/lib.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! starfish-dom — arena-based DOM node tree.
//!
//! The whole tree is owned by a single [`Document`]; nodes live in a `Vec`
//! indexed by a `u32`-newtype [`NodeId`]. Sibling/parent links are plain
//! integers, so `append_child` is O(1) and traversal needs no borrow dance.

/// Index into `Document::nodes`. Only valid for the `Document` that produced
/// it. Nodes are never removed, so an id never goes stale.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NodeId(u32);

impl NodeId {
    pub fn index(self) -> usize {
        self.0 as usize
    }

    /// `i` must be below `Document::len()`. For side tables kept in a `Vec`.
    pub fn from_index(i: usize) -> NodeId {
        NodeId(u32::try_from(i).expect("node index fits in u32"))
    }
}

#[derive(Debug)]
pub struct Node {
    pub kind: NodeKind,
    parent: Option<NodeId>,
    first_child: Option<NodeId>,
    last_child: Option<NodeId>,
    prev_sibling: Option<NodeId>,
    next_sibling: Option<NodeId>,
}

#[derive(Debug)]
pub enum NodeKind {
    Document,
    Doctype(Doctype),
    Element(Element),
    Text(String),
    Comment(String),
}

#[derive(Debug)]
pub struct Doctype {
    pub name: String,
}

#[derive(Debug)]
pub struct Element {
    /// Lowercased tag name, e.g. `"div"`.
    pub name: String,
    pub attrs: Vec<Attr>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attr {
    /// Lowercased attribute name.
    pub name: String,
    pub value: String,
}

/// What the doctype asks for (HTML 13.2.6.4.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Standards,
    /// Only the heights of lines are those of quirks mode ("limited quirks").
    Limited,
    /// Also without a doctype.
    Quirks,
}

pub struct Document {
    nodes: Vec<Node>,
    root: NodeId,
    pub mode: Mode,
}

impl Document {
    /// New document containing only the `Document` root node (always `nodes[0]`).
    pub fn new() -> Document {
        let root = NodeId(0);
        let nodes = vec![Node {
            kind: NodeKind::Document,
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
        }];
        Document {
            nodes,
            root,
            mode: Mode::Standards,
        }
    }

    pub fn root(&self) -> NodeId {
        self.root
    }

    /// Number of nodes, at least 1. Every `NodeId::index()` is below it.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    fn push(&mut self, kind: NodeKind) -> NodeId {
        let id = NodeId::from_index(self.nodes.len());
        self.nodes.push(Node {
            kind,
            parent: None,
            first_child: None,
            last_child: None,
            prev_sibling: None,
            next_sibling: None,
        });
        id
    }

    // --- node creation (returns a detached node owned by the arena) ---

    pub fn create_element(&mut self, name: &str) -> NodeId {
        self.push(NodeKind::Element(Element {
            name: name.to_ascii_lowercase(),
            attrs: Vec::new(),
        }))
    }

    pub fn create_text(&mut self, data: &str) -> NodeId {
        self.push(NodeKind::Text(data.to_string()))
    }

    pub fn create_comment(&mut self, data: &str) -> NodeId {
        self.push(NodeKind::Comment(data.to_string()))
    }

    pub fn create_doctype(&mut self, name: &str) -> NodeId {
        self.push(NodeKind::Doctype(Doctype {
            name: name.to_ascii_lowercase(),
        }))
    }

    // --- tree mutation ---

    /// Append `child` as the last child of `parent`. `child` must be detached.
    pub fn append_child(&mut self, parent: NodeId, child: NodeId) {
        debug_assert!(self.node(child).parent.is_none(), "child must be detached");
        let last = self.node(parent).last_child;
        self.node_mut(child).parent = Some(parent);
        match last {
            Some(prev) => {
                self.node_mut(prev).next_sibling = Some(child);
                self.node_mut(child).prev_sibling = Some(prev);
            }
            None => {
                self.node_mut(parent).first_child = Some(child);
            }
        }
        self.node_mut(parent).last_child = Some(child);
    }

    /// Insert `child`, which must be detached, before `before`, a child of `parent`. `None` appends it.
    pub fn insert_before(&mut self, parent: NodeId, child: NodeId, before: Option<NodeId>) {
        let Some(next) = before else {
            return self.append_child(parent, child);
        };
        debug_assert!(self.node(child).parent.is_none(), "child must be detached");
        let prev = self.node_mut(next).prev_sibling.replace(child);
        let node = self.node_mut(child);
        node.parent = Some(parent);
        node.prev_sibling = prev;
        node.next_sibling = Some(next);
        match prev {
            Some(prev) => self.node_mut(prev).next_sibling = Some(child),
            None => self.node_mut(parent).first_child = Some(child),
        }
    }

    /// Take `child` out of its parent, with all that is in it. Does nothing if it is detached.
    pub fn detach(&mut self, child: NodeId) {
        let node = self.node_mut(child);
        let Some(parent) = node.parent.take() else {
            return;
        };
        let (prev, next) = (node.prev_sibling.take(), node.next_sibling.take());
        match prev {
            Some(prev) => self.node_mut(prev).next_sibling = next,
            None => self.node_mut(parent).first_child = next,
        }
        match next {
            Some(next) => self.node_mut(next).prev_sibling = prev,
            None => self.node_mut(parent).last_child = prev,
        }
    }

    // --- access ---

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.index()]
    }

    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id.index()]
    }

    pub fn kind(&self, id: NodeId) -> &NodeKind {
        &self.node(id).kind
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.node(id).parent
    }

    pub fn first_child(&self, id: NodeId) -> Option<NodeId> {
        self.node(id).first_child
    }

    pub fn last_child(&self, id: NodeId) -> Option<NodeId> {
        self.node(id).last_child
    }

    pub fn prev_sibling(&self, id: NodeId) -> Option<NodeId> {
        self.node(id).prev_sibling
    }

    pub fn next_sibling(&self, id: NodeId) -> Option<NodeId> {
        self.node(id).next_sibling
    }

    /// Collect children in order (convenience; allocates).
    pub fn children(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut cur = self.first_child(id);
        while let Some(c) = cur {
            out.push(c);
            cur = self.next_sibling(c);
        }
        out
    }

    // --- element helpers ---

    /// Tag name if `id` is an element, else `None`.
    pub fn tag_name(&self, id: NodeId) -> Option<&str> {
        match self.kind(id) {
            NodeKind::Element(e) => Some(&e.name),
            _ => None,
        }
    }

    /// First attribute value with this (already-lowercased) name.
    pub fn get_attribute(&self, id: NodeId, name: &str) -> Option<&str> {
        match self.kind(id) {
            NodeKind::Element(e) => e
                .attrs
                .iter()
                .find(|a| a.name == name)
                .map(|a| a.value.as_str()),
            _ => None,
        }
    }

    /// If `parent`'s last child is a `Text` node, push `s` onto it and return
    /// `true`; otherwise return `false` (caller then creates a new Text node).
    /// Text-coalescing helper for the tree builder.
    pub fn append_text(&mut self, parent: NodeId, s: &str) -> bool {
        if let Some(last) = self.node(parent).last_child {
            if let NodeKind::Text(t) = &mut self.node_mut(last).kind {
                t.push_str(s);
                return true;
            }
        }
        false
    }

    /// Serialize the subtree at `id` to an indented S-expr-ish string (for
    /// tests). The whole document is `serialize(self.root())`.
    pub fn serialize(&self, id: NodeId) -> String {
        let mut out = String::new();
        self.serialize_into(id, 0, &mut out);
        out
    }

    /// Recurses as deep as the tree is; the HTML parser bounds that.
    fn serialize_into(&self, id: NodeId, depth: usize, out: &mut String) {
        for _ in 0..depth {
            out.push_str("  ");
        }
        match self.kind(id) {
            NodeKind::Document => out.push_str("(document"),
            NodeKind::Doctype(d) => {
                out.push_str("(doctype ");
                out.push_str(&d.name);
            }
            NodeKind::Element(e) => {
                out.push_str("(element ");
                out.push_str(&e.name);
                for a in &e.attrs {
                    out.push(' ');
                    out.push_str(&a.name);
                    out.push_str("=\"");
                    out.push_str(&a.value);
                    out.push('"');
                }
            }
            NodeKind::Text(t) => {
                out.push('"');
                out.push_str(t);
                out.push('"');
                return;
            }
            NodeKind::Comment(c) => {
                out.push_str("(comment \"");
                out.push_str(c);
                out.push_str("\")");
                return;
            }
        }
        let children = self.children(id);
        for c in children {
            out.push('\n');
            self.serialize_into(c, depth + 1, out);
        }
        out.push(')');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_before_each_place() {
        for at in 0..3 {
            let mut doc = Document::new();
            let ids = ["a", "b", "new"].map(|name| doc.create_element(name));
            doc.append_child(doc.root(), ids[0]);
            doc.append_child(doc.root(), ids[1]);
            doc.insert_before(doc.root(), ids[2], ids[..2].get(at).copied());
            let mut want = ids[..2].to_vec();
            want.insert(at, ids[2]);
            assert_eq!(doc.children(doc.root()), want);
            let back = [doc.last_child(doc.root()), doc.prev_sibling(want[2]), doc.prev_sibling(want[1])];
            assert_eq!(back, [Some(want[2]), Some(want[1]), Some(want[0])]);
            assert_eq!((doc.parent(ids[2]), doc.prev_sibling(want[0])), (Some(doc.root()), None));
        }
    }

    #[test]
    fn detach_from_each_place() {
        for out in 0..3 {
            let mut doc = Document::new();
            let ids = ["a", "b", "c"].map(|name| doc.create_element(name));
            for id in ids {
                doc.append_child(doc.root(), id);
            }
            doc.detach(ids[out]);
            doc.detach(ids[out]);
            let left: Vec<NodeId> = ids.into_iter().filter(|id| *id != ids[out]).collect();
            assert_eq!(doc.children(doc.root()), left);
            assert_eq!(doc.last_child(doc.root()), Some(left[1]));
            assert_eq!(doc.prev_sibling(left[1]), Some(left[0]));
            assert_eq!((doc.parent(ids[out]), doc.next_sibling(ids[out])), (None, None));
            doc.append_child(left[0], ids[out]);
            assert_eq!(doc.children(left[0]), [ids[out]]);
        }
    }

    #[test]
    fn append_child_links() {
        let mut doc = Document::new();
        let root = doc.root();
        let a = doc.create_element("a");
        let b = doc.create_element("b");
        let c = doc.create_element("c");
        doc.append_child(root, a);
        doc.append_child(a, b);
        doc.append_child(a, c);

        assert_eq!(doc.parent(b), Some(a));
        assert_eq!(doc.parent(c), Some(a));
        assert_eq!(doc.first_child(a), Some(b));
        assert_eq!(doc.next_sibling(b), Some(c));
        assert_eq!(doc.next_sibling(c), None);
        assert_eq!(doc.last_child(a), Some(c));
        assert_eq!(doc.prev_sibling(c), Some(b));
        assert_eq!(doc.prev_sibling(b), None);
        assert_eq!(doc.last_child(b), None);
        // children() in insertion order
        assert_eq!(doc.children(a), vec![b, c]);
    }

    #[test]
    fn get_attribute_first_wins_and_missing() {
        let mut doc = Document::new();
        let e = doc.create_element("div");
        if let NodeKind::Element(el) = &mut doc.node_mut(e).kind {
            el.attrs.push(Attr {
                name: "class".into(),
                value: "first".into(),
            });
            el.attrs.push(Attr {
                name: "class".into(),
                value: "second".into(),
            });
        }
        assert_eq!(doc.get_attribute(e, "class"), Some("first"));
        assert_eq!(doc.get_attribute(e, "id"), None);
    }

    #[test]
    fn tag_name_none_for_non_element() {
        let mut doc = Document::new();
        let t = doc.create_text("hi");
        assert_eq!(doc.tag_name(t), None);
        let e = doc.create_element("p");
        assert_eq!(doc.tag_name(e), Some("p"));
    }

    #[test]
    fn append_text_coalesces() {
        let mut doc = Document::new();
        let p = doc.create_element("p");

        // first append: no existing text child
        assert!(!doc.append_text(p, "a"));
        let t = doc.create_text("a");
        doc.append_child(p, t);
        // second append: coalesces into the existing text node
        assert!(doc.append_text(p, "b"));
        assert_eq!(doc.children(p).len(), 1);
        match doc.kind(doc.children(p)[0]) {
            NodeKind::Text(s) => assert_eq!(s, "ab"),
            _ => panic!("expected text"),
        }

        // a non-text child intervenes: next text append must not coalesce
        let br = doc.create_element("br");
        doc.append_child(p, br);
        assert!(!doc.append_text(p, "c"));
    }

    #[test]
    fn names_lowercased() {
        let mut doc = Document::new();
        let e = doc.create_element("DIV");
        assert_eq!(doc.tag_name(e), Some("div"));
    }

    #[test]
    fn ids_index_side_tables() {
        let mut doc = Document::new();
        assert_eq!((doc.len(), doc.root().index()), (1, 0));
        let a = doc.create_element("a");
        let t = doc.create_text("t");
        assert_eq!((a.index(), t.index(), doc.len()), (1, 2, 3));
        assert_eq!(NodeId::from_index(2), t);
    }

    // The html crate's tests compare against this format.
    #[test]
    fn serialize_format() {
        let mut doc = Document::new();
        let root = doc.root();
        let doctype = doc.create_doctype("HTML");
        let p = doc.create_element("p");
        let text = doc.create_text("a \"b\"\n");
        let comment = doc.create_comment(" c ");
        let br = doc.create_element("br");
        if let NodeKind::Element(el) = &mut doc.node_mut(p).kind {
            for (name, value) in [("class", "x y"), ("hidden", "")] {
                el.attrs.push(Attr {
                    name: name.into(),
                    value: value.into(),
                });
            }
        }
        doc.append_child(root, doctype);
        doc.append_child(root, p);
        doc.append_child(p, text);
        doc.append_child(p, comment);
        doc.append_child(p, br);
        assert_eq!(
            doc.serialize(root),
            "\
(document
  (doctype html)
  (element p class=\"x y\" hidden=\"\"
    \"a \"b\"
\"
    (comment \" c \")
    (element br)))"
        );
        assert_eq!(doc.serialize(br), "(element br)");
    }
}
