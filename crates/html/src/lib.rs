// Ported from starfish-rs crates/html/src/lib.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! starfish-html — a hand-rolled HTML tokenizer + tree builder that turns an
//! HTML document string into a `starfish_dom::Document`. Pragmatic subset of
//! the WHATWG HTML spec; no JavaScript, no networking. See the M1 design note.

mod references;
pub mod tokenizer;
mod tree_builder;

pub use starfish_dom::{Document, NodeId};
pub use tree_builder::parse;

/// Deepest nesting of elements that `parse` builds, `<html>` being 1. Later
/// stages recurse over the tree, so this is what bounds their stack.
pub const MAX_DEPTH: usize = 512;

#[cfg(test)]
mod tests {
    use super::{Document, MAX_DEPTH, NodeId, parse};
    use starfish_dom::{Mode, NodeKind};

    // Convenience: serialize the whole document for shape assertions.
    fn shape(html: &str) -> String {
        let doc = parse(html);
        doc.serialize(doc.root())
    }

    #[test]
    fn full_document() {
        let html =
            "<!DOCTYPE html><html><head><title>T</title></head><body><p>Hi</p></body></html>";
        assert_eq!(
            shape(html),
            "\
(document
  (doctype html)
  (element html
    (element head
      (element title
        \"T\"))
    (element body
      (element p
        \"Hi\"))))"
        );
    }

    #[test]
    fn script_in_head_closes_before_the_body() {
        // Without and with explicit head / body tags: one body, after the head.
        let expected = "\
(document
  (element html
    (element head
      (element script
        \"x\"))
    (element body
      (element p
        \"hi\"))))";
        assert_eq!(shape("<script>x</script><p>hi"), expected);
        let full = "<html><head><script>x</script></head><body><p>hi</p></body></html>";
        assert_eq!(shape(full), expected);
    }

    #[test]
    fn late_head_elements_go_into_the_head() {
        let html = "<head><meta></head> <style>p{a:b}</style>\n<script>x<y</script>\
<title>T&amp;U</title><link><body class=c>hi";
        assert_eq!(
            shape(html),
            "\
(document
  (element html
    (element head
      (element meta)
      (element style
        \"p{a:b}\")
      (element script
        \"x<y\")
      (element title
        \"T&U\")
      (element link))
    (element body class=\"c\"
      \"hi\")))"
        );
    }

    #[test]
    fn unclosed_head_element_at_eof() {
        assert_eq!(shape("<head><style>a"), shape("<head></head><style>a"));
        assert_eq!(
            shape("<head></head><style>a"),
            "\
(document
  (element html
    (element head
      (element style
        \"a\"))
    (element body)))"
        );
    }

    #[test]
    fn implied_skeleton() {
        assert_eq!(
            shape("<p>hi"),
            "\
(document
  (element html
    (element head)
    (element body
      (element p
        \"hi\"))))"
        );
    }

    #[test]
    fn void_element() {
        // <br> is a leaf; "text" is a sibling of <br>, not its child.
        assert_eq!(
            shape("<div><br>text</div>"),
            "\
(document
  (element html
    (element head)
    (element body
      (element div
        (element br)
        \"text\"))))"
        );
    }

    #[test]
    fn auto_close_p() {
        assert_eq!(
            shape("<p>one<p>two"),
            "\
(document
  (element html
    (element head)
    (element body
      (element p
        \"one\")
      (element p
        \"two\"))))"
        );
    }

    #[test]
    fn auto_close_li() {
        assert_eq!(
            shape("<ul><li>a<li>b</ul>"),
            "\
(document
  (element html
    (element head)
    (element body
      (element ul
        (element li
          \"a\")
        (element li
          \"b\")))))"
        );
    }

    #[test]
    fn auto_close_li_across_block() {
        // The second <li> closes the first one even though a <div> is open
        // inside it; "b" lands in the second <li>, a sibling of the first.
        assert_eq!(
            shape("<ul><li><div>a<li>b</ul>"),
            "\
(document
  (element html
    (element head)
    (element body
      (element ul
        (element li
          (element div
            \"a\"))
        (element li
          \"b\")))))"
        );
    }

    #[test]
    fn auto_close_dt_dd_siblings() {
        assert_eq!(
            shape("<dl><dt>a<dd>b<dt>c</dl>"),
            "\
(document
  (element html
    (element head)
    (element body
      (element dl
        (element dt
          \"a\")
        (element dd
          \"b\")
        (element dt
          \"c\")))))"
        );
    }

    #[test]
    fn auto_close_option() {
        // Only right inside of it, as in Chrome; starfish-rs also closes a `<b>` between.
        assert_body(
            "<select><option>x<option><b>y<option>z",
            "(element body
      (element select
        (element option
          \"x\")
        (element option
          (element b
            \"y\"
            (element option
              \"z\")))))",
        );
    }

    #[test]
    fn text_coalescing_across_reference() {
        // a&amp;b -> single text node "a&b"
        let doc = parse("<p>a&amp;b");
        let root = doc.root();
        let html = doc.children(root)[0];
        let body = doc.children(html)[1];
        let p = doc.children(body)[0];
        let kids = doc.children(p);
        assert_eq!(kids.len(), 1);
        match doc.kind(kids[0]) {
            starfish_dom::NodeKind::Text(s) => assert_eq!(s, "a&b"),
            _ => panic!("expected single text node"),
        }
    }

    #[test]
    fn stray_end_tag() {
        // The unmatched </div> is ignored; <p> holds text "xy".
        assert_eq!(
            shape("<p>x</div>y</p>"),
            "\
(document
  (element html
    (element head)
    (element body
      (element p
        \"xy\"))))"
        );
    }

    #[test]
    fn attributes_reach_dom() {
        let doc = parse(r#"<a href="u">L</a>"#);
        let root = doc.root();
        let html = doc.children(root)[0];
        let body = doc.children(html)[1];
        let a = doc.children(body)[0];
        assert_eq!(doc.get_attribute(a, "href"), Some("u"));
    }

    #[test]
    fn comment_placement() {
        assert_eq!(
            shape("<body><!--c--></body>"),
            "\
(document
  (element html
    (element head)
    (element body
      (comment \"c\"))))"
        );
    }

    #[test]
    fn unclosed_at_eof() {
        assert_eq!(
            shape("<div><span>hi"),
            "\
(document
  (element html
    (element head)
    (element body
      (element div
        (element span
          \"hi\")))))"
        );
    }

    #[test]
    fn unterminated_comment_no_panic() {
        // should not panic; comment captured to EOF
        let doc = parse("<p><!-- oops");
        let _ = doc.serialize(doc.root());
    }

    #[test]
    fn typical_static_page_smoke() {
        let html = "<!DOCTYPE html><html><head><title>Page</title></head><body>\
<h1>Title</h1><p>A <a href=\"l\">link</a>.</p>\
<ul><li>one<li>two</ul><img src=\"i.png\"><div><div>nested</div></div></body></html>";
        let doc = parse(html);
        let out = doc.serialize(doc.root());
        // Spot-check structural anchors rather than the whole string.
        assert!(out.starts_with("(document\n  (doctype html)\n  (element html"));
        assert!(out.contains("(element h1\n"));
        assert!(out.contains("(element a href=\"l\"\n"));
        assert!(out.contains("(element li\n          \"one\")"));
        assert!(out.contains("(element img src=\"i.png\")"));
        assert!(out.contains("(element div\n        (element div\n          \"nested\")"));
    }

    /// Elements on the longest path from `id` down, and how many there are in all.
    fn depth_and_count(doc: &Document, id: NodeId) -> (usize, usize) {
        let (mut deepest, mut count) = (0, 0);
        let mut todo = vec![(id, 0)];
        while let Some((id, above)) = todo.pop() {
            let depth = above + usize::from(doc.tag_name(id).is_some());
            count += depth - above;
            deepest = deepest.max(depth);
            for child in doc.children(id) {
                todo.push((child, depth));
            }
        }
        (deepest, count)
    }

    #[test]
    fn nesting_is_cut_at_max_depth() {
        let html = format!("{}x<br>y{}<p>z", "<div>".repeat(600), "</div>".repeat(600));
        let doc = parse(&html);
        // html, head, body, 600 div, br, p: none is lost
        assert_eq!(depth_and_count(&doc, doc.root()), (MAX_DEPTH, 605));
        let text = doc.serialize(doc.root());
        let at = |s: &str| text.find(s).expect("is in the tree");
        assert!(at("\"x\"") < at("(element br)") && at("(element br)") < at("\"y\""));
        // Closing the divs still ends in <body>.
        assert!(text.ends_with("\n      (element p\n        \"z\"))))"));
    }

    #[test]
    fn nesting_at_max_depth_is_untouched() {
        let inside = MAX_DEPTH - 2; // under html and body
        let doc = parse(&"<i>".repeat(inside));
        assert_eq!(depth_and_count(&doc, doc.root()), (MAX_DEPTH, inside + 3));
        let mut id = doc.root();
        while let Some(child) = doc.last_child(id) {
            assert_eq!(doc.next_sibling(child), None);
            id = child;
        }
    }

    // The <style> of docs/examples/demo.html.
    const DEMO_STYLE: &str = "
  body { margin: 16px; background-color: #f0f4f8; font-family: sans; }
  h1 { color: #1a3d6d; font-size: 28px; font-weight: normal; }
  .card {
    background-color: #ffffff;
    border: 4px solid #e07b39;
    padding: 12px;
    margin: 10px 0;
    width: 60%;
  }
  .tag { color: #2e8b57; }
  p { color: #333333; font-size: 16px; }
";

    #[test]
    fn demo_style_text_is_unchanged() {
        let html = format!(
            "<!DOCTYPE html>\n<html>\n<head>\n<style>{DEMO_STYLE}</style>\n</head>\n<body>\n  <h1>starfish-rs</h1>\n</body>\n</html>\n"
        );
        let doc = parse(&html);
        let html = doc.last_child(doc.root()).unwrap();
        let head = doc.first_child(html).unwrap();
        let style = doc.first_child(head).unwrap();
        assert_eq!(doc.tag_name(style), Some("style"));
        assert_eq!(doc.children(style).len(), 1);
        match doc.kind(doc.children(style)[0]) {
            NodeKind::Text(s) => assert_eq!(s, DEMO_STYLE),
            other => panic!("expected text, got {other:?}"),
        }
        assert_eq!(doc.next_sibling(style), None);
        assert_eq!(doc.children(html).len(), 2);
    }

    // Every sequence of four of these, so that each insertion mode meets
    // each kind of token, cut off at each place. It must not panic.
    #[test]
    fn broken_input_no_panic() {
        const PIECES: [&str; 20] = [
            "<!DOCTYPE html>",
            "<html>",
            "</html>",
            "<head>",
            "</head>",
            "<body>",
            "</body>",
            "<title>",
            "</title>",
            "<script>",
            "</script>",
            "<bgsound>",
            "<p a='&amp",
            "</p>",
            "<li/",
            "<!--",
            "<!d\u{e9}",
            "&#x1F600;",
            "</ \u{ac00}>",
            " x",
        ];
        for a in PIECES {
            for b in PIECES {
                for c in PIECES {
                    for d in PIECES {
                        let doc = parse(&format!("{a}{b}{c}{d}"));
                        assert!(doc.len() > 3);
                    }
                }
            }
        }
    }

    /// The document has this body and an empty head.
    fn assert_body(html: &str, body: &str) {
        assert_eq!(
            shape(html),
            format!("(document\n  (element html\n    (element head)\n    {body}))"),
            "{html}"
        );
    }

    #[test]
    fn nested_list_keeps_inner_items_inside_inner_list() {
        assert_body(
            "<ul><li>a<ul><li>b</ul><li>c</ul>",
            "(element body
      (element ul
        (element li
          \"a\"
          (element ul
            (element li
              \"b\")))
        (element li
          \"c\")))",
        );
    }

    #[test]
    fn nested_dl_keeps_inner_items_inside_inner_dl() {
        assert_body(
            "<dl><dt>a<dd>b<dl><dt>c<dd>d</dl><dt>e</dl>",
            "(element body
      (element dl
        (element dt
          \"a\")
        (element dd
          \"b\"
          (element dl
            (element dt
              \"c\")
            (element dd
              \"d\")))
        (element dt
          \"e\")))",
        );
    }

    #[test]
    fn what_a_new_list_item_closes() {
        // address, div, p and what is not special: the item around them closes.
        for tag in ["address", "div", "p", "span"] {
            assert_body(
                &format!("<li><{tag}><li>"),
                &format!(
                    "(element body\n      (element li\n        (element {tag}))\n      (element li))"
                ),
            );
        }
        // Other special elements hide it.
        for tag in ["section", "blockquote", "object", "button"] {
            assert_body(
                &format!("<li><{tag}><li>"),
                &format!(
                    "(element body\n      (element li\n        (element {tag}\n          (element li))))"
                ),
            );
        }
        // A paragraph before the first item ends, unless a button is between.
        assert_body(
            "<p><li>",
            "(element body\n      (element p)\n      (element li))",
        );
        assert_body(
            "<p><button><dd>",
            "(element body\n      (element p\n        (element button\n          (element dd))))",
        );
    }

    #[test]
    fn a_list_in_a_paragraph_ends_it_and_keeps_its_items() {
        assert_body(
            "<p>Pick:<menu><li>A<li>B</menu>z",
            "(element body
      (element p
        \"Pick:\")
      (element menu
        (element li
          \"A\")
        (element li
          \"B\"))
      \"z\")",
        );
    }

    #[test]
    fn what_closes_a_paragraph() {
        // HTML 13.2.6.4.7, every start tag that says "close a p element" but `table`.
        for tag in [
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
            "ul",
            "xmp",
        ] {
            assert_body(
                &format!("<p><{tag}>"),
                &format!("(element body\n      (element p)\n      (element {tag}))"),
            );
        }
        for tag in ["span", "button", "select", "svg", "img", "optgroup"] {
            assert_body(
                &format!("<p><{tag}>"),
                &format!("(element body\n      (element p\n        (element {tag})))"),
            );
        }
    }

    #[test]
    fn whether_a_tag_is_in_svg() {
        // There `<style/>` has no content, and `<i/>` is no sibling of what follows it.
        for (before, in_svg) in [
            ("<svg>", true),
            ("<SVG><g>", true),
            ("<svg><svg></svg>", true),
            ("<svg><svg/>", true),
            ("<svg><svg></svg></svg>", false),
            ("<svg/>", false),
            ("</svg>", false),
            ("<svg></svg></svg><svg>", true),
            // An HTML tag ends it, and the outer ones too.
            ("<svg><p>", false),
            ("<svg><g><svg><div></div>", false),
            ("<svg></p>", false),
            ("<svg></br>", false),
            ("<svg><font>", true),
            ("<svg><font color=red>", false),
            ("<svg><font x face=a>", false),
            ("<svg><font size=1>", false),
            ("<div><svg></div>", false),
            ("<svg></div>", true),
            // HTML inside of SVG, and SVG in that.
            ("<svg><foreignObject>", false),
            ("<svg><desc>", false),
            ("<svg><title></title>", true),
            ("<svg><title/>", true),
            ("<svg><foreignObject><p></p>", false),
            ("<svg><foreignObject></foreignObject>", true),
            ("<svg><foreignObject><p><svg>", true),
        ] {
            let doc = parse(&format!("{before}<style/><q>"));
            let has_q = doc.serialize(doc.root()).contains("(element q");
            assert_eq!(has_q, in_svg, "{before}");
        }
    }

    #[test]
    fn title_in_svg_holds_html() {
        // In SVG it is read like any element, so `</svg>` ends it too.
        assert_body(
            "<svg><title>a<i>b</i>&lt;<style><g></style></title><g/></svg>c<svg><title>d</svg>e",
            "(element body
      (element svg
        (element title
          \"a\"
          (element i
            \"b\")
          \"<\"
          (element style
            \"<g>\"))
        (element g))
      \"c\"
      (element svg
        (element title
          \"d\"))
      \"e\")",
        );
    }

    #[test]
    fn style_in_svg_is_no_raw_text() {
        assert_body(
            "<svg><style>a&gt;b<g/><![CDATA[<c>&gt;]]]><![CDATA[]]>d</style><style>e</svg>f<![CDATA[g]]>",
            "(element body
      (element svg
        (element style
          \"a>b\"
          (element g)
          \"<c>&gt;]d\")
        (element style
          \"e\"))
      \"f\"
      (comment \"[CDATA[g]]\"))",
        );
        assert_body(
            "<svg><![CDATA[a</svg>",
            "(element body\n      (element svg\n        \"a</svg>\"))",
        );
        // Many of them must not recurse.
        let html = format!("<svg>{}x", "<![CDATA[]]></>".repeat(200_000));
        assert_body(&html, "(element body\n      (element svg\n        \"x\"))");
    }

    #[test]
    fn cdata_is_text_in_elements_of_svg_only() {
        for tag in ["desc", "title", "foreignobject", "g"] {
            assert_body(
                &format!("<svg><{tag}>a<![CDATA[<b>]]>c"),
                &format!(
                    "(element body\n      (element svg\n        (element {tag}\n          \"a<b>c\")))"
                ),
            );
        }
        // `desc` is an HTML element inside of `foreignObject` and outside of SVG.
        for before in [
            "",
            "<desc>",
            "<svg></svg>",
            "<svg><desc><q>",
            "<svg><foreignObject><desc>",
        ] {
            let tree = shape(&format!("{before}<![CDATA[x]]>"));
            assert!(tree.contains("(comment \"[CDATA[x]]\")"), "{tree}");
        }
        assert!(shape("<svg><desc><q></q><![CDATA[x]]>").contains("\n          \"x\""));
    }

    #[test]
    fn a_button_hides_a_paragraph_but_no_ruby() {
        assert_body(
            "<p><button><div>",
            "(element body\n      (element p\n        (element button\n          (element div))))",
        );
        assert_body(
            "<ruby><button><rp>(<rt>x",
            "(element body
      (element ruby
        (element button
          (element rp
            \"(\")
          (element rt
            \"x\"))))",
        );
    }

    /// The body as tags, with `</>` for each end.
    fn brief(html: &str) -> String {
        let whole = whole(html);
        let body = whole.split_once("<body>").map_or("", |(_, body)| body);
        body.strip_suffix("</></>").unwrap_or(body).to_string()
    }

    fn whole(html: &str) -> String {
        fn go(doc: &Document, id: NodeId, out: &mut String) {
            match doc.kind(id) {
                NodeKind::Text(t) => out.push_str(t),
                NodeKind::Element(e) => {
                    out.push_str(&format!("<{}", e.name));
                    for a in &e.attrs {
                        out.push_str(&format!(" {}={}", a.name, a.value));
                    }
                    out.push('>');
                    for c in doc.children(id) {
                        go(doc, c, out);
                    }
                    out.push_str("</>");
                }
                _ => {}
            }
        }
        let doc = parse(html);
        let mut out = String::new();
        for c in doc.children(doc.root()) {
            go(&doc, c, &mut out);
        }
        out
    }

    // All as in Chrome 159.
    #[test]
    fn misnested_formatting() {
        for (html, want) in [
            // The end tag ends it before the block, and in the block.
            ("<b><p>x</b>y</p>z", "<b></><p><b>x</>y</>z"),
            ("<b>1<p>2</b>3</p>", "<b>1</><p><b>2</>3</>"),
            ("<p>1<b>2<i>3</b>4</i>5", "<p>1<b>2<i>3</></><i>4</>5</>"),
            (
                "<b><i><p>x</b>y</i>z",
                "<b><i></></><i></><p><i><b>x</>y</>z</>",
            ),
            ("<b><span><p>x</b>y", "<b><span></></><p><b>x</>y</>"),
            (
                "<b><u><i><s><em><p>x</b>y",
                "<b><u><i><s><em></></></></></><i><s><em><p><b>x</>y</></></></>",
            ),
            (
                "<b><div><div>x</b>y",
                "<b></><div><b></><div><b>x</>y</></>",
            ),
            (
                "<b><ul><li>x</li></b><li>y</ul>",
                "<b></><ul><b><li>x</></><li>y</></>",
            ),
            // A block that ends before it does not end it.
            (
                "<p><b>x</p>y<p>z</b>w",
                "<p><b>x</></><b>y</><p><b>z</>w</>",
            ),
            (
                "<p><b><font size=1>x<p>y",
                "<p><b><font size=1>x</></></><p><b><font size=1>y</></></>",
            ),
            (
                "<div><b>x</div><br>y<div>z",
                "<div><b>x</></><b><br></>y<div>z</></>",
            ),
            // Of more than three that are alike, three go on. The order of attributes is no difference.
            (
                "<p><b><b><b><b>x<p>y",
                "<p><b><b><b><b>x</></></></></><p><b><b><b>y</></></></>",
            ),
            (
                "<p><b c=1 d=1><b d=1 c=1><b c=1 d=1><b c=1 d=1><b>x<p>y",
                "<p><b c=1 d=1><b d=1 c=1><b c=1 d=1><b c=1 d=1><b>x</></></></></></>\
                 <p><b d=1 c=1><b c=1 d=1><b c=1 d=1><b>y</></></></></>",
            ),
            // One of these ends the one before.
            ("<a>x<a>y", "<a>x</><a>y</>"),
            ("<a>x<div>y<a>z", "<a>x</><div><a>y</><a>z</></>"),
            ("<p><a>x<p><a>y", "<p><a>x</></><p><a>y</></>"),
            ("<nobr>x<nobr>y", "<nobr>x</><nobr>y</>"),
            // Nothing to end, or a block between.
            ("x</b>y", "xy"),
            ("<div><b>x</b></b>y", "<div><b>x</>y</>"),
            ("<b>x<object></b>y</object>z", "<b>x<object>y</>z</>"),
            (
                "<b><table><td>x</b>y<i>z</table>w",
                "<b><table><tbody><tr><td>xy<i>z</></></></></>w</>",
            ),
            ("<b>x<marquee></b>y</marquee>z", "<b>x<marquee>y</>z</>"),
            (
                "<p><b>x</p><table><td><i>y</table>z",
                "<p><b>x</></><table><tbody><tr><td><i>y</></></></></><b>z</>",
            ),
            // Out of scope.
            ("<b><svg><desc></b>x", "<b><svg><desc>x</></></>"),
            // The new link is in the table, but what follows the table is in neither.
            (
                "<a>1<table><td><a>2</table>3",
                "<a>1<table><tbody><tr><td><a>2</></></></></>3</>",
            ),
            ("<a>1<table><a>2</a></table>3", "<a>1<a>2</><table></></>3"),
            // Which tags open it again.
            ("<p><b>x</p></br>y", "<p><b>x</></><b><br></>y</>"),
            ("<p><b>x</p><rt>y", "<p><b>x</></><rt><b>y</></>"),
            ("<p><b>x</p><source>y", "<p><b>x</></><source></><b>y</>"),
            ("<p><b>x</p><img>y", "<p><b>x</></><b><img></>y</>"),
            // Raw text is not formatted, but what follows it is.
            (
                "<p><b>x</p><style>y</style>z",
                "<p><b>x</></><style>y</><b>z</>",
            ),
            (
                "<p><b>x</p><textarea>y</textarea>z",
                "<p><b>x</></><textarea>y</><b>z</>",
            ),
            (
                "<svg><title><p><b>x</p>y",
                "<svg><title><p><b>x</></><b>y</></></>",
            ),
            ("<marquee><b>x</marquee>y", "<marquee><b>x</></>y"),
            (
                "<p><b>x</p><svg><title>y",
                "<p><b>x</></><b><svg><title>y</></></>",
            ),
            // Eight blocks at most, and the copy keeps its place after the other one.
            (
                "<section><b><div><div><div><div><div><div><div><div><div><i>x</b>y</div></div></\
                 div></div></div></div></div></div></div></section>z",
                "<section><b></><div><b></><div><b></><div><b></><div><b></><div><b></><div><b></\
                 ><div><b></><div><b><div><i>xy</></></></></></></></></></></></><b><i>z</></>",
            ),
            // SVG has its own elements of these names.
            ("<a><svg><a>x</a>y</a>z", "<a><svg><a>x</>y</></>z"),
            ("<p><b><svg></p>x", "<p><b><svg></></></><b>x</>"),
            ("<b><svg><button></b>x", "<b><svg><button></></></>x"),
        ] {
            assert_eq!(brief(html), want, "{html}");
        }
    }

    // The trees of the following are those of Chrome 159. Comments are left out.
    #[test]
    fn tables() {
        for (html, want) in [
            (
                "<table><td>a<td>b<tr><th>c</table>d",
                "<table><tbody><tr><td>a</><td>b</></><tr><th>c</></></></>d",
            ),
            (
                "<table><tr><td>a</td></tr><tr><td>b</table>",
                "<table><tbody><tr><td>a</></><tr><td>b</></></></>",
            ),
            (
                "<table><thead><td>a<tbody><td>b<tfoot><tr><td>c</table>",
                "<table><thead><tr><td>a</></></><tbody><tr><td>b</></></><tfoot><tr><td>c</></></></>",
            ),
            (
                "<table><caption>a<p>b<tr><td>c</table>",
                "<table><caption>a<p>b</></><tbody><tr><td>c</></></></>",
            ),
            (
                "<table><caption>a</caption><caption>b</table>c",
                "<table><caption>a</><caption>b</></>c",
            ),
            (
                "<table><colgroup><col><col><tr><td>a",
                "<table><colgroup><col></><col></></><tbody><tr><td>a</></></></>",
            ),
            (
                "<table><col>a<col><colgroup></colgroup> <td>b",
                "a<table><colgroup><col></></><colgroup><col></></><colgroup></> <tbody><tr><td>b</></></></>",
            ),
            (
                "<table> <tr> <td> a </td> </tr> </table>",
                "<table> <tbody><tr> <td> a </> </> </></>",
            ),
            (
                "<table><td><table><td>a</table>b</table>c",
                "<table><tbody><tr><td><table><tbody><tr><td>a</></></></>b</></></></>c",
            ),
            (
                "<table><td>a<table>b<tr><td>c",
                "<table><tbody><tr><td>ab<table><tbody><tr><td>c</></></></></></></></>",
            ),
            (
                "<table><tr><td>a<table><table><td>b",
                "<table><tbody><tr><td>a<table></><table><tbody><tr><td>b</></></></></></></></>",
            ),
            (
                "<table><td><p>a</td></p>b",
                "<p></>b<table><tbody><tr><td><p>a</></></></></>",
            ),
            (
                "<table><td>a</tr>b<td>c</tbody>d</table>",
                "bd<table><tbody><tr><td>a</></><tr><td>c</></></></>",
            ),
            (
                "<table><td><div>a</table>b",
                "<table><tbody><tr><td><div>a</></></></></>b",
            ),
            (
                "<table><td><b>a<td>b</table>c",
                "<table><tbody><tr><td><b>a</></><td>b</></></></>c",
            ),
            (
                "<table></td></tr></tbody></caption><td>a</caption></col>b</body>c",
                "<table><tbody><tr><td>abc</></></></>",
            ),
            (
                "<table><tbody></tfoot><tr></thead><td>a</tfoot>b",
                "<table><tbody><tr><td>ab</></></></>",
            ),
            (
                "<div><table><td></div>a",
                "<div><table><tbody><tr><td>a</></></></></>",
            ),
            (
                "<table><style>a</style><script>b</script><td>c",
                "<table><style>a</><script>b</><tbody><tr><td>c</></></></>",
            ),
            ("<td>a<tr>b<tbody>c</table>d<col><caption>e", "abcde"),
        ] {
            assert_eq!(brief(html), want, "{html}");
        }
    }

    #[test]
    fn what_is_no_part_of_a_table_goes_before_it() {
        for (html, want) in [
            (
                "<table>a<td>b</table>c",
                "a<table><tbody><tr><td>b</></></></>c",
            ),
            ("<table><tr>a<td>b", "a<table><tbody><tr><td>b</></></></>"),
            (
                "<table><div>a<td>b",
                "<div>a</><table><tbody><tr><td>b</></></></>",
            ),
            (
                "<table><tr><div>a</div>b</tr>c<td>d",
                "<div>a</>bc<table><tbody><tr></><tr><td>d</></></></>",
            ),
            (
                "<table>a b <b>c</b> d<tr> <td>e",
                "a b <b>c</> d<table><tbody><tr> <td>e</></></></>",
            ),
            (
                "<b><table>a</b>b<td>c</table>d",
                "<b>ab<table><tbody><tr><td>c</></></></>d</>",
            ),
            (
                "<table><b><td>a</b>b</table>c",
                "<b></><table><tbody><tr><td>ab</></></></><b>c</>",
            ),
            (
                "<table><a>a<td>b<a>c</table>d",
                "<a>a</><table><tbody><tr><td>b<a>c</></></></></><a>d</>",
            ),
            (
                "<table><p>a<td>b</table>c",
                "<p>a</><table><tbody><tr><td>b</></></></>c",
            ),
            (
                "<table></p><td>a",
                "<p></><table><tbody><tr><td>a</></></></>",
            ),
            (
                "<table><b><div>a</b>b<td>c",
                "<b></><div><b>a</>b</><table><tbody><tr><td>c</></></></>",
            ),
            (
                "<p><b>a</p><table>b<td>c",
                "<p><b>a</></><b>b</><table><tbody><tr><td>c</></></></>",
            ),
            (
                "<table><select><option>a<td>b",
                "<select><option>a</></><table><tbody><tr><td>b</></></></>",
            ),
            (
                "<table><input type=hidden><input type=HIDDEN><input><td>a",
                "<input></><table><input type=hidden></><input type=HIDDEN></><tbody><tr><td>a</></></></>",
            ),
            (
                "<table><form><td><input></form></table>a",
                "<table><form></><tbody><tr><td><input></></></></></>a",
            ),
            (
                "<table><br><hr><img><td>a",
                "<br></><hr></><img></><table><tbody><tr><td>a</></></></>",
            ),
            (
                "<table><svg><td>a</svg><td>b",
                "<svg><td>a</></><table><tbody><tr><td>b</></></></>",
            ),
            (
                "<table><td>a<svg><caption>b<desc>c<td>d",
                "<table><tbody><tr><td>a<svg><caption>b<desc>c</></></></><td>d</></></></>",
            ),
            ("<table><svg><tr>a", "<svg><tr>a</></><table></>"),
            (
                "<table><td><desc><svg></table>a</td>b",
                "<table><tbody><tr><td><desc><svg></></></></></></>ab",
            ),
            (
                "<table><caption>a</td></body>b<td>c",
                "<table><caption>ab</><tbody><tr><td>c</></></></>",
            ),
            (
                "<table><!--c-->a<!--d--><td>b",
                "a<table><tbody><tr><td>b</></></></>",
            ),
            (
                "<table><tr>a\0<td>b",
                "a<table><tbody><tr><td>b</></></></>",
            ),
            (
                "<table><ruby>a<rt>b<td>c",
                "<ruby>a<rt>b</></><table><tbody><tr><td>c</></></></>",
            ),
            (
                "<ul><li><table><li>a<td>b</table>c",
                "<ul><li><li>a</><table><tbody><tr><td>b</></></></>c</></>",
            ),
            (
                "<h1><table><h2>a<td>b</table>c",
                "<h1><h2>a</><table><tbody><tr><td>b</></></></>c</>",
            ),
        ] {
            assert_eq!(brief(html), want, "{html}");
        }
    }

    #[test]
    fn forms_headings_and_blocks() {
        for (html, want) in [
            (
                "<select><option>a<option>b<optgroup><option>c<optgroup>d</select>e",
                "<select><option>a</><option>b</><optgroup><option>c</></><optgroup>d</></>e",
            ),
            ("<select>a<select>b", "<select>a</>b"),
            (
                "<select><option>a<input>b",
                "<select><option>a</></><input></>b",
            ),
            ("<select><option>a<hr>b", "<select><option>a</><hr></>b</>"),
            (
                "<option>a<optgroup>b<option>c",
                "<option>a</><optgroup>b<option>c</></>",
            ),
            ("<button>a<button>b", "<button>a</><button>b</>"),
            (
                "<button>a<b>b<button>c",
                "<button>a<b>b</></><b><button>c</></>",
            ),
            ("<form>a<form>b</form>c</form>d", "<form>ab</>cd"),
            ("<form><div>a</form>b</div>c", "<form><div>ab</></>c"),
            ("<form>a</form><form>b", "<form>a</><form>b</>"),
            (
                "<table><td><form>a</table>b<form>c",
                "<table><tbody><tr><td><form>a</></></></></>bc",
            ),
            ("<h1>a<h2>b</h1>c", "<h1>a</><h2>b</>c"),
            ("<h1><b>a<h2>b", "<h1><b>a<h2>b</></></>"),
            ("<h1>a</h2>b", "<h1>a</>b"),
            ("<ul><li>a<ul></li>b", "<ul><li>a<ul>b</></></>"),
            ("<div><span>a</div>b", "<div><span>a</></>b"),
            ("<span><div>a</span>b", "<span><div>ab</></>"),
            ("<div><button></div>a</button>b", "<div><button></></>ab"),
            ("<object></body>a", "<object>a</>"),
            ("<image>", "<img></>"),
            ("<li>a</li></li>b", "<li>a</>b"),
        ] {
            assert_eq!(brief(html), want, "{html}");
        }
    }

    #[test]
    fn newline_after_pre() {
        for (html, want) in [
            ("<pre>\na</pre>", "<pre>a</>"),
            ("<pre>\n\na</pre>", "<pre>\na</>"),
            ("<pre>\r\n\r\na\rb</pre>", "<pre>\na\nb</>"),
            ("<pre> \na</pre>", "<pre> \na</>"),
            ("<pre></pre>\na", "<pre></>\na"),
            ("<pre><b>\na", "<pre><b>\na</></>"),
            ("<pre>&#10;a", "<pre>a</>"),
            ("<textarea>\na</textarea>", "<textarea>a</>"),
            ("<listing>\na", "<listing>a</>"),
            ("<div>\na", "<div>\na</>"),
            ("<pre><!--c-->\na", "<pre>\na</>"),
            (
                "<table><td><pre>\na",
                "<table><tbody><tr><td><pre>a</></></></></>",
            ),
        ] {
            assert_eq!(brief(html), want, "{html}");
        }
    }

    #[test]
    fn templates() {
        for (html, want) in [
            (
                "<template><td>a</td></template>b",
                "<html><head><template><td>a</></></><body>b</></>",
            ),
            (
                "<template><p>a</template><title>b</title><body c=d>e",
                "<html><head><template><p>a</></><title>b</></><body c=d>e</></>",
            ),
            (
                "<head></head><template>a</template><link>b",
                "<html><head><template>a</><link></></><body>b</></>",
            ),
            (
                "<template><body a=b></template><body c=d>",
                "<html><head><template></></><body c=d></></>",
            ),
            (
                "a<template><tr><td>b</template>c",
                "<html><head></><body>a<template><tr><td>b</></></>c</></>",
            ),
            (
                "<table><template><tr></template><td>a",
                "<html><head></><body><table><template><tr></></><tbody><tr><td>a</></></></></></>",
            ),
            (
                "<table><td><template></table>a</template>b",
                "<html><head></><body><table><tbody><tr><td><template>a</>b</></></></></></>",
            ),
            (
                "<table><td>a<template><tr>b</template>c",
                "<html><head></><body><table><tbody><tr><td>a<template><tr></>b</>c</></></></></></>",
            ),
            ("<template>a", "<html><head><template>a</></><body></></>"),
        ] {
            assert_eq!(whole(html), want, "{html}");
        }
    }

    #[test]
    fn a_table_in_a_paragraph() {
        let strict = "<!DOCTYPE html PUBLIC '-//W3C//DTD HTML 4.01 Transitional//EN' 'http://www.w3.org/TR/html4/loose.dtd'>";
        for (doctype, ends) in [
            ("", false),
            ("<!DOCTYPE html>", true),
            ("<!doctype HTML SYSTEM 'about:legacy-compat'>", true),
            (strict, true),
            ("<!DOCTYPE html PUBLIC \"-//W3C//DTD HTML 4.01//EN\">", true),
            (
                "<!DOCTYPE html PUBLIC '-//W3C//DTD HTML 4.01 Transitional//EN'>",
                false,
            ),
            ("<!DOCTYPE HTML PUBLIC '-//IETF//DTD HTML//EN'>", false),
            (
                "<!DOCTYPE html PUBLIC '-//w3c//dtd html 3.2 final//en' 'x'>",
                false,
            ),
            ("<!DOCTYPE html PUBLIC '-//W3C//DTD HTML 4.0//EN'>", true),
            (
                "<!DOCTYPE html SYSTEM 'http://www.ibm.com/data/dtd/v11/ibmxhtml1-transitional.dtd'>",
                false,
            ),
            ("<!DOCTYPE html PUBLIC>", false),
            ("<!DOCTYPE html PUBLIC 'x' y>", false),
            ("<!DOCTYPE html x>", false),
            ("<!DOCTYPE svg>", false),
            ("<!--c--><p><!DOCTYPE html>", false),
        ] {
            let tree = shape(&format!("{doctype}<p>a<table>"));
            assert_eq!(
                !tree.contains("\"a\"\n        (element table"),
                ends,
                "{doctype}"
            );
        }
    }

    // As in Chrome 159, by the height of a line with an inline box that is lower.
    #[test]
    fn the_mode_of_a_doctype() {
        for (doctype, want) in [
            ("html", Mode::Standards),
            ("html SYSTEM 'about:legacy-compat'", Mode::Standards),
            (
                "html PUBLIC '-//W3C//DTD HTML 4.01//EN' 'x'",
                Mode::Standards,
            ),
            (
                "html PUBLIC '-//W3C//DTD XHTML 1.0 Strict//EN' 'x'",
                Mode::Standards,
            ),
            (
                "html PUBLIC '-//W3C//DTD XHTML 1.0 Transitional//EN' 'x'",
                Mode::Limited,
            ),
            (
                "html PUBLIC '-//W3C//DTD XHTML 1.0 Transitional//EN'",
                Mode::Limited,
            ),
            (
                "html PUBLIC '-//W3C//DTD XHTML 1.0 Frameset//EN' ''",
                Mode::Limited,
            ),
            (
                "html PUBLIC '-//W3C//DTD HTML 4.01 Transitional//EN' 'x'",
                Mode::Limited,
            ),
            (
                "html PUBLIC '-//W3C//DTD HTML 4.01 Frameset//EN' 'x'",
                Mode::Limited,
            ),
            (
                "html PUBLIC '-//W3C//DTD HTML 4.01 Transitional//EN' ''",
                Mode::Quirks,
            ),
            (
                "html PUBLIC '-//W3C//DTD HTML 4.01 Transitional//EN'",
                Mode::Quirks,
            ),
            (
                "html PUBLIC '-//W3C//DTD HTML 4.0 Transitional//EN' 'x'",
                Mode::Quirks,
            ),
        ] {
            assert_eq!(
                parse(&format!("<!DOCTYPE {doctype}>x")).mode,
                want,
                "{doctype}"
            );
        }
        assert_eq!(parse("x").mode, Mode::Quirks);
        assert_eq!(parse("").mode, Mode::Quirks);
        assert_eq!(parse("x<!DOCTYPE html>").mode, Mode::Quirks);
    }

    // As in Chrome 159 too.
    #[test]
    fn more_ends_in_tables() {
        for (html, want) in [
            // What is open right in the table closes before a new part.
            (
                "<table><div><tbody>a<td>b",
                "<div></>a<table><tbody><tr><td>b</></></></>",
            ),
            ("<table><div><caption>a", "<div></><table><caption>a</></>"),
            (
                "<table><div><td>a",
                "<div></><table><tbody><tr><td>a</></></></>",
            ),
            (
                "<table><tr><div><td>a",
                "<div></><table><tbody><tr><td>a</></></></>",
            ),
            (
                "<table><tbody><div><tr><td>a",
                "<div></><table><tbody><tr><td>a</></></></>",
            ),
            // A second form, in and right in a table.
            (
                "<form>a<table><form><td>b<form>c</form>d",
                "<form>a<table><tbody><tr><td>bcd</></></></></>",
            ),
            (
                "<table><form id=a><form id=b><td>c",
                "<table><form id=a></><tbody><tr><td>c</></></></>",
            ),
            // End tags that a cell ignores.
            (
                "<table><td><b>a</body>b</caption>c</html>d</colgroup>e",
                "<table><tbody><tr><td><b>abcde</></></></></>",
            ),
            (
                "<table><caption><table><td>a</caption>b",
                "<table><caption><table><tbody><tr><td>ab</></></></></></>",
            ),
            (
                "<dl><dt>a<dt>b<dd>c<dt>d",
                "<dl><dt>a</><dt>b</><dd>c</><dt>d</></>",
            ),
            ("<dl><dt><div>a<dd>b", "<dl><dt><div>a</></><dd>b</></>"),
        ] {
            assert_eq!(brief(html), want, "{html}");
        }
    }

    /// The limit closes elements while text and formatting move before a table.
    #[test]
    fn tables_at_the_depth_limit() {
        for depth in MAX_DEPTH - 14..=MAX_DEPTH + 2 {
            for end in [
                "<a><table><thead>x<thead></head>",
                "<b><i><table><tr>x<tr></table>y<td>",
                "<b><i></p><table><td>x<p><b><i></b><td>y</tbody>z<caption>",
                "<table><td><b><i></td>x<td>y<table>z<col>w</table></table><tr>",
                "<b><p><svg><desc><table>x</b>y<tr><td>",
            ] {
                let doc = parse(&format!("{}{end}", "<div>".repeat(depth)));
                assert!(
                    depth_and_count(&doc, doc.root()).0 <= MAX_DEPTH,
                    "{depth} {end}"
                );
            }
        }
    }

    #[test]
    fn an_object_hides_the_end_of_the_body() {
        let tree = shape("<object></body><!--c-->");
        assert!(tree.contains("(element object\n        (comment"), "{tree}");
    }

    #[test]
    fn open_parts_without_end() {
        for unit in [
            "<td>x", "<tr>", "<table>", "<b>x</b>", "x<br>", "<form>", "<col>a",
        ] {
            let doc = parse(&format!("<table>{}", unit.repeat(100_000)));
            assert!(depth_and_count(&doc, doc.root()).0 < 10, "{unit}");
        }
    }

    /// Long pseudorandom pages. None may be deeper than the limit, whatever moves in them.
    #[test]
    fn tables_and_formatting_stay_within_max_depth() {
        let pieces = [
            "<table>",
            "<table><td>",
            "<td>",
            "<tr>",
            "</table>",
            "<caption>",
            "<a>",
            "<b>",
            "<i>",
            "</b>",
            "</i>",
            "<div>",
            "<p>",
            "<form>",
            "</form>",
            "<svg>",
            "<desc>",
            "<template>",
            "<select>",
            "<li>",
            "<ul>",
            "x",
            "<object>",
            "<col>",
            "<thead>",
            "</head>",
            "</td>",
        ];
        let mut state = 7u32;
        for _ in 0..12 {
            let mut html = String::new();
            for _ in 0..4_000 {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                html.push_str(pieces[(state >> 16) as usize % pieces.len()]);
            }
            let doc = parse(&html);
            assert!(depth_and_count(&doc, doc.root()).0 <= MAX_DEPTH);
        }
        // Short ones that begin just below the limit.
        for i in 0..200 {
            let mut html = "<div>".repeat(MAX_DEPTH - 12 + i % 14);
            for _ in 0..12 {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                html.push_str(pieces[(state >> 16) as usize % pieces.len()]);
            }
            let doc = parse(&html);
            assert!(depth_and_count(&doc, doc.root()).0 <= MAX_DEPTH, "{html}");
        }
    }

    #[test]
    fn copies_of_formatting_are_limited() {
        // 500 elements for each of 20,000 paragraphs, and one attribute of 100 KB for each.
        let many: String = (0..500).map(|i| format!("<b i{i}>")).collect();
        let long = format!("<b x={}>", "y".repeat(100_000));
        for open in [many, long] {
            let html = format!("<p>{open}{}", "<p>x".repeat(20_000));
            let doc = parse(&html);
            let mut size = 0;
            for i in 0..doc.len() {
                if let NodeKind::Element(e) = doc.kind(NodeId::from_index(i)) {
                    size += 128
                        + e.attrs
                            .iter()
                            .map(|a| a.name.len() + a.value.len())
                            .sum::<usize>();
                }
            }
            assert!(
                size < 40 * html.len() + (1 << 20),
                "{size} of {}",
                html.len()
            );
            assert!(depth_and_count(&doc, doc.root()).0 <= MAX_DEPTH);
        }
    }

    #[test]
    fn raw_text_elements_keep_their_text() {
        for tag in [
            "style", "script", "title", "textarea", "iframe", "noembed", "noframes",
        ] {
            let html = format!("<p><b>x</p><{tag}>t</{tag}>");
            assert_eq!(brief(&html), format!("<p><b>x</></><{tag}>t</>"));
        }
    }

    #[test]
    fn the_list_of_formatting_is_limited() {
        let open: String = (0..600).map(|i| format!("<b i{i}>")).collect();
        let doc = parse(&format!("<p>{open}</p>x"));
        // <html>, <head>, <body>, <p>, 600 and the copies of the last 512.
        assert_eq!(depth_and_count(&doc, doc.root()).1, 4 + 600 + 512);
    }

    // Comparing copies of the attributes took 6 s.
    #[test]
    fn many_formatting_elements_with_attributes() {
        let html: String = (0..50_000).map(|i| format!("<font z={i} y>")).collect();
        assert_eq!(parse(&html).len(), 50_004);
    }

    #[test]
    fn links_in_tables_stay_within_max_depth() {
        for unit in [
            "<a><table><td>",
            "<a><table><td><p>",
            "<a><b><table><td>",
            "<a><table><td></a><i><p>x",
            "<table><td>",
            "<table><caption><b>",
            "<table><div><td><form><table><td></form>",
            "<form><div></form>",
        ] {
            let doc = parse(&unit.repeat(1_000));
            let depth = depth_and_count(&doc, doc.root()).0;
            assert!((500..=MAX_DEPTH).contains(&depth), "{unit}: {depth}");
        }
    }

    #[test]
    fn adoption_stays_within_max_depth() {
        let open: String = (0..600).map(|i| format!("<b><i a{i}><div>x")).collect();
        for close in ["</b>", "</i>", "</b></i>", "</b><i><p>", "</div></b>"] {
            let doc = parse(&format!("{open}{}", close.repeat(700)));
            assert!(depth_and_count(&doc, doc.root()).0 <= MAX_DEPTH, "{close}");
        }
    }

    #[test]
    fn nul_in_text() {
        assert_body(
            "a\0b<p>\0</p>",
            "(element body\n      \"ab\"\n      (element p))",
        );
        assert_body("\0", "(element body)");
        assert_body(
            "<svg>a\0<![CDATA[\0]]><desc>b\0<p>\0",
            "(element body
      (element svg
        \"a\u{fffd}\u{fffd}\"
        (element desc
          \"b\"
          (element p))))",
        );
    }

    #[test]
    fn every_tag_that_ends_svg() {
        // HTML 13.2.6.5, all but `font`.
        for tag in [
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
        ] {
            let tree = shape(&format!("<svg><{tag}><q>"));
            assert!(tree.contains("(element svg)"), "{tag}: {tree}");
        }
        for tag in ["a", "image", "link", "q", "style", "title", "vars"] {
            let tree = shape(&format!("<svg><{tag}/></svg>"));
            assert!(
                tree.contains(&format!("(element svg\n        (element {tag}))")),
                "{tag}: {tree}"
            );
        }
    }

    #[test]
    fn ruby_without_end_tags() {
        assert_body(
            "<p>a<ruby>K<rp>(<rt>kan<rp>)</ruby>b",
            "(element body
      (element p
        \"a\"
        (element ruby
          \"K\"
          (element rp
            \"(\")
          (element rt
            \"kan\")
          (element rp
            \")\"))
        \"b\"))",
        );
        // An <rtc> holds <rt> and <rp>, and ends at the next <rb> or <rtc>.
        assert_body(
            "<ruby><rb>a<rb>b<rtc><rt>c<p><rt>d<rtc>e<rb>f",
            "(element body
      (element ruby
        (element rb
          \"a\")
        (element rb
          \"b\")
        (element rtc
          (element rt
            \"c\"
            (element p))
          (element rt
            \"d\"))
        (element rtc
          \"e\")
        (element rb
          \"f\")))",
        );
        // What needs an end tag keeps the <rp> open, and so does a ruby that is out of scope.
        assert_body(
            "<ruby><rp><b><rt>",
            "(element body
      (element ruby
        (element rp
          (element b
            (element rt)))))",
        );
        for outside in ["", "<ruby><select>", "<ruby><table><td>"] {
            let tree = shape(&format!("{outside}<rt><rp>"));
            let rt = tree.split("(element rt\n").nth(1).unwrap();
            assert!(rt.trim_start().starts_with("(element rp)"), "{tree}");
        }
    }

    #[test]
    fn noframes_in_the_head() {
        assert_eq!(
            shape("<noframes><body></noframes><title>t</title>x"),
            "(document\n  (element html\n    (element head\n      (element noframes\n        \"<body>\")\n      (element title\n        \"t\"))\n    (element body\n      \"x\")))"
        );
    }

    #[test]
    fn html_tags_end_svg() {
        assert_body(
            "<p>a<svg><g><rect/><path/>b<div>c</div>d",
            "(element body
      (element p
        \"a\"
        (element svg
          (element g
            (element rect)
            (element path)
            \"b\")))
      (element div
        \"c\")
      \"d\")",
        );
        assert_body(
            "<svg/>a<svg><link>b</link><p>",
            "(element body
      (element svg)
      \"a\"
      (element svg
        (element link
          \"b\"))
      (element p))",
        );
    }

    #[test]
    fn html_in_svg_does_not_close_what_is_outside() {
        assert_body(
            "<p>a<svg><foreignObject><p>b<div>c</div></foreignObject></svg>d",
            "(element body
      (element p
        \"a\"
        (element svg
          (element foreignobject
            (element p
              \"b\")
            (element div
              \"c\")))
        \"d\"))",
        );
        // Outside of SVG, `desc` is an unknown element.
        assert_body(
            "<li><p><desc><div><li>",
            "(element body
      (element li
        (element p
          (element desc))
        (element div))
      (element li))",
        );
        assert_body(
            "<li><svg><desc><li>",
            "(element body
      (element li
        (element svg
          (element desc
            (element li)))))",
        );
    }

    #[test]
    fn end_tags_that_make_an_element() {
        assert_body(
            "x</p>y</br>z",
            "(element body
      \"x\"
      (element p)
      \"y\"
      (element br)
      \"z\")",
        );
        // A button hides the paragraph outside it.
        assert_body(
            "<p>a<button>b</p>c",
            "(element body
      (element p
        \"a\"
        (element button
          \"b\"
          (element p)
          \"c\")))",
        );
        assert_body("</br>", "(element body\n      (element br))");
        assert_body(
            "x</body></p>",
            "(element body\n      \"x\"\n      (element p))",
        );
    }

    #[test]
    fn stray_end_tags_before_the_body_are_ignored() {
        for tag in ["div", "p", "svg", "template", "x"] {
            for before in ["", "<html>", "<head>", "<head></head>"] {
                assert_eq!(
                    shape(&format!(
                        "{before}</{tag}> <title>t</title></{tag}> <body a=1>x"
                    )),
                    "(document\n  (element html\n    (element head\n      (element title\n        \"t\"))\n    (element body a=\"1\"\n      \"x\")))",
                    "{before} {tag}"
                );
            }
        }
        for html in ["</div><head a=1>", "<html></div><head a=1>"] {
            assert_eq!(
                shape(html),
                "(document\n  (element html\n    (element head a=\"1\")\n    (element body)))"
            );
        }
        // The head stays open.
        assert!(shape("<head></div><!--c-->").contains("(element head\n      (comment"));
        for tag in ["br", "body", "html"] {
            assert!(
                shape(&format!("<head></{tag}><title>t")).contains("(element head)"),
                "{tag}"
            );
        }
    }

    #[test]
    fn text_after_an_empty_style_in_nested_svg() {
        assert_body(
            "<svg><svg></svg><style/></svg>text",
            "(element body
      (element svg
        (element svg)
        (element style))
      \"text\")",
        );
    }

    #[test]
    fn html_head_and_body_attributes() {
        // The first of each name wins, also over a later tag, wherever it is.
        assert_eq!(
            shape(
                "<html class=dark><head id=h><html class=x lang=ko><head id=i title=t><body a=1>\
x<body a=2 b=3><p>y</body><html dir=rtl lang=en><body c=4> z"
            ),
            "\
(document
  (element html class=\"dark\" lang=\"ko\" dir=\"rtl\"
    (element head id=\"h\")
    (element body a=\"1\" b=\"3\" c=\"4\"
      \"x\"
      (element p
        \"y z\"))))"
        );
        // A later tag also adds to an element that had no tag.
        assert_eq!(
            shape("x<body a=1><html b=2>"),
            "\
(document
  (element html b=\"2\"
    (element head)
    (element body a=\"1\"
      \"x\")))"
        );
    }

    // Comparing each with all attributes so far would take minutes.
    #[test]
    fn many_later_html_tags() {
        let mut html = String::new();
        for i in 0..200_000 {
            html.push_str(&format!("<html a{i}>"));
        }
        let doc = parse(&html);
        match doc.kind(doc.last_child(doc.root()).unwrap()) {
            NodeKind::Element(e) => assert_eq!(e.attrs.len(), 200_000),
            other => panic!("expected <html>, got {other:?}"),
        }
    }

    #[test]
    fn a_second_head_is_ignored() {
        for html in [
            "<head><head>x",
            "<head></head><head>x",
            "<body><head>x",
            "</body><head>x",
        ] {
            assert_body(html, "(element body\n      \"x\")");
        }
    }

    #[test]
    fn bom_and_xml_declaration_before_the_doctype() {
        assert_eq!(
            shape("\u{feff}<?xml version=1?>\n<!DOCTYPE html><html><body>x"),
            "\
(document
  (comment \"?xml version=1?\")
  (doctype html)
  (element html
    (element head)
    (element body
      \"x\")))"
        );
        // Only the first one is a BOM.
        assert_body("\u{feff}\u{feff}", "(element body\n      \"\u{feff}\")");
    }

    #[test]
    fn metadata_elements_leave_the_body_outside_the_head() {
        for name in [
            "base", "basefont", "bgsound", "link", "meta", "script", "style", "title",
        ] {
            let (end, inside) = match name {
                "script" | "style" | "title" => (format!("s</{name}>"), "\n        \"s\""),
                _ => (String::new(), ""),
            };
            for slash in ["", "/"] {
                for before in ["", "<head>", "<head></head>"] {
                    let html = format!("{before}<{name}{slash}>{end}<body>x");
                    assert_eq!(
                        shape(&html),
                        format!(
                            "(document\n  (element html\n    (element head\n      \
(element {name}{inside}))\n    (element body\n      \"x\")))"
                        ),
                        "{html}"
                    );
                }
            }
        }
    }
}
