// Ported from starfish-rs crates/html/src/tree_builder.rs @ 31d09d3, later fixes @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! Simplified HTML tree builder: a stack of open elements driven by a small
//! set of insertion modes. Synthesizes the `html`/`head`/`body` skeleton,
//! handles void elements, minimal `p`/`li`/`dt`/`dd`/`option` auto-closing, and
//! coalesces text. The full mode lattice, adoption agency, and table foster
//! parenting are out of scope (see the M1 design note).

use crate::MAX_DEPTH;
use crate::tokenizer::{Token, Tokenizer, keep_first_of_each_name};
use starfish_dom::{Attr, Document, NodeId, NodeKind};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Initial,
    BeforeHtml,
    BeforeHead,
    InHead,
    AfterHead,
    InBody,
    AfterBody,
}

const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "basefont", "bgsound", "br", "col", "embed", "hr", "img", "input", "link",
    "meta", "param", "source", "track", "wbr",
];

fn is_void(name: &str) -> bool {
    VOID_ELEMENTS.contains(&name)
}

/// Head-content element names that belong in `<head>`.
fn is_head_element(name: &str) -> bool {
    matches!(
        name,
        "base"
            | "basefont"
            | "bgsound"
            | "link"
            | "meta"
            | "noframes"
            | "title"
            | "style"
            | "script"
    )
}

/// The end tags that count before the body: they go on to it. The others are ignored there.
fn is_end_of_head(name: &str) -> bool {
    matches!(name, "body" | "br" | "html")
}

/// Whether `name` has HTML inside if it is in SVG itself ("HTML integration point"). It hides the
/// HTML elements outside the `<svg>` from the tags in it.
fn holds_html_in_svg(name: &str) -> bool {
    matches!(name, "desc" | "foreignobject" | "title")
}

/// Whether a start tag ends the SVG it is in (HTML 13.2.6.5).
fn ends_svg(name: &str, attrs: &[Attr]) -> bool {
    const HTML_TAGS: &[&str] = &[
        "b",
        "big",
        "blockquote",
        "body",
        "br",
        "center",
        "code",
        "dd",
        "div",
        "dl",
        "dt",
        "em",
        "embed",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "head",
        "hr",
        "i",
        "img",
        "li",
        "listing",
        "menu",
        "meta",
        "nobr",
        "ol",
        "p",
        "pre",
        "ruby",
        "s",
        "small",
        "span",
        "strike",
        "strong",
        "sub",
        "sup",
        "table",
        "tt",
        "u",
        "ul",
        "var",
    ];
    HTML_TAGS.contains(&name)
        || name == "font"
            && attrs
                .iter()
                .any(|a| matches!(a.name.as_str(), "color" | "face" | "size"))
}

/// Whether `name` is in the spec's "special" category (HTML 13.2.4.2). Void
/// elements are left out, as they are never open.
fn is_special(name: &str) -> bool {
    matches!(
        name,
        "address"
            | "applet"
            | "article"
            | "aside"
            | "blockquote"
            | "body"
            | "button"
            | "caption"
            | "center"
            | "colgroup"
            | "dd"
            | "details"
            | "dir"
            | "div"
            | "dl"
            | "dt"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "frame"
            | "frameset"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "head"
            | "header"
            | "hgroup"
            | "html"
            | "iframe"
            | "li"
            | "listing"
            | "main"
            | "marquee"
            | "menu"
            | "nav"
            | "noembed"
            | "noframes"
            | "noscript"
            | "object"
            | "ol"
            | "p"
            | "plaintext"
            | "pre"
            | "script"
            | "search"
            | "section"
            | "select"
            | "style"
            | "summary"
            | "table"
            | "tbody"
            | "td"
            | "template"
            | "textarea"
            | "tfoot"
            | "th"
            | "thead"
            | "title"
            | "tr"
            | "ul"
            | "xmp"
    )
}

struct TreeBuilder {
    doc: Document,
    open: Vec<NodeId>,
    mode: Mode,
    head: Option<NodeId>,
    /// The head was re-opened for a late head element (`</head><style>`) whose
    /// content is still being read; closing it returns to AfterHead.
    head_reopened: bool,
    /// Whether there was an `<svg>`. Without one, `in_svg` has nothing to look for.
    has_svg: bool,
}

impl TreeBuilder {
    fn new() -> Self {
        TreeBuilder {
            doc: Document::new(),
            open: Vec::new(),
            mode: Mode::Initial,
            head: None,
            head_reopened: false,
            has_svg: false,
        }
    }

    fn current(&self) -> NodeId {
        *self
            .open
            .last()
            .expect("open stack non-empty in body modes")
    }

    /// Append a new element to the current one. At `MAX_DEPTH` the current one
    /// closes first, so the new one becomes its sibling. The closed one's end
    /// tag then closes nothing, or an outer element of the same name.
    fn insert_element(&mut self, name: &str, attrs: Vec<Attr>) -> NodeId {
        if self.open.len() == MAX_DEPTH {
            self.open.pop();
        }
        let el = self.doc.create_element(name);
        self.add_attrs(el, attrs);
        let parent = self.current();
        self.doc.append_child(parent, el);
        el
    }

    fn insert_text(&mut self, c: char) {
        let parent = self.current();
        let mut buf = [0u8; 4];
        let s = c.encode_utf8(&mut buf);
        if !self.doc.append_text(parent, s) {
            let t = self.doc.create_text(s);
            self.doc.append_child(parent, t);
        }
    }

    fn insert_comment_under(&mut self, parent: NodeId, data: &str) {
        let c = self.doc.create_comment(data);
        self.doc.append_child(parent, c);
    }

    /// Give `el` more attributes. A later `<html>` or `<body>` tag only adds the
    /// names that are new; `build` drops the others at the end, all at once.
    fn add_attrs(&mut self, el: NodeId, attrs: Vec<Attr>) {
        if let NodeKind::Element(e) = &mut self.doc.node_mut(el).kind {
            e.attrs.extend(attrs);
        }
    }

    /// Synthesize `<html>` under the document, push it, → BeforeHead.
    fn synthesize_html(&mut self) {
        let root = self.doc.root();
        let html = self.doc.create_element("html");
        self.doc.append_child(root, html);
        self.open.push(html);
        self.mode = Mode::BeforeHead;
    }

    /// Synthesize `<head>`, push it, record it, → InHead.
    fn synthesize_head(&mut self) {
        let head = self.insert_element("head", Vec::new());
        self.head = Some(head);
        self.open.push(head);
        self.mode = Mode::InHead;
    }

    /// Synthesize `<body>`, push it, → InBody.
    fn synthesize_body(&mut self) {
        let body = self.insert_element("body", Vec::new());
        self.open.push(body);
        self.mode = Mode::InBody;
    }

    fn build(mut self, input: &str) -> Document {
        let mut tok = Tokenizer::new(input);
        loop {
            let token = tok.next_token();
            if matches!(token, Token::Eof) {
                break;
            }
            let is_tag = matches!(token, Token::StartTag { .. } | Token::EndTag { .. });
            self.process(token);
            if is_tag {
                tok.in_svg = self.in_svg(&self.open);
                // Also right inside an element of SVG that holds HTML.
                let above = self.open.split_last().map_or(&[][..], |(_, above)| above);
                tok.has_cdata = tok.in_svg || self.in_svg(above);
            }
        }
        // <html> and <body>, the only ones that later tags add to.
        for el in self.open.iter().take(2) {
            if let NodeKind::Element(e) = &mut self.doc.node_mut(*el).kind {
                keep_first_of_each_name(&mut e.attrs);
            }
        }
        self.process(Token::Eof);
        self.doc
    }

    /// Process one token in the current mode. Some branches re-enter `process`
    /// to "reprocess" the token after switching modes (the spec's reprocess).
    fn process(&mut self, token: Token) {
        // Once there is an <html>, another one only adds attributes, in every mode.
        let token = match token {
            Token::StartTag { name, attrs, .. } if name == "html" && !self.open.is_empty() => {
                return self.add_attrs(self.open[0], attrs);
            }
            other => other,
        };
        match self.mode {
            Mode::Initial => self.in_initial(token),
            Mode::BeforeHtml => self.in_before_html(token),
            Mode::BeforeHead => self.in_before_head(token),
            Mode::InHead => self.in_head(token),
            Mode::AfterHead => self.in_after_head(token),
            Mode::InBody => self.in_body(token),
            Mode::AfterBody => self.in_after_body(token),
        }
    }

    fn in_initial(&mut self, token: Token) {
        match token {
            Token::Doctype { name } => {
                let root = self.doc.root();
                let dt = self.doc.create_doctype(&name);
                self.doc.append_child(root, dt);
                self.mode = Mode::BeforeHtml;
            }
            Token::Comment(data) => {
                let root = self.doc.root();
                self.insert_comment_under(root, &data);
            }
            Token::Character(c) if c.is_ascii_whitespace() => {}
            other => {
                self.mode = Mode::BeforeHtml;
                self.process(other);
            }
        }
    }

    fn in_before_html(&mut self, token: Token) {
        match token {
            Token::Comment(data) => {
                let root = self.doc.root();
                self.insert_comment_under(root, &data);
            }
            Token::Character(c) if c.is_ascii_whitespace() => {}
            Token::StartTag { name, attrs, .. } if name == "html" => {
                self.synthesize_html();
                self.add_attrs(self.current(), attrs);
            }
            Token::EndTag { ref name } if !is_end_of_head(name) && name != "head" => {
                // stray end tag before html: ignore
            }
            other => {
                self.synthesize_html();
                self.process(other);
            }
        }
    }

    fn in_before_head(&mut self, token: Token) {
        match token {
            Token::Comment(data) => {
                let parent = self.current();
                self.insert_comment_under(parent, &data);
            }
            Token::Character(c) if c.is_ascii_whitespace() => {}
            Token::StartTag { name, attrs, .. } if name == "head" => {
                self.synthesize_head();
                self.add_attrs(self.current(), attrs);
            }
            Token::EndTag { ref name } if !is_end_of_head(name) && name != "head" => {}
            other => {
                self.synthesize_head();
                self.process(other);
            }
        }
    }

    fn in_head(&mut self, token: Token) {
        // If a head-child element (e.g. <title>, <style>) is open, its content
        // goes under it.
        let in_head_child = self.head != Some(self.current());

        match token {
            Token::Character(c) if in_head_child => self.insert_text(c),
            Token::Comment(data) => {
                let parent = self.current();
                self.insert_comment_under(parent, &data);
            }
            Token::Character(c) if c.is_ascii_whitespace() => {}
            Token::StartTag { ref name, .. } if name == "head" => {} // there is one
            Token::StartTag { name, attrs, .. } if is_head_element(&name) => {
                if is_void(&name) {
                    self.insert_element(&name, attrs);
                } else {
                    let el = self.insert_element(&name, attrs);
                    self.open.push(el);
                }
            }
            Token::EndTag { ref name } if name == "head" => self.leave_head(),
            Token::EndTag { ref name } if is_head_element(name) => {
                // pop non-void head element if it is current
                if self.doc.tag_name(self.current()) == Some(name.as_str()) {
                    self.open.pop();
                }
                self.leave_reopened_head();
            }
            Token::EndTag { ref name } if !is_end_of_head(name) => {}
            other => {
                // anything not belonging in head: pop head, → AfterHead, reprocess
                self.leave_head();
                self.process(other);
            }
        }
    }

    fn in_after_head(&mut self, token: Token) {
        match token {
            Token::Comment(data) => {
                let parent = self.current();
                self.insert_comment_under(parent, &data);
            }
            Token::Character(c) if c.is_ascii_whitespace() => {}
            Token::StartTag { ref name, .. } if name == "head" => {} // there is one
            Token::StartTag { ref name, .. } if name == "body" => {
                let attrs = match token {
                    Token::StartTag { attrs, .. } => attrs,
                    _ => unreachable!(),
                };
                let body = self.insert_element("body", attrs);
                self.open.push(body);
                self.mode = Mode::InBody;
            }
            Token::StartTag { ref name, .. } if is_head_element(name) => {
                // late head element: goes into the head, which stays open until
                // a non-void one's end tag, so that its text lands in it
                if let Some(head) = self.head {
                    self.open.push(head);
                    self.mode = Mode::InHead;
                    self.process(token);
                    self.head_reopened = true;
                    self.leave_reopened_head();
                }
            }
            Token::EndTag { ref name } if !is_end_of_head(name) => {}
            other => {
                self.synthesize_body();
                self.process(other);
            }
        }
    }

    /// Pop the head, with a child that is still open at EOF, → AfterHead.
    fn leave_head(&mut self) {
        self.close_element("head");
        self.mode = Mode::AfterHead;
        self.head_reopened = false;
    }

    /// Once a re-opened head has no open child left, go back to AfterHead
    /// (HTML 13.2.6.4.6).
    fn leave_reopened_head(&mut self) {
        if self.head_reopened && self.head == Some(self.current()) {
            self.leave_head();
        }
    }

    /// Whether a tag inside the `open` elements is in SVG, and not in HTML inside of it.
    // shortcut: MathML is read as HTML; upgrade when elements have a namespace.
    fn in_svg(&self, open: &[NodeId]) -> bool {
        if !self.has_svg {
            return false;
        }
        for &n in open.iter().rev() {
            match self.doc.tag_name(n) {
                Some("svg") => return true,
                Some(tag) if holds_html_in_svg(tag) => return false,
                _ => {}
            }
        }
        false
    }

    fn in_body(&mut self, token: Token) {
        let ends_svg = match &token {
            Token::StartTag { name, attrs, .. } => ends_svg(name, attrs),
            Token::EndTag { name } => name == "p" || name == "br",
            _ => false,
        };
        while ends_svg && self.in_svg(&self.open) {
            self.open.pop();
        }
        match token {
            // A NUL is nothing in HTML.
            Token::Character('\0') => {
                if self.in_svg(&self.open) {
                    self.insert_text(char::REPLACEMENT_CHARACTER);
                }
            }
            Token::Character(c) => self.insert_text(c),
            Token::Comment(data) => {
                let parent = self.current();
                self.insert_comment_under(parent, &data);
            }
            Token::Doctype { .. } => {} // stray doctype in body: ignore
            // In SVG, the slash of any tag counts, and no element is void.
            Token::StartTag {
                name,
                attrs,
                self_closing,
            } if self.in_svg(&self.open) => {
                let el = self.insert_element(&name, attrs);
                if !self_closing {
                    self.open.push(el);
                }
            }
            Token::StartTag { ref name, .. } if name == "head" => {} // there is one
            // Under <html>, the body is what is open.
            Token::StartTag { name, attrs, .. } if name == "body" => {
                self.add_attrs(self.open[1], attrs);
            }
            Token::StartTag {
                name,
                attrs,
                self_closing,
            } => {
                self.auto_close_for(&name);
                self.has_svg |= name == "svg";
                if is_void(&name) || self_closing && name == "svg" {
                    self.insert_element(&name, attrs);
                } else {
                    let el = self.insert_element(&name, attrs);
                    self.open.push(el);
                }
            }
            Token::EndTag { name } => match name.as_str() {
                "body" | "html" => self.mode = Mode::AfterBody,
                // These two leave an element even if there is none to close.
                "br" => {
                    self.insert_element("br", Vec::new());
                }
                "p" if !self.in_scope("p", true) => {
                    self.insert_element("p", Vec::new());
                }
                _ => self.close_element(&name),
            },
            Token::Eof => {
                self.open.clear();
            }
        }
    }

    fn in_after_body(&mut self, token: Token) {
        match token {
            Token::Comment(data) => {
                // trailing comments go under <html> (open[0])
                let html = self
                    .open
                    .first()
                    .copied()
                    .unwrap_or_else(|| self.doc.root());
                self.insert_comment_under(html, &data);
            }
            Token::Character(c) if c.is_ascii_whitespace() => {}
            Token::Eof => {
                self.open.clear();
            }
            other => {
                // stray content after body: reprocess in body (lenient)
                self.mode = Mode::InBody;
                self.process(other);
            }
        }
    }

    /// Minimal auto-close: a new start tag closes a currently-open implied
    /// element. `<p>`-ish block tags close an open `<p>`; list/def items close
    /// an open item of the same list; `<option>` closes an open `<option>`.
    fn auto_close_for(&mut self, name: &str) {
        // The start tags that close a <p> in button scope (HTML 13.2.6.4.7).
        const CLOSES_P: &[&str] = &[
            "address",
            "article",
            "aside",
            "blockquote",
            "center",
            "dd",
            "details",
            "dialog",
            "dir",
            "div",
            "dl",
            "dt",
            "fieldset",
            "figcaption",
            "figure",
            "footer",
            "form",
            "h1",
            "h2",
            "h3",
            "h4",
            "h5",
            "h6",
            "header",
            "hgroup",
            "hr",
            "li",
            "listing",
            "main",
            "menu",
            "nav",
            "ol",
            "p",
            "plaintext",
            "pre",
            "search",
            "section",
            "summary",
            "table",
            "ul",
            "xmp",
        ];
        match name {
            "li" => self.close_item(&["li"]),
            "dt" | "dd" => self.close_item(&["dt", "dd"]),
            _ => {}
        }
        if CLOSES_P.contains(&name) && self.in_scope("p", true) {
            self.close_element("p");
        }
        // The end tags of the parts of a ruby can be left out. An `<rtc>` holds `<rt>` and `<rp>`.
        if matches!(name, "rb" | "rtc" | "rp" | "rt") && self.in_scope("ruby", false) {
            self.close_implied(if matches!(name, "rp" | "rt") {
                "rtc"
            } else {
                ""
            });
        }
        if name == "option" && self.open_has("option") {
            self.close_element("option");
        }
    }

    /// End the open list item that a new one follows (HTML 13.2.6.4.7, "li" and
    /// "dd", "dt"). A special element, such as a nested `<ul>` or a table cell,
    /// hides the items outside it.
    fn close_item(&mut self, names: &[&str]) {
        let mut holds_html = false;
        for i in (0..self.open.len()).rev() {
            let Some(tag) = self.doc.tag_name(self.open[i]) else {
                return;
            };
            if names.contains(&tag) {
                self.open.truncate(i);
                return;
            }
            if is_special(tag) && !matches!(tag, "address" | "div" | "p") {
                return;
            }
            if tag == "svg" && holds_html {
                return;
            }
            holds_html |= holds_html_in_svg(tag);
        }
    }

    /// Pop the elements that need no end tag (HTML 13.2.6.3), up to one named `except`.
    fn close_implied(&mut self, except: &str) {
        while let Some(
            tag @ ("dd" | "dt" | "li" | "optgroup" | "option" | "p" | "rb" | "rp" | "rt" | "rtc"),
        ) = self.doc.tag_name(self.current())
            && tag != except
        {
            self.open.pop();
        }
    }

    /// Whether an open `name` is in scope or in button scope (HTML 13.2.4.2).
    fn in_scope(&self, name: &str, button: bool) -> bool {
        let mut holds_html = false;
        for &n in self.open.iter().rev() {
            match self.doc.tag_name(n) {
                Some(tag) if tag == name => return true,
                Some("button") if button => return false,
                Some("svg") if holds_html => return false,
                Some(tag) if holds_html_in_svg(tag) => holds_html = true,
                Some(
                    "applet" | "caption" | "html" | "marquee" | "object" | "select" | "table"
                    | "td" | "template" | "th",
                ) => return false,
                _ => {}
            }
        }
        false
    }

    /// Whether an element named `name` is anywhere on the open stack.
    fn open_has(&self, name: &str) -> bool {
        self.open
            .iter()
            .any(|&n| self.doc.tag_name(n) == Some(name))
    }

    /// Search the open stack top-down for `name`; if found, pop through it.
    /// Void elements are never on the stack, so their end tags are ignored.
    fn close_element(&mut self, name: &str) {
        if let Some(idx) = self
            .open
            .iter()
            .rposition(|&n| self.doc.tag_name(n) == Some(name))
        {
            self.open.truncate(idx);
        }
        // not found: stray end tag, ignore
    }
}

/// Parse an HTML document string into a DOM `Document`. Infallible/lenient.
/// Elements nested deeper than `MAX_DEPTH` become siblings.
pub fn parse(html: &str) -> Document {
    // The BOM belongs to the encoding, not to the document (HTML 13.2.3.2).
    TreeBuilder::new().build(html.strip_prefix('\u{feff}').unwrap_or(html))
}
