//! The room for `<iframe>`, `<video>`, `<canvas>`, `<embed>`, `<object>`, `<audio>` and `<svg>`, with the numbers of Chrome 159 in a window of 400 x 300.

use starfish_css::Media;
use starfish_dom::NodeId;
use starfish_html::parse;
use starfish_layout::{FontQuery, ImageSizes, LineMetrics, TextMeasurer, Viewport, layout};
use starfish_style::style_page;

/// 10 px per char, with the height of DejaVu Sans.
struct Fixed;
impl TextMeasurer for Fixed {
    fn measure(&self, text: &str, _: &FontQuery) -> f32 {
        text.chars().count() as f32 * 10.0
    }
    fn line_metrics(&self, font: &FontQuery) -> LineMetrics {
        LineMetrics {
            ascent: (font.size * 0.928).round(),
            descent: (font.size * 0.236).round(),
            line_gap: 0.0,
            x_height: 0.0,
        }
    }
}

/// The border boxes of the elements `a` and `b` (left, top, width and height), and the page.
const PAGES: &str = r##"
# All but <audio> are 300 x 150 px, and what is in them does not show.
8 8 304 154 | 8 182 384 0 | <iframe id=a><p>x</p></iframe><p id=b>
8 8 300 150 | - | <video id=a><div>x</div></video>
8 8 300 150 | - | <canvas id=a><div>x</div></canvas>
8 8 300 150 | - | <object id=a> <param name=x value=y> </object>
8 8 300 150 | - | <embed id=a src=x>
8 8 300 150 | - | <embed id=a type=x/y>
8 8 300 54 | - | <audio id=a controls width=90><div>x</div></audio>
8 23 192 0 | - | <audio id=a controls style=width:50%;height:auto></audio>
# Without a player or content they are not there.
- | - | <audio id=a></audio>
- | - | <audio id=a style=display:block></audio>
- | - | <embed id=a width=9>
# An <object> with something else in it shows that.
8 8 384 9 | - | <object data=x width=90 height=40><div id=a style=height:9px></div></object>
8 8 30 20 | - | <object data=x width=90 height=40><embed id=a src=x width=30 height=20></object>
# Attributes.
8 8 104 54 | - | <iframe id=a width=100 height=50></iframe>
8 19 196 4 | - | <iframe id=a width=50% height=0></iframe>
298 8 94 154 | - | <iframe id=a align=right width=90></iframe>
8 8 304 154 | - | <iframe id=a border=9 hspace=9 vspace=9></iframe>
8 8 100 50 | - | <video id=a width=100 height=50></video>
283 8 100 50 | - | <object id=a width=100 height=50 align=right hspace=9></object>
17 13 100 50 | - | <embed id=a src=x width=100 height=50 hspace=9 vspace=5>
8 8 300 150 | - | <iframe id=a frameborder=0></iframe>
8 8 300 150 | - | <iframe id=a frameborder=no></iframe>
8 8 300 150 | - | <iframe id=a frameborder=' 0'></iframe>
8 8 304 154 | - | <iframe id=a frameborder=1></iframe>
8 8 304 154 | - | <iframe id=a frameborder=-1></iframe>
8 8 304 154 | - | <iframe id=a frameborder=' -1'></iframe>
8 8 310 160 | - | <iframe id=a frameborder=0 style=border-width:5px></iframe>
# Those of a <canvas> are its natural size, which has a ratio.
8 8 100 50 | - | <canvas id=a width=100 height=50></canvas>
8 8 50 20 | - | <canvas id=a width=50% height=20.7px></canvas>
8 8 300 150 | - | <canvas id=a width=-5 height=x></canvas>
8 23 300 0 | - | <canvas id=a width=9999999999 height=0></canvas>
8 8 100 25 | - | <canvas id=a width=200 height=50 style=width:100px></canvas>
8 8 150 75 | - | <canvas id=a style=height:75px></canvas>
8 8 100 50 | - | <canvas id=a width=0 height=50 style=width:100px></canvas>
8 8 50 20 | - | <canvas id=a width=50 height=0 style=height:20px></canvas>
# The others have no ratio, but a <video> with both attributes has.
8 8 104 154 | - | <iframe id=a style=width:100px></iframe>
8 8 100 150 | - | <iframe id=a width=200 height=50 style=width:100px;height:auto;border:0></iframe>
8 8 100 150 | - | <video id=a style=width:100px></video>
8 8 100 150 | - | <video id=a style=max-width:100px></video>
8 8 384 96 | - | <video id=a width=200 height=50 style=width:100%;height:auto></video>
8 8 100 150 | - | <video id=a width=100% height=50 style=width:100px;height:auto></video>
8 8 100 150 | - | <video id=a width=0 height=50 style=width:100px;height:auto></video>
# In other places.
48 8 304 154 | - | <iframe id=a style='display:block;margin:0 auto'></iframe>
8 8 300 150 | - | <div style=position:relative;height:90px><iframe id=a style='position:absolute;inset:0;border:0'></iframe></div>
8 8 384 90 | - | <div style=position:relative;height:90px><iframe id=a style='position:absolute;top:0;left:0;width:100%;height:100%;border:0'></iframe></div>
8 8 304 154 | 312 24 0 122 | <div style=display:flex><iframe id=a></iframe><p id=b>
8 8 304 54 | 312 8 100 54 | <div style=display:flex><iframe id=a style='flex:1;height:50px'></iframe><canvas id=b width=100 height=50>
8 8 300 60 | 308 8 120 60 | <div style=display:flex;height:60px><video id=a></video><canvas id=b></canvas></div>
8 8 384 150 | 8 158 384 25.594 | <div style=display:flex;flex-direction:column><video id=a></video><canvas id=b height=20></canvas></div>
8 8 200 60 | 208 8 300 60 | <div style=display:flex;height:60px><video id=a width=100 height=30 style=width:auto;height:auto></video><iframe id=b style=border:0></iframe></div>
50 8 300 150 | - | <div style='display:flex;flex-direction:column;align-items:center;height:60px'><iframe id=a style=border:0></iframe></div>
10 10 306 60 | 318 10 72 60 | <table><tr><td id=a><iframe width=100% height=50></iframe><td id=b><canvas width=70 height=10></canvas></table>
# In quirks mode, limits in percent do not count in a box with `height: auto`, but `height` does, and all
# do for a broken <img>.
8 8 384 1000 | - | quirks:<div><video id=a width=600 height=1000 style=max-width:100%;max-height:100%></video></div>
8 8 300 1000 | - | quirks:<div><canvas id=a width=300 height=1000 style=display:block;max-height:50%></canvas></div>
8 8 304 24 | - | quirks:<div><b><iframe id=a height=20 style=min-height:50%></iframe></b></div>
8 8 300 1000 | 8 8 300 1000 | quirks:<div id=b style=float:left><canvas id=a width=300 height=1000 style=max-height:50%></canvas></div>
8 8 300 1000 | 8 8 300 1000 | quirks:<div id=b style=float:left><b><canvas id=a width=300 height=1000 style=max-height:50%></canvas></b></div>
8 8 18 60 | - | quirks:<div><canvas id=a width=300 height=1000 style=max-height:60px></canvas></div>
8 8 284 142 | - | quirks:<div><canvas id=a style=height:50%></canvas></div>
8 8 45 150 | - | quirks:<div><canvas id=a width=300 height=1000 style=position:absolute;max-height:50%></canvas></div>
8 8 304 146 | - | quirks:<iframe id=a height=20 style=min-height:50%></iframe>
8 43 304 146 | - | quirks:<p>x</p><iframe id=a height=20 style=min-height:50%></iframe>
8 8 30 100 | - | quirks:<div style=height:200px><canvas id=a width=300 height=1000 style=max-height:50%></canvas></div>
8 8 300 142 | - | quirks:<div><img id=a src=no.png width=300 height=1000 style=max-height:50%></div>
# What is in an <svg> has no box.
- | - | <svg width=50 height=20><iframe id=a></iframe></svg>
- | - | <svg width=50 height=20><canvas id=a></canvas></svg>
- | - | <svg width=50 height=20><video id=a></video></svg>
- | - | <svg width=50 height=20><g><audio id=a controls></audio></g></svg>
- | - | <svg width=50 height=20><object id=a></object></svg>
"##;

/// The same for an `<svg>`: the table of docs/PLAN-M4.md 1.5, and more.
const SVG: &str = r##"
# An <svg>: its attributes, and the ratio of them or of the viewBox.
8 8 300 150 | 8 8 400 154 | <div id=b style=width:400px><svg id=a></svg></div>
8 8 400 200 | 8 8 400 204 | <div id=b style=width:400px><svg id=a viewBox='0 0 40 20'></svg></div>
8 8 50 150 | 8 8 400 154 | <div id=b style=width:400px><svg id=a width=50></svg></div>
8 8 50 25 | 8 8 400 29 | <div id=b style=width:400px><svg id=a width=50 viewBox='0 0 40 20'></svg></div>
8 8 100 50 | 8 8 400 54 | <div id=b style=width:400px><svg id=a height=50 viewBox='0 0 40 20'></svg></div>
8 8 300 50 | 8 8 400 54 | <div id=b style=width:400px><svg id=a height=50></svg></div>
8 8 200 100 | 8 8 400 104 | <div id=b style=width:400px><svg id=a width=50% height=50% viewBox='0 0 40 20'></svg></div>
8 8 200 150 | 8 8 400 154 | <div id=b style=width:400px><svg id=a width=50% height=50%></svg></div>
8 8 200 50 | 8 8 400 100 | <div id=b style=width:400px;height:100px><svg id=a width=50% height=50% viewBox='0 0 40 20'></svg></div>
8 8 400 100 | 8 8 400 100 | <div id=b style=width:400px;height:100px><svg id=a width=100% height=100% viewBox='0 0 40 20'></svg></div>
8 8 200 100 | 8 8 400 100 | <div id=b style=width:400px;height:100px><svg id=a height=100% viewBox='0 0 40 20'></svg></div>
8 8 20 20 | 8 8 400 25 | <div id=b style=width:400px;font-size:20px><svg id=a width=1em height=1em viewBox='0 0 40 20'></svg></div>
# The attributes are the natural size, also under CSS.
8 8 50 50 | - | <svg id=a width=50 height=50 viewBox='0 0 40 20' style=width:auto></svg>
8 8 50 50 | - | <svg id=a width=50 height=50 viewBox='0 0 40 20' style=height:auto></svg>
8 8 50 50 | - | <svg id=a width=50 height=50 viewBox='0 0 40 20' style=width:auto;height:auto></svg>
8 8 50 30 | - | <svg id=a width=50 height=30 style=width:auto;height:auto></svg>
8 8 100 60 | - | <svg id=a width=50 height=30 style=width:100px;height:auto></svg>
8 8 100 60 | - | <svg id=a width=50 height=30 viewBox='0 0 40 20' style=width:100px;height:auto></svg>
8 8 100 60 | - | <svg id=a width=50 height=30 viewBox='0 0 40 20' style=width:auto;height:60px></svg>
8 8 50 25 | - | <svg id=a width=50 viewBox='0 0 40 20' style=width:auto></svg>
8 8 100 50 | - | <svg id=a width=50 viewBox='0 0 40 20' style=width:100px></svg>
8 8 100 50 | - | <svg id=a height=50 viewBox='0 0 40 20' style=height:auto></svg>
8 8 50 150 | - | <svg id=a width=50 style=width:auto;height:auto></svg>
8 8 60 30 | - | <svg id=a width=50% height=30 viewBox='0 0 40 20' style=width:auto;height:auto></svg>
8 8 384 192 | - | <svg id=a width=50% height=50% viewBox='0 0 40 20' style=width:auto;height:auto></svg>
8 23 0 0 | - | <svg id=a width=0 height=50 viewBox='0 0 40 20' style=width:auto;height:auto></svg>
8 8 100 50 | - | <svg id=a width=0 height=50 viewBox='0 0 40 20' style=width:100px;height:auto></svg>
8 8 100 50 | - | <svg id=a width=0 height=50 style=width:100px;height:auto></svg>
8 23 0 0 | - | <svg id=a width=0 viewBox='0 0 40 20' style=width:auto></svg>
8 23 0 0 | - | <svg id=a width=-5 height=-5 viewBox='0 0 40 20'></svg>
8 8 300 20 | - | <svg id=a width=-5% height=20></svg>
8 8 40 20 | - | <svg id=a width=2em height=1em style=font-size:20px;width:auto;height:auto></svg>
8 8 40 30 | - | <svg id=a width=10vw height=10vh style=width:auto;height:auto></svg>
8 14 32 9 | - | <svg id=a width=2rem height=1ex style=width:auto;height:auto></svg>
8 8 15 20 | - | <svg id=a width='calc(10px + 5px)' height='calc(1em + 4px)' style=width:auto;height:auto></svg>
# Limits.
8 8 30 30 | - | <div style=width:30px><svg id=a width=50 height=30 viewBox='0 0 40 20' style=max-width:100%></svg></div>
8 8 30 18 | - | <div style=width:30px><svg id=a width=50 height=30 viewBox='0 0 40 20' style=max-width:100%;height:auto></svg></div>
8 8 100 50 | - | <svg id=a viewBox='0 0 40 20' style=max-width:100px></svg>
8 8 200 100 | - | <svg id=a viewBox='0 0 40 20' style=max-height:100px></svg>
8 8 500 250 | - | <svg id=a viewBox='0 0 40 20' style=min-width:500px></svg>
8 8 500 250 | - | <svg id=a viewBox='0 0 40 20' style=min-height:250px></svg>
8 8 100 80 | - | <svg id=a viewBox='0 0 40 20' style=max-width:100px;min-height:80px></svg>
8 8 40 20 | - | <svg id=a viewBox='0 0 40 20' style=max-width:100px;max-height:20px></svg>
8 8 600 300 | - | <svg id=a viewBox='0 0 40 20' style=min-width:500px;min-height:300px></svg>
8 8 192 96 | - | <svg id=a viewBox='0 0 40 20' style=max-width:50%></svg>
# With a ratio and no size it is as wide as there is room.
8 23 0 0 | 8 8 0 19 | <div id=b style=display:inline-block><svg id=a viewBox='0 0 40 20'></svg></div>
8 23 0 0 | 8 8 0 19 | <div id=b style=float:left><svg id=a viewBox='0 0 40 20'></svg></div>
11 26 0 0 | 10 10 2 21 | <table><tr><td id=b><svg id=a viewBox='0 0 40 20'></svg></table>
11 11 194 97 | 10 10 196 103 | <table style=width:200px><tr><td id=b><svg id=a viewBox='0 0 40 20'></svg></table>
11 11 80 40 | 10 10 82 56 | <table><tr><td id=b><svg id=a viewBox='0 0 40 20'></svg><p style=width:80px;height:10px;margin:0></p></table>
16 16 70 38 | 10 10 82 60 | <table><tr><td id=b><svg id=a viewBox='0 0 40 20' style=display:block;margin:5px;padding:3px></svg><p style=width:80px;height:10px;margin:0></p></table>
8 8 50 25 | 8 8 50 29 | <div id=b style=float:left><svg id=a viewBox='0 0 40 20' style=min-width:50px></svg></div>
8 8 100 50 | 8 8 100 54 | <div id=b style=float:left><svg id=a viewBox='0 0 40 20' style=min-height:50px></svg></div>
8 23 0 0 | 8 8 0 19 | <div id=b style=float:left><svg id=a viewBox='0 0 40 20' style=max-height:50px></svg></div>
8 17 6 6 | 8 8 6 19 | <div id=b style=float:left><svg id=a viewBox='0 0 40 20' style=padding:3px></svg></div>
8 8 300 150 | 8 8 300 154 | <div id=b style=float:left><svg id=a></svg></div>
8 8 300 150 | 8 8 300 154 | <div id=b style=float:left><svg id=a width=100% viewBox='0 0 40 20'></svg></div>
8 8 150 75 | 8 8 300 79 | <div id=b style=float:left><svg id=a width=50% viewBox='0 0 40 20'></svg></div>
8 8 300 900 | 8 8 300 904 | <div id=b style=float:left><svg id=a width=100% viewBox='0 0 10 30'></svg></div>
8 8 300 30 | 8 8 300 34 | <div id=b style=float:left><svg id=a width=100% viewBox='0 0 100 10'></svg></div>
8 23 0 0 | 8 8 0 19 | <div id=b style=float:left><svg id=a height=100% viewBox='0 0 40 20'></svg></div>
8 8 300 150 | 8 8 300 154 | <div id=b style=float:left><svg id=a viewBox='0 0 40 20' style=width:100%></svg></div>
8 23 0 0 | 8 8 0 19 | <div id=b style=float:left><svg id=a viewBox='0 0 40 20' style=max-width:100%></svg></div>
8 8 160 80 | 8 8 300 84 | <div id=b style=float:left><svg id=a viewBox='0 0 40 20' style='width:calc(50% + 10px)'></svg></div>
8 8 80 40 | 8 8 80 44 | <div id=b style=float:left><svg id=a height=40 width=100% viewBox='0 0 40 20'></svg></div>
8 8 50 50 | 8 8 50 54 | <div id=b style=float:left><svg id=a width=50 height=50 style=max-width:100%></svg></div>
8 8 384 192 | - | <svg id=a viewBox='0 0 40 20' style=float:left></svg>
18 18 364 182 | - | <svg id=a viewBox='0 0 40 20' style=float:left;margin:10px></svg>
18 10 364 182 | - | <svg id=a viewBox='0 0 40 20' style=display:block;margin:10px></svg>
150 8 100 50 | - | <svg id=a viewBox='0 0 40 20' style='display:block;margin:0 auto;max-width:100px'></svg>
58 8 334 167 | - | <svg id=a viewBox='0 0 40 20' style=margin-left:50px></svg>
8 27 384 192 | - | <b style=display:inline-block;width:100px;height:10px></b><svg id=a viewBox='0 0 40 20'></svg>
8 8 384 197 | - | <svg id=a viewBox='0 0 40 20' style='padding:3px;border:2px solid'></svg>
8 8 384 197 | - | <svg id=a viewBox='0 0 40 20' style='padding:3px;border:2px solid;box-sizing:border-box'></svg>
8 8 384 211.188 | - | <svg id=a viewBox='0 0 40 20' style='padding:5%'></svg>
8 8 50 50 | - | <svg id=a width=50 height=50 viewBox='0 0 40 20' style='padding:3px;border:2px solid;box-sizing:border-box'></svg>
8 8 384 192 | 8 200 384 5 | <svg id=a viewBox='0 0 40 20' style=display:block;margin:0></svg><p id=b style=margin:0;height:5px></p>
108 8 284 142 | - | <div style=float:left;width:100px;height:50px></div><svg id=a viewBox='0 0 40 20' style=display:block></svg>
8 58 384 192 | - | <div style=float:left;width:100px;height:50px></div><svg id=a viewBox='0 0 40 20'></svg>
8 23 0 0 | - | <div style=width:0><svg id=a viewBox='0 0 40 20'></svg></div>
28 28 0 0 | - | <div style=width:10px><svg id=a viewBox='0 0 40 20' style=margin:20px></svg></div>
# Out of the flow.
8 8 400 200 | - | <div style=position:relative;width:400px;height:200px><svg id=a viewBox='0 0 40 20' style=position:absolute></svg></div>
8 8 400 200 | - | <div style=position:relative;width:400px;height:200px><svg id=a viewBox='0 0 40 20' style=position:absolute;left:0;right:0></svg></div>
8 8 400 200 | - | <div style=position:relative;width:400px;height:300px><svg id=a viewBox='0 0 40 20' style=position:absolute;inset:0></svg></div>
8 8 300 150 | - | <div style=position:relative;width:400px;height:300px><svg id=a style=position:absolute;inset:0></svg></div>
58 8 350 175 | - | <div style=position:relative;width:400px;height:300px><svg id=a viewBox='0 0 40 20' style=position:absolute;left:50px></svg></div>
8 8 350 175 | - | <div style=position:relative;width:400px;height:300px><svg id=a viewBox='0 0 40 20' style=position:absolute;right:50px></svg></div>
58 8 320 160 | - | <div style=position:relative;width:400px;height:300px><svg id=a viewBox='0 0 40 20' style=position:absolute;left:50px;right:30px></svg></div>
28 8 400 200 | - | <div style=position:relative;width:400px;height:300px;padding-left:20px><svg id=a viewBox='0 0 40 20' style=position:absolute></svg></div>
68 18 330 165 | - | <div style=position:relative;width:400px;height:300px><svg id=a viewBox='0 0 40 20' style=position:absolute;left:50px;margin:10px></svg></div>
158 8 100 50 | - | <div style=position:relative;width:400px;height:300px><svg id=a viewBox='0 0 40 20' style=position:absolute;left:0;right:0;margin:auto;max-width:100px></svg></div>
8 8 200 100 | - | <div style=position:relative;width:400px;height:100px><svg id=a viewBox='0 0 40 20' style=position:absolute;height:100%></svg></div>
8 8 200 100 | - | <div style=position:relative;width:400px;height:100px><svg id=a viewBox='0 0 40 20' style=position:absolute;width:50%></svg></div>
0 0 400 200 | - | <svg id=a viewBox='0 0 40 20' style=position:fixed;left:0;top:0></svg>
# In a flex container.
8 8 400 200 | 8 8 400 200 | <div id=b style=display:flex;width:400px><svg id=a viewBox='0 0 40 20'></svg></div>
8 8 359.547 179.766 | 367.547 8 40.453 179.766 | <div style=display:flex;width:400px><svg id=a viewBox='0 0 40 20'></svg><b id=b style=width:45px></b></div>
8 8 359.547 179.766 | 367.547 97.875 40.453 0 | <div style=display:flex;width:400px;align-items:center><svg id=a viewBox='0 0 40 20'></svg><b id=b style=width:45px></b></div>
8 43.109 359.547 179.766 | 367.547 8 40.453 250 | <div style=display:flex;width:400px;align-items:center><svg id=a viewBox='0 0 40 20'></svg><b id=b style=width:45px;height:250px></b></div>
8 8 20 50 | 28 8 380 50 | <div style=display:flex;width:400px><svg id=a width=50 height=50></svg><b id=b style=flex:none;width:380px></b></div>
8 8 20 50 | 28 8 380 50 | <div style=display:flex;width:400px><svg id=a width=50 height=50 viewBox='0 0 40 20'></svg><b id=b style=flex:none;width:380px></b></div>
8 8 50 50 | 58 8 380 50 | <div style=display:flex;width:400px><svg id=a width=50 height=50 style=overflow:visible></svg><b id=b style=flex:none;width:380px></b></div>
8 8 400 200 | 408 8 0 200 | <div style=display:flex;width:400px><svg id=a viewBox='0 0 40 20' style=overflow:visible></svg><b id=b style=width:45px></b></div>
8 8 20 50 | 28 8 380 50 | <div style=display:flex;width:400px><svg id=a width=50 height=50 style=min-width:auto></svg><b id=b style=flex:none;width:380px></b></div>
8 8 50 90 | 58 8 10 90 | <div style=display:flex;width:400px><svg id=a viewBox='0 0 40 20' style=width:50px></svg><b id=b style=height:90px;width:10px></b></div>
8 8 390.25 195.125 | 398.25 8 9.75 90 | <div style=display:flex;width:400px><svg id=a viewBox='0 0 40 20'></svg><b id=b style=height:90px;width:10px></b></div>
8 8 180 90 | 188 8 10 90 | <div style=display:flex;width:400px;height:90px><svg id=a viewBox='0 0 40 20'></svg><b id=b style=width:10px></b></div>
8 8 300 90 | 308 8 10 90 | <div style=display:flex;width:400px;height:90px><svg id=a></svg><b id=b style=width:10px></b></div>
8 -44.562 390.25 195.125 | 398.25 53 9.75 0 | <div style=display:flex;width:400px;height:90px;align-items:center><svg id=a viewBox='0 0 40 20'></svg><b id=b style=width:10px></b></div>
8 8 300 150 | 308 8 45 150 | <div style=display:flex;width:400px><svg id=a></svg><b id=b style=width:45px></b></div>
8 8 355 177.5 | 363 8 45 177.5 | <div style=display:flex;width:400px><svg id=a viewBox='0 0 40 20' style=flex:1></svg><b id=b style=width:45px></b></div>
8 8 400 200 | 408 8 0 200 | <div style=display:flex;width:400px><svg id=a viewBox='0 0 40 20' style=flex:none></svg><b id=b style=width:45px></b></div>
8 8 80 40 | 88 8 45 40 | <div style=display:flex;width:400px><svg id=a viewBox='0 0 40 20' style='flex:0 0 80px'></svg><b id=b style=width:45px></b></div>
8 8 100 50 | 108 8 45 50 | <div style=display:flex;width:400px><svg id=a viewBox='0 0 40 20' style=max-width:100px></svg><b id=b style=width:45px></b></div>
18 18 380 190 | - | <div style=display:flex;width:400px><svg id=a viewBox='0 0 40 20' style=margin:10px></svg></div>
8 8 400 210 | - | <div style=display:flex;width:400px><svg id=a viewBox='0 0 40 20' style=padding:10px></svg></div>
8 8 200 100 | 208 8 200 100 | <div style=display:flex;width:400px><svg id=a viewBox='0 0 40 20'></svg><svg id=b viewBox='0 0 40 20'></svg></div>
8 8 400 200 | 8 208 20 20 | <div style=display:flex;width:400px;flex-wrap:wrap><svg id=a viewBox='0 0 40 20'></svg><svg id=b width=20 height=20></svg></div>
8 8 16 16 | 24 8 384 16 | <div style=display:flex;width:400px><svg id=a width=1em height=1em viewBox='0 0 40 20' style=flex-shrink:0></svg><b id=b style=width:500px></b></div>
8 8 400 200 | 8 8 400 200 | <div id=b style=display:flex;flex-direction:column;width:400px><svg id=a viewBox='0 0 40 20'></svg></div>
8 8 400 200 | 8 8 400 200 | <div id=b style=display:flex;flex-direction:column;width:400px;align-items:center><svg id=a viewBox='0 0 40 20'></svg></div>
18 18 380 190 | 8 8 400 210 | <div id=b style=display:flex;flex-direction:column;width:400px;align-items:center><svg id=a viewBox='0 0 40 20' style=margin:10px></svg></div>
8 8 100 50 | 8 8 400 50 | <div id=b style=display:flex;flex-direction:column;width:400px;align-items:flex-start><svg id=a viewBox='0 0 40 20' style=max-width:100px></svg></div>
8 8 400 100 | 8 8 400 100 | <div id=b style=display:flex;flex-direction:column;width:400px;height:100px><svg id=a viewBox='0 0 40 20'></svg></div>
108 8 200 100 | 8 8 400 100 | <div id=b style=display:flex;flex-direction:column;width:400px;height:100px;align-items:center><svg id=a viewBox='0 0 40 20'></svg></div>
8 8 20 20 | 8 8 400 20 | <div id=b style=display:flex;flex-direction:column;width:400px><svg id=a width=20 height=20></svg></div>
8 23 0 0 | 8 23 0 0 | <div id=b style=display:inline-flex><svg id=a viewBox='0 0 40 20'></svg></div>
8 11.75 22.5 11.25 | 8 11.75 45 11.25 | <div id=b style=display:inline-flex><svg id=a viewBox='0 0 40 20'></svg><b style=width:45px></b></div>
8 8 20 20 | 8 8 65 20 | <div id=b style=display:inline-flex><svg id=a width=20 height=20></svg><b style=width:45px></b></div>
8 8 120 60 | 8 8 120 60 | <div id=b style=display:inline-flex;height:60px><svg id=a viewBox='0 0 40 20'></svg></div>
8 8 20 20 | 8 8 20 60 | <div id=b style=display:inline-flex;height:60px><svg id=a width=20 height=20></svg></div>
8 8 45 22.5 | 8 8 45 22.5 | <div id=b style=display:inline-flex;flex-direction:column><svg id=a viewBox='0 0 40 20'></svg><b style=width:45px></b></div>
8 8 300 150 | 8 8 300 150 | <div style=float:left;display:flex id=b><svg id=a width=100% viewBox='0 0 40 20'></svg></div>
8 23 0 0 | 8 8 0 19 | <div style=display:flex;width:400px><div id=b><svg id=a viewBox='0 0 40 20'></svg></div></div>
8 8 400 200 | 8 8 400 204 | <div style=display:flex;width:400px><div id=b style=flex:1><svg id=a viewBox='0 0 40 20'></svg></div></div>
# Quirks mode.
8 8 192 142 | - | quirks:<svg id=a width=50% height=50% viewBox='0 0 40 20'></svg>
8 8 284 142 | - | quirks:<div><svg id=a height=50% viewBox='0 0 40 20'></svg></div>
8 8 384 192 | - | quirks:<div><svg id=a viewBox='0 0 40 20' style=max-height:50%></svg></div>
8 8 0 0 | 8 8 0 0 | quirks:<div id=b style=float:left><svg id=a viewBox='0 0 40 20' style=max-height:50%></svg></div>
11 11 20 20 | 10 10 22 22 | quirks:<table><tr><td id=b><svg id=a width=20 height=20></svg></table>
8 8 50 25 | - | quirks:<div style=width:200px><svg id=a viewBox='0 0 40 20' style=width:50></svg></div>
# Values of an attribute.
8 8 384 20 | - | <svg id=a width='' height=20 viewBox='0 0 20 20'></svg>
8 8 384 20 | - | <svg id=a width=abc height=20 viewBox='0 0 20 20'></svg>
8 8 20 20 | - | <svg id=a width=-5 height=20 viewBox='0 0 20 20'></svg>
8 8 0 20 | - | <svg id=a width=0 height=20 viewBox='0 0 20 20'></svg>
8 8 0 20 | - | <svg id=a width=-0 height=20 viewBox='0 0 20 20'></svg>
8 8 30 20 | - | <svg id=a width=' 30 ' height=20 viewBox='0 0 20 20'></svg>
8 8 30 20 | - | <svg id=a width=+30 height=20 viewBox='0 0 20 20'></svg>
8 8 30 20 | - | <svg id=a width=30PX height=20 viewBox='0 0 20 20'></svg>
8 8 10 20 | - | <svg id=a width=1e1 height=20 viewBox='0 0 20 20'></svg>
8 8 50 20 | - | <svg id=a width=.5e2px height=20 viewBox='0 0 20 20'></svg>
8 8 96 20 | - | <svg id=a width=1in height=20 viewBox='0 0 20 20'></svg>
8 8 37.781 20 | - | <svg id=a width=1cm height=20 viewBox='0 0 20 20'></svg>
8 8 40 20 | - | <svg id=a width=10vw height=20 viewBox='0 0 20 20'></svg>
8 8 15 20 | - | <svg id=a width='calc(10px + 5px)' height=20 viewBox='0 0 20 20'></svg>
8 8 15 20 | - | <svg id=a width='calc(10 + 5)' height=20 viewBox='0 0 20 20'></svg>
8 8 20 20 | - | <svg id=a width='calc(5px - 10px)' height=20 viewBox='0 0 20 20'></svg>
8 8 20 20 | - | <svg id=a width='calc(5px - 10px)' height=20 viewBox='0 0 20 20' style=width:auto></svg>
8 8 30 20 | - | <svg id=a width='min(30px, 50px)' height=20 viewBox='0 0 20 20'></svg>
8 8 384 20 | - | <svg id=a width='30 px' height=20 viewBox='0 0 20 20'></svg>
8 8 384 20 | - | <svg id=a width='30;' height=20 viewBox='0 0 20 20'></svg>
8 8 384 20 | - | <svg id=a width='30px;position:fixed' height=20 viewBox='0 0 20 20'></svg>
8 8 40 20 | - | <svg id=a width='30px !important' height=20 viewBox='0 0 20 20' style=width:40px></svg>
8 8 30 20 | - | <svg id=a width='30/**/' height=20 viewBox='0 0 20 20'></svg>
8 8 384 20 | - | <svg id=a width='30 40' height=20 viewBox='0 0 20 20'></svg>
8 8 384 20 | - | <svg id=a width='3foo' height=20 viewBox='0 0 20 20'></svg>
8 8 384 20 | - | <svg id=a width=auto height=20 viewBox='0 0 20 20'></svg>
8 8 384 20 | - | <svg id=a width=inherit height=20 viewBox='0 0 20 20'></svg>
8 8 384 20 | - | <svg id=a width=initial height=20 viewBox='0 0 20 20'></svg>
8 8 384 20 | - | <svg id=a width=max-content height=20 viewBox='0 0 20 20'></svg>
8 8 33.391 20.688 | - | <svg id=a width=33.4 height=20.7 viewBox='0 0 20 20'></svg>
8 8 384 192 | - | <svg id=a width=abc height=abc viewBox='0 0 40 20'></svg>
8 8 384 150 | - | <svg id=a width=abc height=abc></svg>
8 8 30 15 | - | <svg id=a width=30 height=abc viewBox='0 0 40 20'></svg>
8 8 384 192 | - | <svg id=a width=abc viewBox='0 0 40 20' style=width:auto></svg>
8 8 0 0 | - | <div style=font-size:0><svg id=a width=1em height=1em viewBox='0 0 40 20'></svg></div>
# Forms of a viewBox.
8 8 100 150 | - | <svg id=a width=100 viewBox='0 0 0 0'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox='0 0 40 0'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox='0 0 -1 10'></svg>
8 8 100 50 | - | <svg id=a width=100 viewBox='0,0,40,20'></svg>
8 8 100 50 | - | <svg id=a width=100 viewBox='0 , 0 , 40 , 20'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox='0 0 40'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox='0 0 40 20 5'></svg>
8 8 100 50 | - | <svg id=a width=100 viewBox=' 0 0 40 20 '></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox='0 0 40 20,'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox=',0 0 40 20'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox='0 0 40 20;'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox='0 0 40 20px'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox='0,,0 40 20'></svg>
8 8 100 50 | - | <svg id=a width=100 viewBox='0-5 40 20'></svg>
8 8 100 50 | - | <svg id=a width=100 viewBox='-1.5.5 40 20'></svg>
8 8 100 50 | - | <svg id=a width=100 viewBox='0 0 +40 20'></svg>
8 8 100 50 | - | <svg id=a width=100 viewBox='0 0 .4e2 2e1'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox='0 0 40. 20'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox='0 0 40e 20'></svg>
8 8 100 50 | - | <svg id=a width=100 viewBox='0 0 4e37 2e37'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox='0 0 1e40 1'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox='1e40 0 40 20'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox='0 0 1e-40 1e-40'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox='0 0 1e-38 1e38'></svg>
8 23 100 0 | - | <svg id=a width=100 viewBox='0 0 40 1e-3'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox='0 0 inf 1'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox='0 0 nan 1'></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox=none></svg>
8 8 100 150 | - | <svg id=a width=100 viewBox=''></svg>
8 8 300 150 | - | <svg id=a viewBox='0 0 40 0'></svg>
8 8 384 128 | - | <svg id=a viewBox='0 0 0.3 0.1'></svg>
# The display, and what is in it.
- | - | <svg id=a width=20 height=20 style=display:none></svg>
8 8 20 20 | 8 44 384 0 | <svg id=a width=20 height=20 style=display:flex></svg><p id=b>
8 8 20 20 | - | <svg id=a width=20 height=20 x=5 y=5></svg>
8 8 20 20 | 8 48 384 19 | <svg id=a width=20 height=20><p id=b>x</p></svg>
8 8 50 50 | 8 58 384 5 | <svg id=a width=50 height=50 style=display:block;height:50px></svg><p id=b style=margin:0;height:5px>
178 52 44 44 | 8 16 384 30 | <p id=b style=height:30px>x</p><svg id=a width=44 height=44 style='display:block;margin:-10px auto 0'></svg>
48 25 20 20 | 8 16 384 33 | <ul id=b><li style='list-style:none;height:9px'></li><li><svg id=a width=20 height=20></svg></ul>
8 8 20 20 | 8 8 20 20 | <button id=b style=padding:0;border:0><svg id=a width=20 height=20 viewBox='0 0 40 20' style=display:block></svg></button>
# Fractions
8 8 100 61.969 | - | <svg id=a width=33.4 height=20.7 style=width:100px;height:auto></svg>
8 8 33.391 20.703 | - | <svg id=a width=33.4 height=20.7 style=width:auto;height:auto></svg>
8 8 100 20 | - | <svg id=a width=1e-45 height=20 style=width:100px;height:auto></svg>
8 8 100 200000 | - | <svg id=a width=0.01 height=20 style=width:100px;height:auto></svg>
8 8 50 116.656 | - | <svg id=a width=3 height=7 style=width:50px;height:auto></svg>
8 8 50 116.656 | - | <svg id=a width=50 viewBox='0 0 3 7'></svg>
8 8 21.422 50 | - | <svg id=a height=50 viewBox='0 0 3 7'></svg>
8 8 14.297 33.391 | - | <svg id=a height=33.4 viewBox='0 0 3 7' style=height:auto></svg>
8 8 384 896 | - | <svg id=a viewBox='0 0 3 7'></svg>
8 8 384 20 | - | <svg id=a width=30px!important height=20></svg>
8 8 384 20 | - | <svg id=a width='30px !important' height=20></svg>
8 8 28.344 20 | - | <svg id=a width=30Q height=20></svg>
8 8 30 20 | - | <svg id=a width=10vmin height=20></svg>
8 8 300 150 | - | <svg id=a width='' height='' style=width:auto;height:auto></svg>
8 8 384 192 | - | <svg id=a width='' height='' viewBox='0 0 40 20' style=width:auto;height:auto></svg>
8 8 0 20 | - | <svg id=a width=-5 height=20 style=width:auto;height:auto></svg>
8 23 0 0 | - | <svg id=a width=-5 height=-5></svg>
8 8 0 150 | - | <svg id=a width=-5px></svg>
8 8 0 150 | - | <svg id=a width=-5></svg>
8 23 300 0 | - | <svg id=a height=-5></svg>
8 23 0 0 | - | <svg id=a height=-5 viewBox='0 0 40 20'></svg>
8 23 0 0 | - | <svg id=a width=-5 viewBox='0 0 40 20'></svg>
8 8 0 20 | - | <svg id=a width='calc(1em - 20px)' height=20></svg>
8 23 0 0 | - | <svg id=a width=0 height=0 viewBox='0 0 40 20' style=height:auto></svg>
# Floats beside
108 10 274 137 | - | <div style=float:left;width:100px;height:50px></div><svg id=a viewBox='0 0 40 20' style=display:block;margin:10px></svg>
108 8 284 142 | - | <div style=float:left;width:100px;height:50px></div><svg id=a viewBox='0 0 40 20' style='display:block;margin:0 auto'></svg>
108 8 284 142 | - | <div style=float:left;width:100px;height:50px></div><svg id=a viewBox='0 0 40 20' style='display:block;max-width:300px;margin:0 auto'></svg>
8 58 384 192 | - | <div style=float:left;width:100px;height:50px></div><svg id=a viewBox='0 0 40 20' style=display:block;min-width:300px></svg>
8 58 384 192 | - | <div style=float:left;width:100px;height:50px></div><svg id=a viewBox='0 0 40 20' style=display:block;clear:left></svg>
108 8 284 152 | - | <div style=float:left;width:100px;height:50px></div><svg id=a viewBox='0 0 40 20' style=display:block;padding:10px></svg>
108 8 192 96 | - | <div style=float:left;width:100px;height:50px></div><svg id=a width=50% viewBox='0 0 40 20' style=display:block></svg>
8 58 384 192 | - | <div style=float:left;width:100px;height:50px></div><svg id=a viewBox='0 0 40 20' style=float:left></svg>
8 58 384 192 | - | <div style=float:left;width:100px;height:50px></div><svg id=a width=100% viewBox='0 0 40 20' style=display:block></svg>
8 58 300 150 | - | <div style=float:left;width:100px;height:50px></div><svg id=a style=display:block></svg>
108 8 204 102 | - | <div style=float:left;width:100px;height:50px></div><div style=float:right;width:80px;height:20px></div><svg id=a viewBox='0 0 40 20' style=display:block></svg>
208 8 184 92 | - | <div style=float:left;width:100px;height:10px></div><div style=float:left;clear:left;width:200px;height:50px></div><svg id=a viewBox='0 0 40 20' style=display:block></svg>
108 8 284 142 | - | <div style=float:left;width:100px;height:50px></div><div><svg id=a viewBox='0 0 40 20' style=display:block></svg></div>
108 51 284 142 | - | <p style=height:5px>x</p><div style=float:left;width:100px;height:50px></div><svg id=a viewBox='0 0 40 20' style=display:block;margin-top:30px></svg>
# Centred
150 8 100 50 | - | <center><svg id=a viewBox='0 0 40 20' style=display:block;max-width:100px></svg></center>
292 8 100 50 | - | <div align=right><svg id=a viewBox='0 0 40 20' style=display:block;max-width:100px></svg></div>
18 8 384 192 | - | <svg id=a viewBox='0 0 40 20' style=display:block;position:relative;left:10px></svg>
-2 -2 404 202 | - | <svg id=a viewBox='0 0 40 20' style=display:block;margin:-10px></svg>
-2 -2 404 202 | - | <svg id=a viewBox='0 0 40 20' style=margin:-10px></svg>
8 8 384 192 | - | <svg id=a viewBox='0 0 40 20' style=display:block;width:auto;height:50%></svg>
258 8 0 0 | - | <div style=position:relative;width:400px;height:300px><svg id=a viewBox='0 0 40 20' style=position:absolute;left:250px;right:250px></svg></div>
58 8 200 100 | - | <div style=position:relative;width:400px;height:300px><svg id=a viewBox='0 0 40 20' style=position:absolute;left:50px;max-width:50%></svg></div>
58 8 350 195 | - | <div style=position:relative;width:400px;height:300px><svg id=a viewBox='0 0 40 20' style=position:absolute;left:50px;padding:5%></svg></div>
8 8 400 200 | - | <div style=position:relative;width:400px;height:300px;display:flex;justify-content:center><svg id=a viewBox='0 0 40 20' style=position:absolute></svg></div>
8 8 400 200 | - | <div style=position:relative;width:400px;height:300px><svg id=a viewBox='0 0 40 20' style=position:absolute;top:0;bottom:0></svg></div>
# Of the root, and of what is around.
8 8 20 10 | - | <html style=font-size:10px><svg id=a width=2rem height=1rem style=font-size:30px;width:auto;height:auto></svg>
8 8 20 20 | 8 8 20 20 | <div id=b style=display:inline-flex><svg id=a width=20 height=20 style='flex:1 1 0px'></svg></div>
8 8 10 20 | 8 8 10 20 | <div id=b style=display:inline-flex><svg id=a width=20 height=20 style='flex:0 0 10px'></svg></div>
8 8 10 20 | 8 8 10 20 | <div id=b style=display:inline-flex><svg id=a width=20 height=20 style='flex:0 1 10px'></svg></div>
8 8 20 20 | 8 8 20 20 | <div id=b style=display:inline-flex><svg id=a width=20 height=20 style='flex:0 1 10px;overflow:visible'></svg></div>
8 18 10 5 | 8 18 10 5 | <div id=b style=display:inline-flex><svg id=a viewBox='0 0 40 20' style='flex:0 0 10px'></svg></div>
11 11 300 150 | 10 10 302 156 | <table><tr><td id=b><svg id=a width=100% viewBox='0 0 40 20'></svg><td><p style=width:45px></table>
11 11 378 189 | 10 10 380 195 | <table style=width:100%><tr><td id=b><svg id=a width=100% viewBox='0 0 40 20'></svg></table>
11 11 187 93.5 | 10 10 189 99.5 | <table style=width:100%><tr><td id=b width=50%><svg id=a viewBox='0 0 40 20'></svg><td>&nbsp;</table>
11 11 188 94 | 10 10 2 96 | <table style=height:100px><tr><td id=b><svg id=a height=100% viewBox='0 0 40 20'></svg></table>
11 36 80 40 | 10 10 196 96 | <table style=height:100px;width:200px><tr><td id=b style=height:80px><svg id=a viewBox='0 0 40 20' style=max-height:50%></svg></table>
11 16 10 10 | 10 10 12 21 | <table><tr><td id=b><svg id=a height=50% viewBox='0 0 10 10' style=min-width:10px></svg></table>
8 8 100 50 | - | <div style=height:100px><svg id=a viewBox='0 0 40 20' style=max-height:50%></svg></div>
8 8 100 50 | - | <div style=height:100px><svg id=a viewBox='0 0 40 20' style=display:block;max-height:50%></svg></div>
292 8 100 50 | - | <div style=height:100px><svg id=a viewBox='0 0 40 20' style=float:right;max-height:50%></svg></div>
8 8 100 100 | - | <div style=width:100px;font-size:0><svg id=a viewBox='0 0 24 24'></svg></div>
8 8 100 100 | - | <div style=width:100px><svg id=a viewBox='0 0 24 24' style=border-radius:5px;border:1px+solid></svg></div>
8 8 20 10 | 8 8 20 10 | quirks:<div style=float:left id=b><svg id=a viewBox='0 0 40 20' style=max-height:50%;min-width:20px></svg></div>
8 8 384 192 | - | quirks:<div style=height:100px><p style=margin:0><svg id=a viewBox='0 0 40 20' style=max-height:50%></svg></p></div>
8 8 100 50 | - | quirks:<div style=height:100px;margin:0><b><svg id=a viewBox='0 0 40 20' style=max-height:50%></svg></b></div>
8 8 0 0 | 8 8 0 100 | quirks:<div style=float:left;height:100px id=b><svg id=a viewBox='0 0 40 20' style=max-height:50%></svg></div>
8 8 384 192 | - | quirks:<div style=height:100px><div><svg id=a viewBox='0 0 40 20' style=max-height:50%></svg></div></div>
108 8 100 50 | - | <div style=float:left;width:100px;height:50px></div><svg id=a viewBox='0 0 40 20' style=display:block;max-height:50px></svg>
8 58 384 192 | - | <div style=float:left;width:100px;height:50px></div><svg id=a viewBox='0 0 40 20' style=display:block;min-height:150px></svg>
8 8 60 30 | - | <div style=width:100px;border:1px+solid;position:relative><svg id=a viewBox='0 0 40 20' style=position:absolute;max-height:30px></svg></div>
8 8 30 20 | 38 8 30 20 | <svg id=a width=30 height=20></svg><svg id=b width=30 height=20></svg>
8 8 30 20 | 8 32 30 20 | <div style=width:50px><svg id=a width=30 height=20></svg><svg id=b width=30 height=20></svg></div>
8 8 50 150 | - | <svg id=a viewBox='0 0 1e-20 2e-20' style=width:50px></svg>
8 8 50 100 | - | <svg id=a width=50 viewBox='0 0 1e30 2e30'></svg>
8 8 50 80 | - | <svg id=a viewBox='0 0 1e-20 1e20' style=width:50px;max-height:80px></svg>
8 8 50 150 | - | <svg id=a viewBox='0 0 1e20 1e-20' style=width:50px;min-height:30px></svg>
8 8 50 100 | - | <svg id=a viewBox='0 0 1e-6 2e-6' style=width:50px></svg>
8 8 50 150 | - | <svg id=a viewBox='0 0 2e-7 4e-7' style=width:50px></svg>
# All replaced elements, with a basis.
8 8 304 54 | 8 8 304 54 | <div id=b style=display:inline-flex><iframe id=a height=50 style=overflow:hidden;flex-basis:30px></iframe></div>
8 8 300 50 | 8 8 300 50 | <div id=b style=display:inline-flex><object id=a height=50 style=overflow:hidden;flex-basis:30px></object></div>
8 8 300 50 | 8 8 300 50 | <div id=b style=display:inline-flex><embed id=a src=x height=50 style=overflow:hidden;flex-basis:30px></div>
8 8 30 50 | 8 8 30 50 | <div id=b style=display:inline-flex><video id=a height=50 style=overflow:hidden;flex-basis:30px></video></div>
8 18 30 5 | 8 18 30 5 | <div id=b style=display:inline-flex><canvas id=a height=50 style=overflow:hidden;flex-basis:30px></canvas></div>
8 8 30 54 | 8 8 30 54 | <div id=b style=display:inline-flex><audio id=a controls style=overflow:hidden;flex-basis:30px></audio></div>
8 8 30 50 | 8 8 30 50 | <div id=b style=display:inline-flex><svg id=a height=50 style=overflow:hidden;flex-basis:30px></svg></div>
8 8 304 54 | 8 8 304 54 | <div id=b style=display:inline-flex><iframe id=a height=50 style=flex-basis:30px></iframe></div>
8 8 300 50 | 8 8 300 50 | <div id=b style=display:inline-flex><object id=a height=50 style=flex-basis:30px></object></div>
8 8 300 50 | 8 8 300 50 | <div id=b style=display:inline-flex><embed id=a src=x height=50 style=flex-basis:30px></div>
8 8 300 50 | 8 8 300 50 | <div id=b style=display:inline-flex><video id=a height=50 style=flex-basis:30px></video></div>
8 8 300 50 | 8 8 300 50 | <div id=b style=display:inline-flex><canvas id=a height=50 style=flex-basis:30px></canvas></div>
8 8 300 50 | 8 8 300 50 | <div id=b style=display:inline-flex><svg id=a height=50 style=overflow:visible;flex-basis:30px></svg></div>
# They shrink.
8 8 304 54 | - | <div style=display:flex;width:100px><iframe id=a height=50 style=overflow:hidden></iframe></div>
8 8 300 50 | - | <div style=display:flex;width:100px><object id=a height=50 style=overflow:hidden></object></div>
8 8 300 50 | - | <div style=display:flex;width:100px><embed id=a src=x height=50 style=overflow:hidden></div>
8 8 100 50 | - | <div style=display:flex;width:100px><video id=a height=50 style=overflow:hidden></video></div>
8 8 100 16.656 | - | <div style=display:flex;width:100px><canvas id=a height=50 style=overflow:hidden></canvas></div>
8 8 100 54 | - | <div style=display:flex;width:100px><audio id=a controls style=overflow:hidden></audio></div>
8 8 0 54 | - | <div style=display:flex;width:100px><audio id=a controls style=overflow:hidden;width:auto></audio></div>
8 8 384 54 | - | <div style=display:flex;flex-direction:column;height:20px><iframe id=a height=50 style=overflow:hidden></iframe></div>
8 8 384 50 | - | <div style=display:flex;flex-direction:column;height:20px><object id=a height=50 style=overflow:hidden></object></div>
8 8 384 50 | - | <div style=display:flex;flex-direction:column;height:20px><embed id=a src=x height=50 style=overflow:hidden></div>
8 8 384 20 | - | <div style=display:flex;flex-direction:column;height:20px><video id=a height=50 style=overflow:hidden></video></div>
8 8 384 20 | - | <div style=display:flex;flex-direction:column;height:20px><canvas id=a height=50 style=overflow:hidden></canvas></div>
# A negative function sets no size only if it is negative whatever its units are.
8 8 20 60 | - | <div style=font-size:40px><svg id=a width='calc(1em - 20px)' height=30 style=height:60px></svg></div>
8 25 20 20 | - | <div style=font-size:40px><svg id=a width='calc(1em - 20px)' height=20 viewBox='0 0 20 20'></svg></div>
8 8 0 20 | - | <div style=font-size:10px><svg id=a width='calc(1em - 20px)' height=20 viewBox='0 0 20 20'></svg></div>
8 8 0 20 | - | <div style=font-size:10px><svg id=a width='calc(1em - 20px)' height=20></svg></div>
8 8 0 20 | - | <svg id=a width='calc(1em - 20px)' height=20 viewBox='0 0 20 20'></svg>
8 8 4 20 | - | <svg id=a width='calc(20px - 1em)' height=20 viewBox='0 0 20 20'></svg>
8 25 0 20 | - | <div style=font-size:40px><svg id=a width='calc(20px - 1em)' height=20 viewBox='0 0 20 20'></svg></div>
8 8 0 20 | - | <svg id=a width='calc(1px - 1vw)' height=20 viewBox='0 0 20 20'></svg>
8 8 0 20 | - | <svg id=a width='calc(1rem - 20px)' height=20 viewBox='0 0 20 20'></svg>
8 8 20 20 | - | <svg id=a width='calc(5px - 10px)' height=20 viewBox='0 0 20 20'></svg>
8 8 20 20 | - | <svg id=a width='calc(5% - 10%)' height=20 viewBox='0 0 20 20'></svg>
8 8 0 20 | - | <svg id=a width='calc(5px - 50%)' height=20 viewBox='0 0 20 20'></svg>
8 8 20 20 | - | <svg id=a width='calc(5 - 10)' height=20 viewBox='0 0 20 20'></svg>
8 8 20 20 | - | <svg id=a width=-1em height=20 viewBox='0 0 20 20'></svg>
8 8 20 20 | - | <svg id=a width=-5% height=20 viewBox='0 0 20 20'></svg>
8 8 0 60 | - | <svg id=a width='calc(5px - 10px)' height=30 style=height:60px></svg>
8 8 0 30 | - | <svg id=a width='calc(5px - 10px)' height=30></svg>
8 8 0 20 | - | <svg id=a width='min(1em, -5px)' height=20 viewBox='0 0 20 20'></svg>
8 8 0 20 | - | <svg id=a width='max(-1em, -5px)' height=20 viewBox='0 0 20 20'></svg>
8 8 0 20 | - | <svg id=a width='clamp(-9px, 1em, -5px)' height=20 viewBox='0 0 20 20'></svg>
8 8 0 20 | - | <svg id=a width='calc(-1em)' height=20 viewBox='0 0 20 20'></svg>
8 8 20 20 | - | <svg id=a width='min(3px, -5px)' height=20 viewBox='0 0 20 20'></svg>
8 8 0 20 | - | <svg id=a width='calc(0em - 5px)' height=20 viewBox='0 0 20 20'></svg>
# `hidden`.
8 8 50 30 | - | <svg id=a width=50 height=30 hidden></svg>
- | - | <svg id=a width=50 height=30 hidden style=display:none></svg>
- | - | <canvas id=a width=50 height=30 hidden></canvas>
8 8 50 30 | - | <svg id=a width=50 height=30 hidden=until-found></svg>
"##;

/// What is made of `-0.0` can have either sign, by the compiler.
#[test]
fn an_item_that_shrinks_to_nothing_has_no_sign() {
    let mut doc = parse(
        "<!DOCTYPE html><div style='display:flex;flex-direction:column;height:0;align-items:center'>\
         <svg id=a viewBox='0 0 40 20'></svg></div>",
    );
    let styled = style_page(&mut doc, &[], &Media::default());
    let tree = layout(&doc, &styled, Viewport::from_width(400.0), &ImageSizes::new(), &Fixed);
    let mut nodes = (0..doc.len()).map(NodeId::from_index);
    let node = nodes.find(|n| doc.get_attribute(*n, "id") == Some("a"));
    let r = tree.get(tree.box_for(node.unwrap()).unwrap()).dimensions.content;
    assert_eq!([r.width, r.height].map(f32::to_bits), [0, 0]);
}

#[test]
fn boxes_are_those_of_chrome() {
    let viewport = Viewport::from_width(400.0);
    let media = Media {
        width: viewport.width,
        height: viewport.height,
    };
    for case in PAGES
        .lines()
        .chain(SVG.lines())
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let parts: Vec<&str> = case.splitn(3, " | ").collect();
        let mut doc = match parts[2].strip_prefix("quirks:") {
            Some(page) => parse(page),
            None => parse(&format!("<!DOCTYPE html>{}", parts[2])),
        };
        let styled = style_page(&mut doc, &[], &media);
        let tree = layout(&doc, &styled, viewport, &ImageSizes::new(), &Fixed);
        for (id, want) in [("a", parts[0]), ("b", parts[1])] {
            let mut nodes = (0..doc.len()).map(NodeId::from_index);
            let node = nodes.find(|n| doc.get_attribute(*n, "id") == Some(id));
            let r = node.and_then(|n| tree.box_for(n));
            let r = r.map(|b| tree.get(b).dimensions.border_box());
            let Some(r) = r else {
                assert_eq!(want, "-", "{id}: {case}");
                continue;
            };
            let want: Vec<f32> = want.split(' ').map(|v| v.parse().unwrap()).collect();
            let got = [r.x, r.y, r.width, r.height];
            let near = got.iter().zip(&want).all(|(a, b)| (a - b).abs() < 0.02);
            assert!(near, "{id}: {got:?} in {case}");
        }
    }
}
