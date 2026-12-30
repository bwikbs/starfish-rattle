// Ported from starfish-rs crates/style/src/ua.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
//! User-Agent default stylesheet. Margins and font sizes are the `em` values of the HTML standard, "Rendering".

use starfish_css::{Stylesheet, parse_stylesheet};

// No `:first-child`, `:empty`, `+` or the like: they would cost the sharing of styles between siblings on
// every page.
// `__qem` is `QUIRKY_EM`, for the margins that Chrome has so.
// shortcut: an open <dialog> stands where it is in the page; it needs `fit-content` to be in the middle.
const UA_CSS: &str = r#"
html, body, div, p, section, article, header, footer, nav, main, aside,
h1, h2, h3, h4, h5, h6, hgroup, ul, ol, menu, dir, li, dl, dt, dd, blockquote,
pre, listing, plaintext, xmp, figure, figcaption, address, hr, form,
fieldset, legend, center, details, search, dialog { display: block }

span, a, b, i, em, strong, small, code, label, abbr, cite, q, sub, sup,
u, s, mark, br { display: inline }

summary { display: list-item; list-style: inside disclosure-closed }

table  { display: table }
caption { display: table-caption; text-align: -webkit-center }
colgroup { display: table-column-group }
col    { display: table-column }
thead  { display: table-header-group }
tbody  { display: table-row-group }
tfoot  { display: table-footer-group }
tr     { display: table-row }
td, th { display: table-cell; padding: 1px }

img, iframe, video, canvas, embed, audio, button, input, select, textarea { display: inline-block }

head, title, meta, link, style, script, base, basefont, area, datalist, noembed,
noframes, param, rp, template { display: none }

body   { margin: 8px }
p      { margin: 1__qem 0 }
h1     { margin: .67__qem 0 .67em; font-size: 2em; font-weight: bold }
h2     { margin: .83__qem 0 .83em; font-size: 1.5em; font-weight: bold }
h3     { margin: 1__qem 0 1em; font-size: 1.17em; font-weight: bold }
h4     { margin: 1.33__qem 0 1.33em; font-weight: bold }
h5     { margin: 1.67__qem 0 1.67em; font-size: .83em; font-weight: bold }
h6     { margin: 2.33__qem 0 2.33em; font-size: .67em; font-weight: bold }
ul, ol, menu, dir { margin: 1__qem 0 1em; padding-left: 40px; list-style-type: disc }
ol     { list-style-type: decimal }
dir dir, dir dl, dir menu, dir ol, dir ul, dl dir, dl dl, dl menu, dl ol, dl ul,
menu dir, menu dl, menu menu, menu ol, menu ul, ol dir, ol dl, ol menu, ol ol, ol ul,
ul dir, ul dl, ul menu, ul ol, ul ul { margin: 0 }
dir dir, dir menu, dir ul, menu dir, menu menu, menu ul,
ol dir, ol menu, ol ul, ul dir, ul menu, ul ul { list-style-type: circle }
dir dir dir, dir dir menu, dir dir ul, dir menu dir, dir menu menu, dir menu ul, dir ol dir,
dir ol menu, dir ol ul, dir ul dir, dir ul menu, dir ul ul, menu dir dir, menu dir menu,
menu dir ul, menu menu dir, menu menu menu, menu menu ul, menu ol dir, menu ol menu, menu ol ul,
menu ul dir, menu ul menu, menu ul ul, ol dir dir, ol dir menu, ol dir ul, ol menu dir,
ol menu menu, ol menu ul, ol ol dir, ol ol menu, ol ol ul, ol ul dir, ol ul menu, ol ul ul,
ul dir dir, ul dir menu, ul dir ul, ul menu dir, ul menu menu, ul menu ul, ul ol dir, ul ol menu,
ul ol ul, ul ul dir, ul ul menu, ul ul ul { list-style-type: square }
dl     { margin: 1__qem 0 1em }
pre, listing, plaintext, xmp { margin: 1__qem 0 }
dd     { margin-left: 40px }
blockquote { margin: 1__qem 40px 1em }
figure { margin: 1em 40px }
hr     { margin: .5em auto; color: gray; border: 1px solid }
u, ins { text-decoration: underline }
s, strike, del { text-decoration: line-through }
center { text-align: -webkit-center }
b, strong { font-weight: bold }
q::before { content: open-quote }
q::after { content: close-quote }
a:link { color: #0000ee; text-decoration: underline }
dialog { position: absolute; border: solid; padding: 1em; background: white; color: black }
iframe { border: 2px solid; border-color: #9a9a9a #eee #eee #9a9a9a }
audio  { width: 300px; height: 54px }
svg, symbol { overflow: hidden }
svg a:link { color: inherit }
[hidden]:not(svg), dialog:not([open]) { display: none }
svg [hidden] { display: inline }
audio:not([controls]), embed:not([src]):not([type]), svg iframe, svg video, svg canvas, svg audio, svg object {
  display: none !important }
input, button, select, textarea {
  margin: 0; font: 13.3333px Arial; letter-spacing: normal; text-transform: none; text-indent: 0; text-align: start;
  color: black; appearance: auto }
input  { padding: 1px 2px; border: 2px solid; border-color: #212121 #767676 #767676 #212121; background: white }
button, input[type=submit i], input[type=reset i], input[type=button i] {
  box-sizing: border-box; padding: 1px 6px; border: 2px solid; border-color: #a8a8a8 #545454 #545454 #a8a8a8;
  background: #efefef; text-align: center }
input[type=submit i], input[type=reset i], input[type=button i] { white-space: pre }
input[type=search i], input[type=color i], input[type=checkbox i], input[type=radio i] { box-sizing: border-box }
input[type=checkbox i], input[type=radio i], input[type=range i], input[type=file i], input[type=image i] {
  padding: 0; border: 0; background: none }
input[type=file i] { padding: 3px 0 }
input[type=checkbox i] { margin: 3px 3px 3px 4px }
input[type=radio i] { margin: 3px 3px 0 5px }
input[type=range i] { margin: 2px; width: 129px; height: 16px }
input[type=color i] { width: 50px; height: 27px; padding: 2px; border: 1px solid #767676; background: #efefef }
input[type=hidden i] { display: none !important }
select { box-sizing: border-box; border: 1px solid #767676; background: #efefef }
select[multiple], select[size] { vertical-align: text-bottom; background: white }
select[size="1"], select[size="0"] { vertical-align: baseline; background: #efefef }
textarea { padding: 2px; border: 1px solid #767676; background: white; font-family: monospace; white-space: pre-wrap }
input:disabled, textarea:disabled { color: #545454; border-color: rgba(118, 118, 118, .3) }
button:disabled, select:disabled, input[type=submit i]:disabled, input[type=reset i]:disabled,
input[type=button i]:disabled { color: rgba(16, 16, 16, .3); border-color: rgba(118, 118, 118, .3);
  background: rgba(239, 239, 239, .3) }
fieldset { margin: 0 2px; padding: .35em .75em .625em; border: 2px solid #c5c5c5 }
legend { padding: 0 2px }
th     { font-weight: bold; text-align: -internal-center }
small, sub, sup { font-size: smaller }
big    { font-size: larger }
i, em, cite, var, dfn, address { font-style: italic }
code, kbd, samp, tt, pre, listing, plaintext, xmp { font-family: monospace }
pre, listing, plaintext, xmp { white-space: pre }
nobr   { white-space: nowrap }
mark   { background: yellow; color: black }
sub    { vertical-align: sub }
sup    { vertical-align: super }
thead, tbody, tfoot { vertical-align: middle }
tr, td, th { vertical-align: inherit }
table  { box-sizing: border-box; border-spacing: 2px; border-collapse: separate; text-indent: initial }
"#;

/// What quirks mode adds (HTML, "Rendering"). The color of a <table> is that of <body>, which `cascade_tree` sees to.
const QUIRKS_CSS: &str = r#"
table { font-size: medium; font-weight: normal; font-style: normal; line-height: normal; white-space: normal;
  text-align: start }
form { margin-top: 0__qem; margin-bottom: 1em }
img[align=left i] { margin-right: 3px }
img[align=right i] { margin-left: 3px }
input:not([type=image i]), textarea { box-sizing: border-box }
"#;

/// Parse the UA default stylesheet.
pub(crate) fn ua_stylesheet(quirks: bool) -> Stylesheet {
    let mut sheet = parse_stylesheet(UA_CSS);
    if quirks {
        sheet.rules.extend(parse_stylesheet(QUIRKS_CSS).rules);
    }
    sheet
}
