//! `vertical-align` of inline-level boxes. What is wanted was measured in Chrome 159, with DejaVu Sans
//! and with D2Coding for Hangul.

use starfish_css::parse_stylesheet;
use starfish_layout::{
    BoxKind, DefaultMeasurer, FontQuery, ImageSizes, LineMetrics, TextMeasurer, Viewport, layout,
};
use starfish_style::style_tree;

/// The metrics of the two fonts. The widths do not matter here.
struct TwoFaces;

impl TextMeasurer for TwoFaces {
    fn measure(&self, text: &str, font: &FontQuery) -> f32 {
        DefaultMeasurer.measure(text, font)
    }

    fn line_metrics(&self, font: &FontQuery) -> LineMetrics {
        LineMetrics {
            ascent: (font.size * 1901.0 / 2048.0).round(),
            descent: (font.size * 483.0 / 2048.0).round(),
            line_gap: 0.0,
            x_height: font.size * 1120.0 / 2048.0,
        }
    }

    fn fallback_metrics(&self, text: &str, font: &FontQuery) -> Option<LineMetrics> {
        let is_used = text.contains('\u{ac00}');
        is_used.then(|| LineMetrics {
            ascent: (font.size * 0.86).round(),
            descent: (font.size * 0.23).round(),
            line_gap: (font.size * 0.07).round(),
            x_height: 0.0,
        })
    }
}

const CSS: &str =
    "body{margin:0;font:16px/20px x;width:300px} b,i{font-weight:400;font-style:normal}
    .k{display:inline-block;width:10px;height:10px} .t{vertical-align:top} .m{vertical-align:middle}
    .o{vertical-align:bottom} .s{vertical-align:super} .d{vertical-align:sub} .g{background:#fdd}
    .n{display:inline-block} .f{float:left;width:200px}";

/// How high the lines of `html` are, and the tops of the texts, atomic boxes (`#`) and, after all others,
/// painted inline boxes (`~`).
fn tops(html: &str) -> String {
    let doc = starfish_html::parse(&format!("<!DOCTYPE html>{html}"));
    let styled = style_tree(&doc, &[parse_stylesheet(CSS)]);
    let view = Viewport::from_width(800.0);
    let tree = layout(&doc, &styled, view, &ImageSizes::new(), &TwoFaces);
    let (mut height, mut out, mut painted) = (0.0f32, String::new(), String::new());
    for id in tree.preorder() {
        let b = tree.get(id);
        let name = match b.kind {
            BoxKind::LineBox => {
                let line = b.dimensions.content;
                height = height.max(line.y + line.height);
                continue;
            }
            BoxKind::TextRun => b.text.as_deref().unwrap_or_default(),
            BoxKind::InlineBlock | BoxKind::Image => "#",
            BoxKind::InlineBox => {
                painted += &format!(" ~@{}", b.dimensions.content.y);
                continue;
            }
            _ => continue,
        };
        out += &format!(" {name}@{}", b.dimensions.content.y);
    }
    format!("{height}{out}{painted}")
}

fn check(cases: &[(&str, &str)]) {
    for (html, want) in cases {
        assert_eq!(tops(html), *want, "{html}");
    }
}

/// Going up from the container to the box around it did not end, and took all memory.
#[test]
fn a_line_ends_at_its_container() {
    let got = tops("<div>x<b class=s>t<i class=k></i></b></div>");
    // A third of the font size and 1, in 1/64 px.
    assert_eq!(got, "26.328125 x@6.328125 t@0 #@5");
}

#[test]
fn sup_raised_and_sub_lowered() {
    check(&[
        (
            "x<sup style='font-size:16px'>t</sup>",
            "26.328125 x@6.328125 t@0",
        ),
        (
            "x<sub style='font-size:16px'>t</sub>",
            "24.1875 x@0 t@4.1875",
        ),
        // By the font size around it, not its own.
        (
            "x<b class=s style='font-size:32px;line-height:0'>t</b>",
            "22.328125 x@2.328125 t@-19",
        ),
        (
            "x<i class='k d' style='font-size:40px'></i>",
            "20 x@0 #@9.1875",
        ),
        (
            "x<b style='vertical-align:5px'>t</b><b style='vertical-align:-0.3em'>u</b>",
            "29.796875 x@5 t@0 u@9.796875",
        ),
    ]);
}

#[test]
fn img_vertical_align_middle_centered_on_x_height() {
    check(&[
        ("x<img src=p.png class='k m'>", "20 x@0 #@5.5"),
        ("x<i class='k m' style='height:7.5px'></i>", "20 x@0 #@6.75"),
        ("x<b class=m>t</b>", "20.5 x@0 t@0.5"),
        // With what is in it.
        (
            "x<b class=m>t<i class=k style='height:50px'></i></b>",
            "55 x@17 t@35 #@0",
        ),
        // The height of an `x` is in whole pixels, if it is upright, from 8 to 52 px.
        (
            "<b style='font-size:7px'>x<i class='k m'></i></b>",
            "23 x@9 #@8.078125",
        ),
        (
            "<b style='font-size:14px'>x<i class='k m'></i></b>",
            "20 x@2 #@6",
        ),
        (
            "<b style='font-size:24px'>x<i class='k m'></i></b>",
            "23 x@-4 #@6",
        ),
        (
            "<b style='font-size:48px'>x<i class='k m'></i></b>",
            "32 x@-18 #@9",
        ),
        (
            "<b style='font-size:14px;font-style:italic'>x<i class='k m'></i></b>",
            "20 x@2 #@6.171875",
        ),
    ]);
}

#[test]
fn vertical_align_top_and_bottom_align_to_line_box() {
    check(&[
        ("x<i class='k t'></i><i class='k o'></i>", "20 x@0 #@0 #@10"),
        (
            "x<i class='k t'></i><i class='k o'></i><b style='line-height:40px'>u</b>",
            "40 x@10 #@0 #@30 u@10",
        ),
        // Higher than the rest: the line grows at the other end.
        ("x<i class='k t' style='height:60px'></i>", "60 x@0 #@0"),
        ("x<i class='k o' style='height:60px'></i>", "60 x@40 #@0"),
        // The highest one decides, and the first of two.
        (
            "x<i class='k t' style='height:60px'></i><i class='k o' style='height:70px'></i>",
            "70 x@50 #@0 #@0",
        ),
        (
            "x<i class='k o' style='height:60px'></i><i class='k t' style='height:70px'></i>",
            "70 x@0 #@10 #@0",
        ),
        (
            "x<i class='k o' style='height:60px'></i><i class='k t' style='height:60px'></i>",
            "60 x@40 #@0 #@0",
        ),
        (
            "x<b class=t style='line-height:60px'>t</b><b class=o style='line-height:50px'>u</b>",
            "60 x@0 t@20 u@25",
        ),
        // As high as before, but with another baseline.
        (
            "x<i class='k t' style='height:60px'></i><i class=k style='height:40px'></i>",
            "60 x@25 #@0 #@0",
        ),
        // In a box with it, and in one that is raised.
        (
            "x<b class=t>t<i class='k o' style='height:12px'></i></b><i class=k style='height:50px'></i>",
            "55 x@35 t@0 #@8 #@0",
        ),
        (
            "x<b class=o>t<b class=t style='line-height:30px'>u<i class='k o' style='height:40px'></i></b></b>",
            "40 x@20 t@0 u@15 #@0",
        ),
        (
            "x<b class=s>u<i class='k o' style='height:50px'></i></b>",
            "50 x@30 u@23.671875 #@-6.328125",
        ),
        (
            "x<b class=d>u<i class='k t' style='height:50px'></i></b>",
            "50 x@0 u@4.1875 #@4.1875",
        ),
        // It is that of the nearest box with either, not of the line.
        (
            "x<b class=t>t<b>u<i class='k o'></i></b></b><i class=k style='height:50px;vertical-align:-20px'></i>",
            "50 x@15 t@0 u@0 #@10 #@0",
        ),
        // Empty, and with margins.
        ("x<b class=t style='line-height:60px'></b>", "60 x@0"),
        (
            "x<i class='k t' style='margin:15px 0 25px'></i>",
            "50 x@0 #@15",
        ),
    ]);
}

#[test]
fn raised_box_makes_line_taller() {
    check(&[
        (
            "x<b style='vertical-align:20px'>t</b><br>y",
            "60 x@20 t@0 y@40",
        ),
        (
            "x<b style='vertical-align:-20px'>t</b><br>y",
            "60 x@0 t@20 y@40",
        ),
        (
            "x<b class=s style='line-height:0'>t</b><br>y",
            "40 x@0 t@-6.328125 y@20",
        ),
        // Only the lines that it is on.
        (
            "x<br><b class=s>t<br>u</b><br>y",
            "92.65625 x@0 t@20 u@46.328125 y@72.65625",
        ),
        (
            "<b class=t>t <i class=n style='width:250px;height:9px;vertical-align:-6px'></i>u<i class=k style='width:290px;height:40px'></i></b>",
            "66 t@0 #@12 u@0 #@21",
        ),
        (
            "x<b class=s>t<b class=s>u<br>v</b></b>w",
            "65.3125 x@12.65625 t@6.328125 u@0 v@32.65625 w@45.3125",
        ),
        // One is on the line even if nothing in it is.
        ("x<b class=s></b>y", "26.328125 x@6.328125 y@6.328125"),
        // Another face in it.
        (
            "x<b class=m style='line-height:normal;font-size:20px'>t\u{ac00}</b>",
            "25 x@2 t\u{ac00}@0",
        ),
        (
            "x<b class=t style='line-height:normal;font-size:20px'>t\u{ac00}</b>",
            "25 x@0 t\u{ac00}@0",
        ),
        // By that it does not fit beside a float.
        (
            "<u class=f style='height:22px'></u><u class=f style='height:9px;width:290px;clear:left'></u>x<b class=s>t</b>",
            "57.328125 x@37.328125 t@31",
        ),
        (
            "<u class=f style='height:22px'></u><u class=f style='height:9px;width:290px;clear:left'></u>x<b class=s></b>y",
            "57.328125 x@37.328125 y@37.328125",
        ),
        // On the next line it is not as high.
        (
            "<u class=f style='height:48px'></u><u class=f style='height:9px;width:290px;clear:left'></u>x<b class=s>t</b> eeeeeeeeee<br>z",
            "66.328125 x@6.328125 t@0 eeeeeeeeee@26.328125 z@46.328125",
        ),
    ]);
}

#[test]
fn nested_inline_ancestor_shifts_accumulate() {
    check(&[
        (
            "x<b class=s>t<b class=s>u</b></b>",
            "32.65625 x@12.65625 t@6.328125 u@0",
        ),
        (
            "x<b class=s>t<b class=d>u</b></b>y",
            "26.328125 x@6.328125 t@0 u@4.1875 y@6.328125",
        ),
        (
            "x<b class=d style='font-size:10px'>t<b class=d style='font-size:30px'>u</b></b>",
            "26.1875 x@0 t@10.1875 u@-5.8125",
        ),
        (
            "x<b class=t>t<b class=s>u</b></b>",
            "26.328125 x@0 t@6.328125 u@0",
        ),
        (
            "x<b class=o>t<b class=d>u</b></b>",
            "24.1875 x@4.1875 t@0 u@4.1875",
        ),
        (
            "x<b class=m>t<b style='vertical-align:20px'>u</b></b>",
            "40 x@9.5 t@20 u@0",
        ),
        (
            "x<b class=s><b><i class='k d'></i></b></b>",
            "26.328125 x@6.328125 #@9.1875",
        ),
        // What an inline-block has in its lines is its own.
        (
            "x<b class=s>t<i class=n>u<b class=t>v</b></i></b>",
            "26.328125 x@6.328125 t@0 #@0 u@0 v@0",
        ),
    ]);
}

#[test]
fn text_top_and_text_bottom() {
    check(&[
        (
            "x<i class=k style='vertical-align:text-top'></i>",
            "20 x@0 #@0",
        ),
        (
            "x<i class=k style='vertical-align:text-bottom'></i>",
            "20 x@0 #@9",
        ),
        // Of the font around it, not of the line height there.
        (
            "<b style='line-height:40px'>x<i class=k style='vertical-align:text-top'></i></b>",
            "40 x@10 #@10",
        ),
        (
            "<b style='line-height:40px'>x<i class=k style='vertical-align:text-bottom'></i></b>",
            "40 x@10 #@19",
        ),
        // The line height of the box counts, not its font.
        (
            "x<b style='vertical-align:text-top;font-size:10px'>t</b>",
            "20 x@0 t@4",
        ),
        (
            "x<b style='vertical-align:text-bottom;font-size:10px'>t</b>",
            "21 x@1 t@4",
        ),
        (
            "x<b style='vertical-align:text-top'>t<i class=k style='height:50px'></i></b>",
            "55 x@0 t@35 #@0",
        ),
        (
            "x<b style='vertical-align:text-bottom'>t<i class=k style='vertical-align:-30px'></i></b>",
            "46 x@26 t@0 #@35",
        ),
    ]);
}

#[test]
fn percentage_vertical_align_and_following_line_shift() {
    check(&[
        // Of the line height of the box itself.
        (
            "x<b style='vertical-align:50%;line-height:40px'>t</b><br>y",
            "70 x@30 t@10 y@50",
        ),
        (
            "x<b style='vertical-align:-35%'>t</b><br>y",
            "47 x@0 t@7 y@27",
        ),
        (
            "x<b style='vertical-align:50%;line-height:normal;font-size:20px'>t</b><br>y",
            "56 x@16 t@0 y@36",
        ),
        (
            "x<i class=k style='vertical-align:50%;line-height:40px'></i><br>y",
            "55 x@15 #@0 y@35",
        ),
        (
            "x<b style='vertical-align:calc(50% - 4px)'>t</b><br>y",
            "46 x@6 t@0 y@26",
        ),
    ]);
}

#[test]
fn inline_decoration_moves_with_vertical_align() {
    check(&[
        (
            "x<b class='g s'>t</b>y",
            "26.328125 x@6.328125 t@0 y@6.328125 ~@0",
        ),
        (
            "x<b class='g s'>t<b class='g d'>u</b></b>y",
            "26.328125 x@6.328125 t@0 u@4.1875 y@6.328125 ~@0 ~@4.1875",
        ),
        (
            "x<b class='g t' style='line-height:60px'>t</b>",
            "60 x@0 t@20 ~@20",
        ),
        (
            "x<b class='g s'></b>y",
            "26.328125 x@6.328125 y@6.328125 ~@0",
        ),
        // On another line it is where that line has it.
        (
            "x<b class='g t'>t<br><i class=k style='height:50px'></i>u</b>v",
            "75 x@0 t@0 #@20 u@55 v@20 ~@0 ~@55",
        ),
        (
            "x<b class='g t'>t<br><i class=k style='vertical-align:-20px'></i></b>v",
            "55 x@0 t@0 #@45 v@20 ~@0 ~@20",
        ),
        (
            "x<b class='g t'><i class=k style='height:50px'></i>t<br>u</b>v",
            "75 x@0 #@0 t@35 u@55 v@55 ~@35 ~@55",
        ),
    ]);
    // With `position: relative`, too.
    let got = tops("x<b class='g s' style='position:relative;top:3px'>t</b>");
    assert_eq!(got, "26.328125 x@6.328125 t@3 ~@3");
}

#[test]
fn a_block_that_clips_gives_its_bottom_edge_as_the_baseline() {
    check(&[
        (
            "x<i class=n><div style='overflow:hidden'>a</div></i>",
            "25 x@5 #@0 a@0",
        ),
        (
            "x<i class=n><div>b</div><div style='overflow:hidden;margin-bottom:7px'>a</div></i>",
            "52 x@32 #@0 b@0 a@20",
        ),
        (
            "x<i class=n><div>b</div><div style='overflow:hidden;height:9px'></div></i>",
            "34 x@14 #@0 b@0",
        ),
        (
            "x<i class=n><div style='overflow:hidden'>b</div><div>a</div></i>",
            "40 x@20 #@0 b@0 a@20",
        ),
        (
            "x<i class=n><div style='overflow:hidden;display:flex'>a</div></i>",
            "20 x@0 #@0 a@0",
        ),
        (
            "x<i class=n><div>b</div><table style='overflow:hidden;border-spacing:0'><tr><td style='padding:0'>a</table></i>",
            "40 x@0 #@0 b@0 a@20",
        ),
        (
            "x<i class=n><table style='overflow:hidden;border-spacing:0'><tr><td style='padding:0'>a</table></i>",
            "25 x@5 #@0 a@0",
        ),
    ]);
}
