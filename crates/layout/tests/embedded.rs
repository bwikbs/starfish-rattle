//! The room for `<iframe>`, `<video>`, `<canvas>`, `<embed>`, `<object>` and `<audio>`, with the numbers of Chrome 159 in a window of 400 x 300.

use starfish_dom::NodeId;
use starfish_html::parse;
use starfish_layout::{FontQuery, ImageSizes, LineMetrics, TextMeasurer, Viewport, layout};
use starfish_style::style_tree;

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
# Nothing of an <svg> is there yet.
- | - | <svg width=50 height=20><iframe id=a></iframe></svg>
- | - | <svg width=50 height=20><canvas id=a></canvas></svg>
- | - | <svg width=50 height=20><video id=a></video></svg>
- | - | <svg width=50 height=20><g><audio id=a controls></audio></g></svg>
- | - | <svg width=50 height=20><object id=a></object></svg>
"##;

#[test]
fn boxes_are_those_of_chrome() {
    for case in PAGES
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let parts: Vec<&str> = case.splitn(3, " | ").collect();
        let doc = match parts[2].strip_prefix("quirks:") {
            Some(page) => parse(page),
            None => parse(&format!("<!DOCTYPE html>{}", parts[2])),
        };
        let styled = style_tree(&doc, &[]);
        let viewport = Viewport::from_width(400.0);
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
