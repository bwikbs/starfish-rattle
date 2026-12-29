//! Quirks mode, with what Chrome 159 computes.

use starfish_css::parse_stylesheet;
use starfish_dom::NodeId;
use starfish_html::parse;
use starfish_style::*;

/// The style of the element `a`.
fn a(html: &str) -> ComputedStyle {
    let doc = parse(html);
    let css = html.split_once("<style>").and_then(|(_, s)| s.split_once("</style>"));
    let tree = style_tree(&doc, &[parse_stylesheet(css.map_or("", |(css, _)| css))]);
    let mut nodes = (0..doc.len()).map(NodeId::from_index);
    let a = nodes.find(|n| doc.get_attribute(*n, "id") == Some("a"));
    tree.computed(a.unwrap()).clone()
}

/// The value of the property without a doctype, and with `<!DOCTYPE html>`, and the page.
const PAGES: &str = r##"
# What a table does not take from around it; its color is that of <body>.
font-size: 16px | 30px | <div style=font-size:30px><table id=a>
font-size: 16px | 30px | <table style=font-size:30px><tr><td><table id=a>
font-size: 30px | 30px | <table style=font-size:30px id=a>
font-size: 30px | 30px | <div style='font-size:30px;display:table' id=a>
font-size: 16px | 30px | <div style=font-size:30px><table><tr><td id=a>
font-weight: 400 | 700 | <b><table id=a>
font-style: normal | italic | <i><table id=a>
line-height: normal | 50px | <div style=line-height:50px><table id=a>
white-space: normal | pre | <div style=white-space:pre><table id=a>
text-align: start | right | <div style=text-align:right><table id=a>
letter-spacing: 3px | 3px | <div style=letter-spacing:3px><table id=a>
font-size: 30px | 30px | <style>*{font-size:30px}</style><table id=a>
color: rgb(0, 0, 0) | rgb(255, 0, 0) | <div style=color:red><table id=a>
color: rgb(0, 0, 255) | rgb(255, 0, 0) | <body text=blue><div style=color:red><table id=a>
color: rgba(18, 52, 86, 0.47) | rgb(255, 0, 0) | <body style=color:#12345678><div style=color:red><table id=a>
color: rgb(0, 255, 0) | rgb(0, 255, 0) | <style>table{color:lime}</style><div style=color:red><table id=a>
color: rgb(0, 0, 0) | rgb(255, 0, 0) | <div style=color:red><table id=a color=lime><tr><td>
# Other rules of the browser's sheet.
margin-bottom: 16px | 0px | <form id=a>
margin-right: 3px | 0px | <img id=a align=left>
margin-left: 3px | 0px | <img id=a align=RIGHT>
margin-left: 0px | 0px | <img id=a align=left>
box-sizing: border-box | content-box | <input id=a>
box-sizing: border-box | content-box | <textarea id=a></textarea>
box-sizing: content-box | content-box | <input type=image id=a>
box-sizing: content-box | content-box | <input type=image id=a style=box-sizing:content-box>
# Lengths without a unit.
font-size: 20px | 16px | <p id=a style=font-size:20>
letter-spacing: 7px | normal | <p id=a style=letter-spacing:7>
border-spacing: 7px 8px | 2px 2px | <table id=a style='border-spacing:7 8'>
margin-left: 10px | 0px | <p id=a style='margin:7 8 9 10'>
margin-top: -7.5px | 16px | <p id=a style=margin-top:-7.5>
margin-top: 7px | 0px | <p id=a style='--v:7;margin-top:var(--v)'>
margin-top: 16px | 16px | <p id=a style=margin-top:calc(7)>
padding-top: 7px | 0px | <p id=a style='padding:7 8px'>
padding-left: 7px | 0px | <style>p{padding-left:7!important}</style><p id=a>
padding-left: 0px | 0px | <p id=a style=padding-left:-7>
border-top-width: 7px | 0px | <p id=a style='border:0 solid;border-width:7'>
border-left-width: 7px | 0px | <p id=a style='border:0 solid;border-left-width:7'>
border-top-width: 0px | 0px | <p id=a style='border:0 solid;border:7 solid'>
text-indent: 7px | 0px | <p id=a style=text-indent:7>
width: 7px | auto | <p id=a style=display:none;width:7>
height: 7px | auto | <p id=a style=display:none;height:7>
max-width: 7px | none | <p id=a style=max-width:7>
max-height: 7px | none | <p id=a style=max-height:7>
min-width: 7px | 0px | <p id=a style=min-width:7>
min-height: 7px | 0px | <p id=a style=min-height:7>
top: 7px | auto | <p id=a style=display:none;top:7>
right: 7px | auto | <p id=a style=display:none;right:7>
bottom: 7px | auto | <p id=a style=display:none;bottom:7>
left: 7px | auto | <p id=a style=display:none;left:7>
top: auto | auto | <p id=a style=display:none;inset:7>
vertical-align: 7px | baseline | <b id=a style=vertical-align:7>
column-gap: normal | normal | <p id=a style=column-gap:7>
border-top-left-radius: 0px | 0px | <p id=a style=border-radius:7>
font-size: 16px | 16px | <p id=a style='font:7 serif'>
line-height: 70px | 70px | <p id=a style='font-size:10px;line-height:7'>
# The unit of the browser's sheet is not for others.
margin-top: 0px | 0px | <div id=a style=margin-top:1__qem>
margin-top: 0px | 0px | <style>div{margin:calc(1__qem) 0}</style><div id=a>
# The case of ids and classes.
color: rgb(255, 0, 0) | rgb(0, 0, 0) | <style>.Foo{color:red}</style><p id=a class=fOO>
color: rgb(255, 0, 0) | rgb(0, 0, 0) | <style>#A{color:red}</style><p id=a>
color: rgb(255, 0, 0) | rgb(0, 0, 0) | <style>p#A.X{color:red}</style><p id=a class=x>
color: rgb(0, 0, 0) | rgb(255, 0, 0) | <style>p:not(.FOO){color:red}</style><p id=a class=foo>
color: rgb(0, 0, 0) | rgb(0, 0, 0) | <style>[class=FOO]{color:red}</style><p id=a class=foo>
color: rgb(0, 0, 0) | rgb(0, 0, 0) | <style>.É{color:red}</style><p id=a class=é>
"##;

#[test]
fn values_are_those_of_chrome() {
    for page in PAGES.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
        let (property, page) = page.split_once(": ").unwrap();
        let parts: Vec<&str> = page.splitn(3, " | ").collect();
        assert_eq!(value(&a(parts[2]), property), parts[0], "{property}: {}", parts[2]);
        assert_eq!(value(&a(&format!("<!DOCTYPE html>{}", parts[2])), property), parts[1], "{property}: standards {}", parts[2]);
    }
}

fn value(s: &ComputedStyle, property: &str) -> String {
    let px = |v: f32| format!("{v}px");
    let length = |l: Length, auto: &str| match l {
        Length::Px(v) => px(v),
        _ => auto.to_string(),
    };
    match property {
        "font-size" => px(s.font_size),
        "font-weight" => s.font_weight.0.to_string(),
        "font-style" => (if s.italic { "italic" } else { "normal" }).to_string(),
        "line-height" => match s.line_height {
            LineHeight::Normal => "normal".to_string(),
            LineHeight::Number(n) => px(n * s.font_size),
            LineHeight::Px(v) => px(v),
        },
        "white-space" => format!("{:?}", s.white_space).to_lowercase(),
        "text-align" => format!("{:?}", s.text_align).to_lowercase(),
        "box-sizing" => (if s.box_sizing == BoxSizing::BorderBox { "border-box" } else { "content-box" }).to_string(),
        "letter-spacing" if s.letter_spacing == 0.0 => "normal".to_string(),
        "letter-spacing" => px(s.letter_spacing),
        "border-spacing" => format!("{}px {}px", s.border_spacing[0], s.border_spacing[1]),
        "border-top-width" => px(s.border_top_width),
        "border-left-width" => px(s.border_left_width),
        "border-top-left-radius" => length(s.border_radius[0], ""),
        "margin-top" => length(s.margin_top, "auto"),
        "margin-right" => length(s.margin_right, "auto"),
        "margin-bottom" => length(s.margin_bottom, "auto"),
        "margin-left" => length(s.margin_left, "auto"),
        "padding-top" => length(s.padding_top, ""),
        "padding-left" => length(s.padding_left, ""),
        "text-indent" => length(s.text_indent, ""),
        "width" => length(s.width, "auto"),
        "height" => length(s.height, "auto"),
        "max-width" => length(s.max_width, "none"),
        "max-height" => length(s.max_height, "none"),
        // `auto`, which is 0 for Chrome.
        "min-width" => length(s.min_width, "0px"),
        "min-height" => length(s.min_height, "0px"),
        "top" => length(s.top, "auto"),
        "right" => length(s.right, "auto"),
        "bottom" => length(s.bottom, "auto"),
        "left" => length(s.left, "auto"),
        "column-gap" if s.column_gap == Length::Px(0.0) => "normal".to_string(),
        "vertical-align" => match s.vertical_align {
            VerticalAlign::Length(l) => length(l, ""),
            other => format!("{other:?}").to_lowercase(),
        },
        "color" => {
            let Rgba { r, g, b, a } = s.color;
            match a {
                255 => format!("rgb({r}, {g}, {b})"),
                a => format!("rgba({r}, {g}, {b}, {:.2})", f32::from(a) / 255.0),
            }
        }
        _ => panic!("{property}"),
    }
}
