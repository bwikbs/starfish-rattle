// Ported from starfish-rs crates/html/src/lib.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! starfish-html — a hand-rolled HTML tokenizer + tree builder that turns an
//! HTML document string into a `starfish_dom::Document`. Pragmatic subset of
//! the WHATWG HTML spec; no JavaScript, no networking. See the M1 design note.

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
    use starfish_dom::NodeKind;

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
    fn unclosed_late_head_element_at_eof() {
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
    fn auto_close_option_across_inline() {
        // The second <option> closes the first even though a <b> is open
        // inside it; "y" lands in the second <option>.
        assert_eq!(
            shape("<select><option><b>x<option>y"),
            "\
(document
  (element html
    (element head)
    (element body
      (element select
        (element option
          (element b
            \"x\"))
        (element option
          \"y\")))))"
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
}
