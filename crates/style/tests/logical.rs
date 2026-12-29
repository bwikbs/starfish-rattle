//! Logical properties, `margin-inline` and others, with what Chrome 159 computes.

use starfish_css::parse_stylesheet;
use starfish_dom::NodeId;
use starfish_html::parse;
use starfish_style::*;

/// The properties, the values of the element `a` for them (from the top clockwise, `min` before `max`), and the page.
const PAGES: &str = r##"
# The last one in the cascade wins, whichever kind it is.
margin | 16px 5px 16px 3px | <p id=a style='margin-inline:3px 5px'>
margin | 16px 3px 16px 9px | <p id=a style='margin-inline:3px;margin-left:9px'>
margin | 16px 3px 16px 3px | <p id=a style='margin-left:9px;margin-inline:3px'>
margin | 1px 1px 1px 1px | <p id=a style='margin-inline-start:3px;margin:1px'>
margin | 1px 4px 1px 3px | <p id=a style='margin:1px;margin-inline-start:3px;margin-inline-end:4px'>
margin | 3px 1px 4px 1px | <p id=a style='margin:1px;margin-block-start:3px;margin-block-end:4px'>
margin | 3px 0px 5px 0px | <p id=a style='margin-block:3px 5px'>
margin | 10% 0px auto 0px | <p id=a style='margin-block:10% auto'>
margin | 16px 0px 16px 3px | <style>p{margin-inline-start:3px!important;margin-left:9px}</style><p id=a style=margin-left:1px>
margin | 16px 0px 16px 3px | <style>#a{margin-inline-start:3px}p{margin-left:9px}</style><p id=a>
margin | 0px 0px 0px 0px | <ul id=a style=margin-block:0>
# Values that are not valid change nothing.
margin | 16px 0px 16px 0px | <p id=a style='margin-inline:3px red'>
margin | 16px 0px 16px 0px | <p id=a style='margin-inline:3px 4px 5px'>
margin | 16px 0px 16px 0px | <p id=a style='margin-inline-start:3px 4px'>
margin | 16px 0px 16px 0px | <p id=a style='margin-block:'>
padding | 1px 1px 1px 1px | <p id=a style='padding:1px;padding-inline:-3px'>
padding | 1px 1px 1px 1px | <p id=a style='padding:1px;padding-block:auto'>
width | 1px 1px 1px 1px | <p id=a style='border:1px solid;border-inline-width:3px 4px 5px'>
width | 1px 1px 1px 1px | <p id=a style='border:1px solid;border-block-start-width:3px 4px'>
inset | 3px 3px 3px 3px | <p id=a style='inset:3px;inset:x'>
inset | 3px 3px 3px 3px | <p id=a style='inset:3px;inset-inline:1px x'>
# inherit, initial and var().
margin | 9px 2px 9px 4px | <div style='margin:1px 2px 3px 4px'><p id=a style='margin:9px;margin-inline:inherit'>
margin | 1px 9px 3px 9px | <div style='margin:1px 2px 3px 4px'><p id=a style='margin:9px;margin-block:inherit'>
margin | 9px 9px 0px 4px | <div style='margin:1px 2px 3px 4px'><p id=a style='margin:9px;margin-inline-start:inherit;margin-block-end:initial'>
margin | 16px 5px 16px 3px | <p id=a style='--a:3px 5px;margin-inline:var(--a)'>
margin | 9px 0px 9px 0px | <p id=a style='margin:9px;margin-inline:var(--b)'>
padding | 9px 2px 9px 4px | <div style='padding:1px 2px 3px 4px'><p id=a style='padding:9px;padding-inline:inherit'>
padding | 1px 9px 3px 9px | <div style='padding:1px 2px 3px 4px'><p id=a style='padding:9px;padding-block:inherit'>
inset | 9px 2px 9px 4px | <div style='inset:1px 2px 3px 4px'><p id=a style='inset:9px;inset-inline:inherit'>
inset | 1px 9px 3px 9px | <div style='inset:1px 2px 3px 4px'><p id=a style='inset:9px;inset-block:inherit'>
inset | 1px 2px 3px 4px | <div style='inset:1px 2px 3px 4px'><p id=a style='inset:inherit'>
width | 9px 2px 9px 4px | <div style='border:solid;border-width:1px 2px 3px 4px'><p id=a style='border:9px solid;border-inline-width:inherit'>
width | 1px 9px 3px 9px | <div style='border:solid;border-width:1px 2px 3px 4px'><p id=a style='border:9px solid;border-block:inherit'>
size | 7px 8px | <div style='width:7px;height:8px'><p id=a style='inline-size:inherit;block-size:inherit'>
# The other properties.
padding | 0px 5px 0px 3px | <p id=a style='padding-inline:3px 5px'>
padding | 3px 0px 5px 0px | <p id=a style='padding-block:3px 5px'>
padding | 3px 2px 4px 1px | <p id=a style='padding-inline-start:1px;padding-inline-end:2px;padding-block-start:3px;padding-block-end:4px'>
size | 30px 40px | <p id=a style='inline-size:30px;block-size:40px'>
size | 9px 40px | <p id=a style='inline-size:30px;width:9px;height:9px;block-size:40px'>
limits | 5px 6px 7px 8px | <p id=a style='min-inline-size:5px;max-inline-size:6px;min-block-size:7px;max-block-size:8px'>
inset | 1px 2px 3px 4px | <p id=a style='inset:1px 2px 3px 4px'>
inset | 1px 2px 1px 2px | <p id=a style='inset:1px 2px'>
inset | auto 2px auto 1px | <p id=a style='inset-inline:1px 2px'>
inset | 1px auto 2px auto | <p id=a style='inset-block:1px 2px'>
inset | 3px 2px 4px 1px | <p id=a style='inset-inline-start:1px;inset-inline-end:2px;inset-block-start:3px;inset-block-end:4px'>
width | 0px 2px 0px 2px | <p id=a style='border-inline:2px solid'>
width | 2px 0px 2px 0px | <p id=a style='border-block:2px solid'>
width | 3px 2px 4px 1px | <p id=a style='border-inline-start:1px solid;border-inline-end:2px solid;border-block-start:3px solid;border-block-end:4px solid'>
width | 1px 4px 1px 3px | <p id=a style='border:1px solid;border-inline-width:3px 4px'>
width | 3px 1px 4px 1px | <p id=a style='border:1px solid;border-block-width:3px 4px'>
width | 1px 1px 1px 0px | <p id=a style='border:1px solid;border-inline-style:none solid'>
width | 1px 1px 0px 1px | <p id=a style='border:1px solid;border-block-end-style:none'>
width | 0px 0px 0px 0px | <p id=a style='border-inline-start:2px solid red;border-left:0'>
width | 0px 0px 0px 2px | <p id=a style='border-left:0;border-inline-start:2px solid red'>
color | rgb(0,0,0) rgb(0,255,0) rgb(0,0,0) rgb(255,0,0) | <p id=a style='border:1px solid;border-inline-color:red lime'>
color | rgb(255,0,0) rgb(0,0,0) rgb(0,255,0) rgb(0,0,0) | <p id=a style='border:1px solid;border-block-color:red lime'>
color | rgb(0,0,0) rgb(255,0,0) rgb(0,0,0) rgb(0,0,0) | <p id=a style='border:1px solid;border-inline-end-color:red'>
# In quirks mode, too, lengths need a unit.
margin | 16px 0px 16px 0px | quirks:<p id=a style='margin-inline:3;margin-block-start:4'>
padding | 0px 0px 0px 0px | quirks:<p id=a style='padding-block:3'>
width | 1px 1px 1px 1px | quirks:<p id=a style='border:1px solid;border-inline-width:3;border-block-end-width:3'>
size | auto auto | quirks:<p id=a style='inline-size:30;block-size:40'>
inset | auto auto auto auto | quirks:<p id=a style='inset-inline:3;inset-block-start:3'>
"##;

#[test]
fn values_are_those_of_chrome() {
    for case in PAGES.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
        let parts: Vec<&str> = case.splitn(3, " | ").collect();
        let page = match parts[2].strip_prefix("quirks:") {
            Some(page) => page.to_string(),
            None => format!("<!DOCTYPE html>{}", parts[2]),
        };
        assert_eq!(values(&style_of_a(&page), parts[0]), parts[1], "{case}");
    }
}

fn style_of_a(html: &str) -> ComputedStyle {
    let doc = parse(html);
    let css = html.split_once("<style>").and_then(|(_, s)| s.split_once("</style>"));
    let tree = style_tree(&doc, &[parse_stylesheet(css.map_or("", |(css, _)| css))]);
    let mut nodes = (0..doc.len()).map(NodeId::from_index);
    let a = nodes.find(|n| doc.get_attribute(*n, "id") == Some("a"));
    tree.computed(a.unwrap()).clone()
}

fn values(s: &ComputedStyle, kind: &str) -> String {
    let lengths = |lengths: &[Length]| -> Vec<String> {
        let one = |l: &Length| match l {
            Length::Px(v) => format!("{v}px"),
            Length::Percent(v) => format!("{v}%"),
            _ => "auto".to_string(),
        };
        lengths.iter().map(one).collect()
    };
    let values = match kind {
        "margin" => lengths(&[s.margin_top, s.margin_right, s.margin_bottom, s.margin_left]),
        "padding" => lengths(&[s.padding_top, s.padding_right, s.padding_bottom, s.padding_left]),
        "inset" => lengths(&[s.top, s.right, s.bottom, s.left]),
        "size" => lengths(&[s.width, s.height]),
        "limits" => lengths(&[s.min_width, s.max_width, s.min_height, s.max_height]),
        "width" => lengths(
            &[s.border_top_width, s.border_right_width, s.border_bottom_width, s.border_left_width].map(Length::Px),
        ),
        "color" => s.border_color.iter().map(|c| format!("rgb({},{},{})", c.r, c.g, c.b)).collect(),
        _ => panic!("{kind}"),
    };
    values.join(" ")
}
