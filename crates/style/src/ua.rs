// Ported from starfish-rs crates/style/src/ua.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! User-Agent default stylesheet. Margins and font sizes are the `em` values of the HTML standard, "Rendering".

use starfish_css::{Stylesheet, parse_stylesheet};

const UA_CSS: &str = r#"
html, body, div, p, section, article, header, footer, nav, main, aside,
h1, h2, h3, h4, h5, h6, ul, ol, li, dl, dd, blockquote, pre, table,
figure, figcaption, address, hr, form { display: block }

span, a, b, i, em, strong, small, code, label, abbr, cite, q, sub, sup,
u, s, mark, br { display: inline }

img, button, input, select, textarea { display: inline-block }

head, title, meta, link, style, script, base { display: none }

body   { margin: 8px }
p      { margin: 1em 0 }
h1     { margin: .67em 0; font-size: 2em; font-weight: bold }
h2     { margin: .83em 0; font-size: 1.5em; font-weight: bold }
h3     { margin: 1em 0; font-size: 1.17em; font-weight: bold }
h4     { margin: 1.33em 0; font-weight: bold }
h5     { margin: 1.67em 0; font-size: .83em; font-weight: bold }
h6     { margin: 2.33em 0; font-size: .67em; font-weight: bold }
ul, ol { margin: 1em 0; padding-left: 40px }
b, strong { font-weight: bold }
"#;

/// Parse the UA default stylesheet.
pub(crate) fn ua_stylesheet() -> Stylesheet {
    parse_stylesheet(UA_CSS)
}
