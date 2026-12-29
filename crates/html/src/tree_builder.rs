// Ported from starfish-rs crates/html/src/tree_builder.rs @ 31d09d3, later fixes @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! Simplified HTML tree builder: a stack of open elements driven by a small
//! set of insertion modes. Synthesizes the `html`/`head`/`body` skeleton,
//! handles void elements, minimal `p`/`li`/`dt`/`dd`/`option` auto-closing, and
//! coalesces text. The full mode lattice, adoption agency, and table foster
//! parenting are out of scope (see the M1 design note).

mod tables;

use crate::MAX_DEPTH;
use crate::tokenizer::{Token, Tokenizer, keep_first_of_each_name};
use starfish_dom::{Attr, Document, Mode as Doctype, NodeId, NodeKind};
use tables::Tables;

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

/// The start tags that close a <p> in button scope (HTML 13.2.6.4.7).
fn closes_p(name: &str) -> bool {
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
    CLOSES_P.contains(&name)
}

fn is_heading(name: &str) -> bool {
    matches!(name, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

/// The elements whose end tag closes all that is open in them, if a table cell or the like does not
/// hide them. The other end tags stop at any block.
fn ends_in_scope(name: &str) -> bool {
    closes_p(name) && !matches!(name, "hr" | "plaintext" | "table" | "xmp")
        || matches!(
            name,
            "applet" | "button" | "marquee" | "object" | "select" | "p"
        )
}

/// The elements whose effect goes on after the block they were opened in ("formatting").
fn is_formatting(name: &str) -> bool {
    matches!(
        name,
        "a" | "b"
            | "big"
            | "code"
            | "em"
            | "font"
            | "i"
            | "nobr"
            | "s"
            | "small"
            | "strike"
            | "strong"
            | "tt"
            | "u"
    )
}

/// The elements that keep the formatting around them out ("marker").
fn hides_formatting(name: &str) -> bool {
    matches!(
        name,
        "applet" | "caption" | "marquee" | "object" | "td" | "template" | "th"
    )
}

/// Whether a start tag opens the formatting elements again that its block has lost. The ones that
/// close a `<p>` don't, and neither do those of heads, tables and rubies.
fn takes_formatting(name: &str) -> bool {
    !closes_p(name)
        && !is_head_element(name)
        && !matches!(
            name,
            "caption"
                | "col"
                | "colgroup"
                | "frame"
                | "frameset"
                | "iframe"
                | "noembed"
                | "param"
                | "rb"
                | "rp"
                | "rt"
                | "rtc"
                | "source"
                | "tbody"
                | "td"
                | "template"
                | "textarea"
                | "tfoot"
                | "th"
                | "thead"
                | "tr"
                | "track"
        )
}

/// An entry of the list of active formatting elements.
struct Formatting {
    el: NodeId,
    /// Equal for elements with the same name and attributes, so that few have to be compared.
    print: u64,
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
    /// The formatting elements that go on, and the ones that keep them out ("list of active
    /// formatting elements", HTML 13.2.4.3). At most `MAX_DEPTH`.
    formatting: Vec<Formatting>,
    /// Whether all of `formatting` is open. Any tag can change that.
    formatting_is_open: bool,
    /// What copies of formatting elements may still cost, about in bytes. A page of n tags could
    /// ask for n times `MAX_DEPTH` of them.
    copies_left: usize,
    /// Whether an element is no longer in `open` though some inside of it are.
    open_has_gaps: bool,
    /// The `<form>` that is open, also one that is no longer in `open`.
    form: Option<NodeId>,
    /// A newline right after `<pre>` and the like is none.
    skips_newline: bool,
    tables: Tables,
}

impl TreeBuilder {
    fn new(input_len: usize) -> Self {
        let mut doc = Document::new();
        // Until there is a doctype.
        doc.mode = Doctype::Quirks;
        TreeBuilder {
            doc,
            open: Vec::new(),
            mode: Mode::Initial,
            head: None,
            head_reopened: false,
            has_svg: false,
            formatting: Vec::new(),
            formatting_is_open: true,
            copies_left: input_len.saturating_mul(16).saturating_add(1 << 20),
            open_has_gaps: false,
            form: None,
            skips_newline: false,
            tables: Tables::default(),
        }
    }

    fn current(&self) -> NodeId {
        *self
            .open
            .last()
            .expect("open stack non-empty in body modes")
    }

    /// How deep the current element is, `<html>` being 1.
    fn depth(&self) -> usize {
        if !self.open_has_gaps {
            return self.open.len();
        }
        let mut depth = 0;
        let mut at = Some(self.current());
        while let Some(n) = at {
            depth += 1;
            at = self.doc.parent(n);
        }
        depth - 1 // the document
    }

    /// Append a new element to the current one. At `MAX_DEPTH` the current one
    /// closes first, so the new one becomes its sibling. The closed one's end
    /// tag then closes nothing, or an outer element of the same name.
    fn insert_element(&mut self, name: &str, attrs: Vec<Attr>) -> NodeId {
        if self.depth() >= MAX_DEPTH {
            while self.depth() >= MAX_DEPTH {
                self.open.pop();
            }
            // A part of a table can be among them.
            self.find_table_part();
        }
        let el = self.doc.create_element(name);
        self.add_attrs(el, attrs);
        let (parent, before) = self.place_in(self.current());
        self.doc.insert_before(parent, el, before);
        el
    }

    /// Insert an element that stays open.
    fn open_element(&mut self, name: &str, attrs: Vec<Attr>) -> NodeId {
        let el = self.insert_element(name, attrs);
        self.open.push(el);
        if is_formatting(name) || hides_formatting(name) {
            self.add_formatting(el);
        }
        self.tables.any |= matches!(name, "table" | "template");
        el
    }

    fn insert_char(&mut self, c: char) {
        self.insert_text(c.encode_utf8(&mut [0u8; 4]));
    }

    fn insert_text(&mut self, s: &str) {
        let (parent, before) = self.place_in(self.current());
        let last = match before {
            Some(before) => self.doc.prev_sibling(before),
            None => self.doc.last_child(parent),
        };
        if let Some(last) = last
            && let NodeKind::Text(t) = &mut self.doc.node_mut(last).kind
        {
            t.push_str(s);
            return;
        }
        let t = self.doc.create_text(s);
        self.doc.insert_before(parent, t, before);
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
            if std::mem::take(&mut self.skips_newline) && token == Token::Character('\n') {
                continue;
            }
            if matches!(token, Token::Doctype { .. }) && self.mode == Mode::Initial {
                self.doc.mode = tok.doctype;
            }
            let is_tag = matches!(token, Token::StartTag { .. } | Token::EndTag { .. });
            self.process(token);
            if is_tag {
                self.end_template_in_head();
                self.find_table_part();
                self.formatting_is_open = self.formatting.is_empty();
                tok.in_svg = self.in_svg(&self.open);
                // Also right inside an element of SVG that holds HTML.
                let above = self.open.split_last().map_or(&[][..], |(_, above)| above);
                tok.has_cdata = tok.in_svg || self.in_svg(above);
            }
        }
        self.end_table_text();
        // <html> and <body>, the only ones that later tags add to.
        for el in self.open.iter().take(2) {
            if let NodeKind::Element(e) = &mut self.doc.node_mut(*el).kind {
                keep_first_of_each_name(&mut e.attrs);
            }
        }
        if self.is_in_head() {
            self.leave_head();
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
            Mode::InBody => self.in_body_or_table(token),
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
            Token::Character(c) if in_head_child => self.insert_char(c),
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
            // What is in it follows the rules of the body.
            Token::StartTag { name, attrs, .. } if name == "template" => {
                self.open_element(&name, attrs);
                self.mode = Mode::InBody;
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
            Token::StartTag { ref name, .. } if is_head_element(name) || name == "template" => {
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

    /// Whether the body has not begun although its rules hold.
    fn is_in_head(&self) -> bool {
        self.mode == Mode::InBody && self.open.get(1).copied() == self.head
    }

    /// Back to the rules of the head after a `<template>` in it.
    fn end_template_in_head(&mut self) {
        if self.is_in_head() && self.open.len() == 2 {
            self.mode = Mode::InHead;
            self.leave_reopened_head();
        }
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

    /// Whether the current element holds only text, which is not formatted.
    fn in_raw_text(&self) -> bool {
        let raw = matches!(
            self.doc.tag_name(self.current()),
            Some("iframe" | "noembed" | "noframes" | "script" | "style" | "textarea" | "title")
        );
        // In SVG none of them does.
        raw && !self.in_svg(&self.open[..self.open.len() - 1])
    }

    /// The rules for SVG come first: an HTML tag ends it, and an end tag can be of an element in it.
    /// Returns whether this was all there is to do.
    fn leaves_svg(&mut self, token: &Token) -> bool {
        let ends_svg = match token {
            Token::StartTag { name, attrs, .. } => ends_svg(name, attrs),
            Token::EndTag { name } if name == "p" || name == "br" => true,
            // Right inside a `<desc>` or the like the current element is one of SVG too.
            Token::EndTag { name }
                if self.in_svg(&self.open) || self.in_svg(&self.open[..self.open.len() - 1]) =>
            {
                for i in (0..self.open.len()).rev() {
                    let tag = self.doc.tag_name(self.open[i]);
                    if tag == Some(name) {
                        self.open.truncate(i);
                        return true;
                    }
                    if tag == Some("svg") {
                        break;
                    }
                }
                false
            }
            _ => false,
        };
        while ends_svg && self.in_svg(&self.open) {
            self.open.pop();
        }
        false
    }

    fn in_body(&mut self, token: Token) {
        match token {
            // A NUL is nothing in HTML.
            Token::Character('\0') => {
                if self.in_svg(&self.open) {
                    self.insert_char(char::REPLACEMENT_CHARACTER);
                }
            }
            Token::Character(c) => {
                if !self.formatting_is_open && !self.in_svg(&self.open) && !self.in_raw_text() {
                    self.reopen_formatting();
                }
                self.insert_char(c);
            }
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
            // There is a head, and the parts of a table are only read in one.
            Token::StartTag { ref name, .. }
                if matches!(
                    name.as_str(),
                    "caption"
                        | "col"
                        | "colgroup"
                        | "frame"
                        | "head"
                        | "tbody"
                        | "td"
                        | "tfoot"
                        | "th"
                        | "thead"
                        | "tr"
                ) => {}
            // Under <html>, the body is what is open.
            Token::StartTag { name, attrs, .. } if name == "body" => {
                if !self.is_in_head() {
                    self.add_attrs(self.open[1], attrs);
                }
            }
            Token::StartTag {
                name,
                attrs,
                self_closing,
            } => {
                let name = if name == "image" {
                    "img".to_string()
                } else {
                    name
                };
                let in_template = self.tables.any && self.open_has("template");
                if name == "form" && self.form.is_some() && !in_template {
                    return;
                }
                let in_select = self.in_scope("select", false);
                if in_select && matches!(name.as_str(), "input" | "select") {
                    self.close_element("select");
                    if name == "select" {
                        return;
                    }
                }
                self.auto_close_for(&name);
                self.skips_newline = matches!(name.as_str(), "listing" | "pre" | "textarea");
                // `<a>` and `<nobr>` end the one before them.
                if name == "a"
                    && let Some(old) = self.last_formatting("a")
                {
                    self.end_formatting("a");
                    self.formatting.retain(|n| n.el != old);
                    let open = self.open.len();
                    self.open.retain(|n| *n != old);
                    // What is open inside of it stays there.
                    self.open_has_gaps |= self.open.len() < open;
                }
                if takes_formatting(&name) {
                    self.reopen_formatting();
                }
                if name == "nobr" && self.in_scope("nobr", false) {
                    self.end_formatting("nobr");
                    self.reopen_formatting();
                }
                self.has_svg |= name == "svg";
                if is_void(&name) || self_closing && name == "svg" {
                    self.insert_element(&name, attrs);
                } else {
                    let el = self.open_element(&name, attrs);
                    if name == "form" && !in_template {
                        self.form = Some(el);
                    }
                }
            }
            Token::EndTag { name } => match name.as_str() {
                "body" | "html" => {
                    if self.in_scope("body", false) {
                        self.mode = Mode::AfterBody;
                    }
                }
                // These two leave an element even if there is none to close.
                "br" => {
                    self.reopen_formatting();
                    self.insert_element("br", Vec::new());
                }
                "p" if !self.in_scope("p", true) => {
                    self.insert_element("p", Vec::new());
                }
                "form" => self.end_form(),
                "template" => self.close_element("template"),
                "li" => {
                    // A list hides the items outside it.
                    if self.finds_in_scope(false, |_, tag| matches!(tag, "li" | "ol" | "ul"))
                        && let Some(i) = self.open.iter().rposition(|n| {
                            matches!(self.doc.tag_name(*n), Some("li" | "ol" | "ul"))
                        })
                        && self.doc.tag_name(self.open[i]) == Some("li")
                    {
                        self.open.truncate(i);
                    }
                }
                _ if is_heading(&name) => {
                    if self.finds_in_scope(false, |_, tag| is_heading(tag)) {
                        let is_open = |n: &NodeId| self.doc.tag_name(*n).is_some_and(is_heading);
                        let i = self
                            .open
                            .iter()
                            .rposition(is_open)
                            .unwrap_or(self.open.len());
                        self.open.truncate(i);
                    }
                }
                _ if is_formatting(&name) => self.end_formatting(&name),
                _ if ends_in_scope(&name) => {
                    if self.in_scope(&name, false) {
                        self.close_element(&name);
                    }
                }
                _ => self.close_unless_special(&name),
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
            Token::Character(c) if c.is_ascii_whitespace() => self.in_body_or_table(token),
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
        match name {
            "li" => self.close_item(&["li"]),
            "dt" | "dd" => self.close_item(&["dt", "dd"]),
            _ => {}
        }
        let stays = name == "table" && self.doc.mode == Doctype::Quirks;
        if closes_p(name) && !stays && self.in_scope("p", true) {
            self.close_element("p");
        }
        let current = self.doc.tag_name(self.current());
        if is_heading(name) && current.is_some_and(is_heading) {
            self.open.pop();
        }
        if name == "button" && self.in_scope("button", false) {
            self.close_element("button");
        }
        // The end tags of the parts of a ruby can be left out. An `<rtc>` holds `<rt>` and `<rp>`.
        if matches!(name, "rb" | "rtc" | "rp" | "rt") && self.in_scope("ruby", false) {
            self.close_implied(if matches!(name, "rp" | "rt") {
                "rtc"
            } else {
                ""
            });
        }
        if matches!(name, "hr" | "optgroup" | "option") {
            if self.in_scope("select", false) {
                self.close_implied(if name == "option" { "optgroup" } else { "" });
            } else if name != "hr" && self.doc.tag_name(self.current()) == Some("option") {
                self.open.pop();
            }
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
        self.finds_in_scope(button, |_, tag: &str| tag == name)
    }

    fn finds_in_scope(&self, button: bool, wanted: impl Fn(NodeId, &str) -> bool) -> bool {
        let mut holds_html = false;
        let mut in_svg = self.in_svg(&self.open);
        for &n in self.open.iter().rev() {
            match self.doc.tag_name(n) {
                // An element of SVG is another one than that of HTML with its name.
                tag if in_svg => in_svg = tag != Some("svg"),
                Some(tag) if wanted(n, tag) => return true,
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

    /// Forget the formatting elements inside a table cell or the like that is closed.
    fn drop_hidden_formatting(&mut self) {
        while let Some(i) = self.formatting.iter().rposition(|n| self.is_marker(n.el))
            && !self.open.contains(&self.formatting[i].el)
        {
            self.formatting.truncate(i);
        }
    }

    fn is_marker(&self, n: NodeId) -> bool {
        self.doc.tag_name(n).is_some_and(hides_formatting)
    }

    /// The last formatting element of this name that no marker hides.
    fn last_formatting(&mut self, name: &str) -> Option<NodeId> {
        self.drop_hidden_formatting();
        let mut shown = self
            .formatting
            .iter()
            .rev()
            .take_while(|n| !self.is_marker(n.el));
        shown
            .find(|n| self.doc.tag_name(n.el) == Some(name))
            .map(|n| n.el)
    }

    /// Append `el` to the list. Of more than three that are alike, the first goes.
    fn add_formatting(&mut self, el: NodeId) {
        self.drop_hidden_formatting();
        let print = self.print_of(el);
        if !self.is_marker(el) {
            let mut alike = 0;
            let mut first = 0;
            for (i, n) in self.formatting.iter().enumerate().rev() {
                if self.is_marker(n.el) {
                    break;
                }
                if n.print == print && self.are_alike(n.el, el) {
                    alike += 1;
                    first = i;
                }
            }
            if alike >= 3 {
                self.formatting.remove(first);
            }
        }
        // shortcut: the standard has no limit, but no more than these could be open anyway.
        if self.formatting.len() == MAX_DEPTH {
            self.formatting.remove(0);
        }
        self.formatting.push(Formatting { el, print });
    }

    /// Whether two elements have the same name and attributes, in any order.
    fn are_alike(&self, a: NodeId, b: NodeId) -> bool {
        let (NodeKind::Element(a), NodeKind::Element(b)) = (self.doc.kind(a), self.doc.kind(b))
        else {
            return false;
        };
        if a.name != b.name || a.attrs.len() != b.attrs.len() {
            return false;
        }
        let sorted = |attrs: &[Attr]| {
            let mut order: Vec<usize> = (0..attrs.len()).collect();
            order.sort_by(|i, j| attrs[*i].name.cmp(&attrs[*j].name));
            order
        };
        // An element has each attribute once.
        let (left, right) = (sorted(&a.attrs), sorted(&b.attrs));
        left.iter()
            .zip(&right)
            .all(|(i, j)| a.attrs[*i] == b.attrs[*j])
    }

    /// The sum over the attributes makes their order no difference.
    fn print_of(&self, n: NodeId) -> u64 {
        let NodeKind::Element(e) = self.doc.kind(n) else {
            return 0;
        };
        // FNV-1a
        let hash = |parts: [&str; 2]| {
            let mut h = 0xcbf2_9ce4_8422_2325u64;
            for part in parts {
                for b in part.bytes().chain([0xff]) {
                    h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
                }
            }
            h
        };
        let name = hash([&e.name, ""]);
        e.attrs
            .iter()
            .fold(name, |sum, a| sum.wrapping_add(hash([&a.name, &a.value])))
    }

    /// Open the formatting elements again that closed with their block, so that what follows is
    /// formatted too ("reconstruct the active formatting elements").
    fn reopen_formatting(&mut self) {
        self.formatting_is_open = true;
        self.drop_hidden_formatting();
        let last_open = self
            .formatting
            .iter()
            .rposition(|n| self.is_marker(n.el) || self.open.contains(&n.el));
        for i in last_open.map_or(0, |i| i + 1)..self.formatting.len() {
            if self.copies_left == 0 {
                self.formatting.clear();
                return;
            }
            let (name, attrs) = self.copy_of(self.formatting[i].el);
            let copy = self.insert_element(&name, attrs);
            self.open.push(copy);
            self.formatting[i].el = copy;
        }
    }

    fn copy_of(&mut self, n: NodeId) -> (String, Vec<Attr>) {
        let NodeKind::Element(e) = self.doc.kind(n) else {
            return (String::new(), Vec::new());
        };
        let size: usize = e
            .attrs
            .iter()
            .map(|a| 64 + a.name.len() + a.value.len())
            .sum();
        let copy = (e.name.clone(), e.attrs.clone());
        self.copies_left = self.copies_left.saturating_sub(128 + size);
        copy
    }

    /// The end tag of a formatting element ("adoption agency algorithm", HTML 13.2.6.4.7). If a
    /// block is open inside of the element, the element ends before the block, and a copy of it
    /// takes what the block has so far.
    fn end_formatting(&mut self, name: &str) {
        if self.doc.tag_name(self.current()) == Some(name)
            && !self.formatting.iter().any(|n| n.el == self.current())
        {
            self.open.pop();
            return;
        }
        for _ in 0..8 {
            let element = self.last_formatting(name).filter(|_| self.copies_left > 0);
            let Some(element) = element else {
                return self.close_unless_special(name);
            };
            let Some(at) = self.open.iter().rposition(|n| *n == element) else {
                self.formatting.retain(|n| n.el != element);
                return;
            };
            if !self.finds_in_scope(false, |n, _| n == element) {
                return;
            }
            // Nothing inside an `<svg>` is one, as what holds HTML there is out of scope.
            let block = (at + 1..self.open.len())
                .take_while(|i| self.doc.tag_name(self.open[*i]) != Some("svg"))
                .find(|i| self.doc.tag_name(self.open[*i]).is_some_and(is_special));
            let Some(mut block_at) = block else {
                self.open.truncate(at);
                self.formatting.retain(|n| n.el != element);
                return;
            };
            let block = self.open[block_at];

            // Copies of the formatting elements between the two go around the block.
            let mut bookmark = self
                .formatting
                .iter()
                .position(|n| n.el == element)
                .unwrap_or(0);
            let mut last = block;
            let mut i = block_at;
            let mut count = 0;
            while i > at + 1 {
                i -= 1;
                count += 1;
                let node = self.open[i];
                let mut listed = self.formatting.iter().position(|n| n.el == node);
                if count > 3
                    && let Some(l) = listed.take()
                {
                    self.formatting.remove(l);
                    if l < bookmark {
                        bookmark -= 1;
                    }
                }
                let Some(l) = listed else {
                    self.open.remove(i);
                    block_at -= 1;
                    continue;
                };
                let copy = self.detached_copy(node);
                self.open[i] = copy;
                self.formatting[l].el = copy;
                if last == block {
                    bookmark = l + 1;
                }
                self.move_to(copy, last);
                last = copy;
            }
            self.doc.detach(last);
            let (parent, before) = self.place_in(self.open[at - 1]);
            self.doc.insert_before(parent, last, before);

            let copy = self.detached_copy(element);
            for child in self.doc.children(block) {
                self.move_to(copy, child);
            }
            self.doc.append_child(block, copy);
            let print = self
                .formatting
                .iter()
                .find(|n| n.el == element)
                .map_or(0, |n| n.print);
            self.formatting
                .insert(bookmark, Formatting { el: copy, print });
            self.formatting.retain(|n| n.el != element);
            self.open.insert(block_at + 1, copy);
            self.open.remove(at);
        }
    }

    fn detached_copy(&mut self, n: NodeId) -> NodeId {
        let (name, attrs) = self.copy_of(n);
        let copy = self.doc.create_element(&name);
        self.add_attrs(copy, attrs);
        copy
    }

    fn move_to(&mut self, parent: NodeId, child: NodeId) {
        self.doc.detach(child);
        self.doc.append_child(parent, child);
    }

    /// A form ends without what is still open in it.
    fn end_form(&mut self) {
        if self.tables.any && self.open_has("template") {
            if self.in_scope("form", false) {
                self.close_element("form");
            }
            return;
        }
        let Some(form) = self.form.take() else {
            return;
        };
        if self.finds_in_scope(false, |n, _| n == form) {
            self.close_implied("");
            self.open_has_gaps |= self.current() != form;
            self.open.retain(|n| *n != form);
        }
    }

    /// Whether an element named `name` is anywhere on the open stack.
    fn open_has(&self, name: &str) -> bool {
        self.open
            .iter()
            .any(|n| self.doc.tag_name(*n) == Some(name))
    }

    /// Like `close_element`, but a block between hides the element ("any other end tag").
    fn close_unless_special(&mut self, name: &str) {
        let mut in_svg = self.in_svg(&self.open);
        for i in (0..self.open.len()).rev() {
            match self.doc.tag_name(self.open[i]) {
                tag if in_svg => in_svg = tag != Some("svg"),
                Some(tag) if tag == name => return self.open.truncate(i),
                Some(tag) if is_special(tag) => return,
                _ => {}
            }
        }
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
    let html = html.strip_prefix('\u{feff}').unwrap_or(html);
    if html.contains('\r') {
        // Line ends are one newline each (HTML 13.2.3.5).
        let html = html.replace("\r\n", "\n").replace('\r', "\n");
        return TreeBuilder::new(html.len()).build(&html);
    }
    TreeBuilder::new(html.len()).build(html)
}
