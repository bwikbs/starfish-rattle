//! The stages of the pipeline as text, to compare two builds of the engine, or one with starfish-rs.
//! Fields are separated by spaces. An `f32` is the 8 hex digits of its bits, and a text is the hex of its UTF-8.

use starfish_dom::Document;
use starfish_font::FontSpec;
use starfish_layout::{BoxTree, Rect, Viewport, layout};
use starfish_paint::{Corners, FontMeasurer, ImageStore, PaintCmd, build_display_list};
use starfish_style::{
    AlignItems, AlignSelf, ComputedStyle, GradientLine, JustifyContent, Length, LineHeight, LinearGradient, Rgba, StyledTree,
    VerticalAlign,
};

use crate::{FontDb, Loader, image_size, load_images, load_page_fonts, style_page};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DumpStage { Dom, Style, Layout, Display }

/// One stage of rendering a page, with the arguments of `render`. Every line ends with a newline.
pub fn dump(
    stage: DumpStage,
    html: &str,
    css: Option<&str>,
    viewport_width: f32,
    mut loader: Option<&mut Loader>,
    fonts: &mut FontDb,
) -> String {
    let (doc, styled, images, faces) = style_page(html, css, viewport_width, loader.as_deref_mut());
    match stage {
        DumpStage::Dom => return doc.serialize(doc.root()) + "\n",
        DumpStage::Style => return dump_styles(&doc, &styled),
        DumpStage::Layout | DumpStage::Display => {}
    }
    let images = load_images(&doc, images, loader.as_deref_mut());
    load_page_fonts(&doc, &styled, faces, loader, fonts);
    let tree = layout(&doc, &styled, Viewport::from_width(viewport_width), &images.sizes(), &FontMeasurer(fonts));
    if stage == DumpStage::Layout {
        return dump_boxes(&tree);
    }
    let (width, height) = image_size(viewport_width, &tree);
    let canvas = (width as f32, height as f32);
    dump_commands(&build_display_list(&tree, &doc, &styled, fonts, &images, canvas), &images)
}

/// `S <node> <tag> <property>=<value>..`, by node index.
fn dump_styles(doc: &Document, styled: &StyledTree) -> String {
    let mut out = String::new();
    for i in 0..doc.len() {
        let id = starfish_dom::NodeId::from_index(i);
        if let (Some(tag), Some(style)) = (doc.tag_name(id), styled.get(id)) {
            out.push_str(&format!("S {i} {tag} {}\n", style_fields(style)));
        }
    }
    out
}

// `custom` is not here: its text can be long, and that of all ancestors is in each element.
fn style_fields(s: &ComputedStyle) -> String {
    let families: Vec<String> = s.font_family.iter().map(|f| text(f)).collect();
    let line_height = match s.line_height {
        LineHeight::Normal => "normal".to_string(),
        LineHeight::Number(n) => format!("{}em", bits(n)),
        LineHeight::Px(px) => format!("{}px", bits(px)),
    };
    let vertical_align = match s.vertical_align {
        VerticalAlign::Length(l) => length(l),
        word => format!("{word:?}"),
    };
    let shadow = s.box_shadow.as_deref().map(|b| {
        let sizes = [b.offset_x, b.offset_y, b.blur, b.spread].map(bits).join(",");
        format!("{sizes},{}", color(b.color))
    });
    let decorations: Option<Vec<String>> = s.decorations.as_deref().map(|all| {
        all.iter().map(|d| format!("{:?}/{}/{}", d.line, color(d.color), bits(d.font_size))).collect()
    });
    // These are told only if there is one, so that the lists of pages without it are what they were.
    let order = if s.order == 0 { String::new() } else { format!(" order={}", s.order) };
    let grid = s.grid.as_ref().map_or(String::new(), |g| format!(" grid={g:?}").replace(", ", ",").replace(": ", ":"));
    let aligned = (s.align_content, s.justify_items, s.justify_self);
    let aligned = if aligned == (JustifyContent::Normal, AlignItems::Stretch, AlignSelf::Auto) {
        String::new()
    } else {
        format!(" align-content={:?} justify-items={:?} justify-self={:?}", aligned.0, aligned.1, aligned.2)
    };
    // What it is in a flex container.
    let justify = if s.justify_content == JustifyContent::Normal { JustifyContent::FlexStart } else { s.justify_content };
    let translate = s.translate().map_or(String::new(), |[x, y]| format!(" translate={},{}", length(x), length(y)));
    [
        format!("display={:?}", s.display),
        format!("width={} height={}", length(s.width), length(s.height)),
        format!("box-sizing={:?} min={},{}", s.box_sizing, length(s.min_width), length(s.min_height)),
        format!("max={},{}", length(s.max_width), length(s.max_height)),
        format!("position={:?} float={:?} clear={:?}", s.position, s.float, s.clear),
        format!("inset={}", sides([s.top, s.right, s.bottom, s.left].map(length))),
        format!("flex-direction={:?} flex-wrap={:?}", s.flex_direction, s.flex_wrap),
        format!("justify-content={justify:?} align-items={:?}", s.align_items),
        format!("align-self={:?}", s.align_self),
        format!("flex={},{},{}", bits(s.flex_grow), bits(s.flex_shrink), length(s.flex_basis)),
        format!("gap={},{}", length(s.row_gap), length(s.column_gap)),
        format!("margin={}", sides([s.margin_top, s.margin_right, s.margin_bottom, s.margin_left].map(length))),
        format!("padding={}", sides([s.padding_top, s.padding_right, s.padding_bottom, s.padding_left].map(length))),
        format!(
            "border={}",
            sides([s.border_top_width, s.border_right_width, s.border_bottom_width, s.border_left_width].map(bits))
        ),
        format!("border-style={}", sides(s.border_style.map(|line| format!("{line:?}")))),
        format!("border-color={}", sides(s.border_color.map(color))),
        format!("color={} background-color={}", color(s.color), color(s.background_color)),
        format!("background-image={}", s.background_image.as_deref().map_or("none".to_string(), gradient)),
        format!("border-radius={}", sides(s.border_radius.map(length))),
        format!("box-shadow={} opacity={}", shadow.unwrap_or("none".to_string()), bits(s.opacity)),
        format!("font-size={} font-weight={} line-height={line_height}", bits(s.font_size), s.font_weight.0),
        format!("text-align={:?} font-family={}", s.text_align, families.join(",")),
        format!("text-decoration-line={:?}", s.text_decoration_line),
        format!("decorations={}", decorations.map_or("none".to_string(), |all| all.join(","))),
        format!("list-style-type={:?}", s.list_style_type),
        format!("italic={} visible={} white-space={:?}", s.italic, s.visible, s.white_space),
        format!("text-transform={:?} word-break={:?}", s.text_transform, s.word_break),
        format!("overflow-wrap={:?} letter-spacing={}", s.overflow_wrap, bits(s.letter_spacing)),
        format!("text-indent={} vertical-align={vertical_align}", length(s.text_indent)),
        format!("z-index={} overflow={:?}", s.z_index.map_or("auto".to_string(), |z| z.to_string()), s.overflow),
        format!("table-fixed={} border-collapse={}", s.table_fixed, s.border_collapse),
        format!("border-spacing={}", s.border_spacing.map(bits).join(",")),
    ]
    .join(" ")
        + &order
        + &grid
        + &aligned
        + &translate
}

/// `B <depth> <kind> <x> <y> <width> <height> <text>` of the content areas, in pre-order.
fn dump_boxes(tree: &BoxTree) -> String {
    let mut out = String::new();
    let mut stack = vec![(tree.root(), 0_usize)];
    while let Some((id, depth)) = stack.pop() {
        let b = tree.get(id);
        let c = b.dimensions.content;
        let area = [c.x, c.y, c.width, c.height].map(bits).join(" ");
        out.push_str(&format!("B {depth} {:?} {area} {}\n", b.kind, text(b.text.as_deref().unwrap_or(""))));
        stack.extend(b.children.iter().rev().map(|&c| (c, depth + 1)));
    }
    out
}

/// A letter for the command, then its fields in the order of `PaintCmd`, but the color of `F`, `R`, `O` and
/// `T` near the end: docs/PLAN-M2.md 2.2. A gradient has the number of its stops before them, an image has its
/// corners only if one is round, a `Clip` is `C` with `-` for no rect, and a path is `V` with its clip, color, whether
/// it is `evenodd`, and the number of its lines before them.
fn dump_commands(cmds: &[PaintCmd], images: &ImageStore) -> String {
    let mut out = String::new();
    for cmd in cmds {
        let line = match cmd {
            PaintCmd::FillRect { rect: r, color: c } => format!("F {} {}", rect(r), color(*c)),
            PaintCmd::GlyphRun { origin, text: t, font, color: c, ascent } => format!(
                "{} {} {} {} {} {} {} {}",
                kind(font),
                bits(origin.0),
                bits(origin.1),
                bits(font.size),
                font.weight,
                bits(*ascent),
                color(*c),
                text(t)
            ),
            PaintCmd::FillRound { rect: r, corners: k, color: c } => {
                format!("R {} {} {}", rect(r), corners(k), color(*c))
            }
            PaintCmd::FillRing { outer, outer_corners, inner, inner_corners, color: c } => {
                let (outer_corners, inner_corners) = (corners(outer_corners), corners(inner_corners));
                format!("O {} {outer_corners} {} {inner_corners} {}", rect(outer), rect(inner), color(*c))
            }
            PaintCmd::FillPath { lines, even_odd, color: c, clip } => {
                let places: String = lines.iter().map(|l| format!(" {}", l.map(bits).join(" "))).collect();
                format!("V {} {} {} {}{places}", rect(clip), color(*c), *even_odd as u8, lines.len())
            }
            PaintCmd::Gradient { rect: r, corners: k, gradient: g } => {
                let mut line = format!("G {} {} {} {}", rect(r), corners(k), gradient_line(g.line), g.stops.len());
                for stop in &g.stops {
                    let place = match stop.pos {
                        None => "-".to_string(),
                        // Here 1 is all of the line.
                        Some(Length::Percent(v)) => length(Length::Percent(v / 100.0)),
                        Some(Length::Calc { percent, px }) => length(Length::Calc { percent: percent / 100.0, px }),
                        Some(l) => length(l),
                    };
                    line.push_str(&format!(" {} {place}", color(stop.color)));
                }
                line
            }
            PaintCmd::Shadow { rect: r, corners: k, color: c, blur, spread, offset } => {
                let sizes = [*blur, *spread, offset.0, offset.1].map(bits).join(" ");
                format!("S {} {} {} {sizes}", rect(r), corners(k), color(*c))
            }
            PaintCmd::Image { dest, corners: k, image } => {
                let image = images.get(*image);
                let round = if k.is_square() { String::new() } else { format!(" {}", corners(k)) };
                format!("I {} {} {}{round}", rect(dest), image.width(), image.height())
            }
            PaintCmd::Clip { rect: r, round } => {
                let round: String = round.iter().map(|(r, k)| format!(" {} {}", rect(r), corners(k))).collect();
                format!("C {}{round}", r.as_ref().map_or("-".to_string(), rect))
            }
            PaintCmd::PushLayer { opacity } => format!("L {}", bits(*opacity)),
            PaintCmd::PopLayer => "P".to_string(),
        };
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// `T`, or `U <mono> <italic> <letter-spacing>` for text that M1 did not have, with `+<groups>/<groups>` after the `U` for
/// the page's faces before and after the font of the system.
fn kind(font: &FontSpec) -> String {
    let (before, after) = font.families.groups();
    let list = |groups: &[u8]| groups.iter().map(u8::to_string).collect::<Vec<_>>().join(",");
    let page = if before.is_empty() && after.is_empty() { String::new() } else { format!("+{}/{}", list(before), list(after)) };
    if page.is_empty() && !font.families.mono && !font.italic && font.letter_spacing == 0.0 {
        return "T".to_string();
    }
    format!("U{page} {} {} {}", font.families.mono as u8, font.italic as u8, bits(font.letter_spacing))
}

fn rect(r: &Rect) -> String {
    [r.x, r.y, r.width, r.height].map(bits).join(" ")
}

fn corners(c: &Corners) -> String {
    format!("{} {}", c.x.map(bits).join(" "), c.y.map(bits).join(" "))
}

fn bits(v: f32) -> String {
    format!("{:08x}", v.to_bits())
}

fn length(l: Length) -> String {
    match l {
        Length::Px(v) => format!("{}px", bits(v)),
        Length::Percent(v) => format!("{}%", bits(v)),
        Length::Calc { percent, px } => format!("{}%+{}px", bits(percent), bits(px)),
        Length::Auto => "auto".to_string(),
    }
}

/// `<angle or corner>,<color>/<position>..`.
fn gradient(g: &LinearGradient) -> String {
    let mut out = gradient_line(g.line);
    for stop in &g.stops {
        out.push_str(&format!(",{}/{}", color(stop.color), stop.pos.map_or("-".to_string(), length)));
    }
    out
}

fn gradient_line(line: GradientLine) -> String {
    match line {
        GradientLine::Angle(degrees) => bits(degrees),
        GradientLine::Corner { right, bottom } => {
            format!("corner-{}{}", if bottom { "b" } else { "t" }, if right { "r" } else { "l" })
        }
    }
}

/// Top, right, bottom, left, or the corners from the top left on.
fn sides(values: [String; 4]) -> String {
    values.join(",")
}

fn color(c: Rgba) -> String {
    format!("{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a)
}

fn text(s: &str) -> String {
    if s.is_empty() {
        return "-".to_string();
    }
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FontPaths, load_fonts};
    use starfish_font::DEFAULT_REGULAR_PATH;

    const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/vectors/demo-display.txt");
    const DEMO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/examples/demo.html");

    fn dump_page(stage: DumpStage, html: &str) -> String {
        let mut fonts = load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, ..FontPaths::default() }).unwrap();
        dump(stage, html, None, 800.0, None, &mut fonts)
    }

    #[test]
    fn stages_of_a_small_page() {
        let html = "<!DOCTYPE html><style>body{margin:0;background:#010203}</style><body><p style=''>é</p>";
        assert_eq!(
            dump_page(DumpStage::Display, html),
            "F 00000000 00000000 44480000 424c0000 010203ff\n\
             T 00000000 41800000 41800000 400 41700000 000000ff c3a9\n"
        );
        let boxes = dump_page(DumpStage::Layout, html);
        assert!(boxes.starts_with("B 0 BlockContainer 00000000 "), "{boxes}");
        assert!(boxes.ends_with(" c3a9\n"), "{boxes}");
        let styles = dump_page(DumpStage::Style, html);
        assert!(styles.contains(" body display=Block "), "{styles}");
        assert!(styles.contains(" background-color=010203ff "), "{styles}");
        assert!(dump_page(DumpStage::Dom, html).ends_with(")\n"));
    }

    #[test]
    fn text_in_another_font_has_a_line_of_its_own() {
        let html = "<style>body{margin:0;font-family:monospace;font-size:16px}</style>\
                    <body>a<i>b</i><b style='font-family:serif;letter-spacing:2px'>c</b>";
        assert_eq!(
            dump_page(DumpStage::Display, html),
            "U 1 0 00000000 00000000 00000000 41800000 400 41700000 000000ff 61\n\
             U 1 1 00000000 411ce000 00000000 41800000 400 41700000 000000ff 62\n\
             U 0 0 40000000 419fb000 00000000 41800000 700 41700000 000000ff 63\n"
        );
    }

    #[test]
    fn a_style_has_all_its_fields() {
        let css = "p { box-sizing: border-box; min-width: 1px; max-height: 50%; position: fixed; top: 2px; right: 3px; left: 4px; \
                   clear: both; flex: 2 3 auto; gap: 1px 2px; opacity: .5; list-style: square; font-size: 1px; \
                   justify-content: center; align-self: end; text-decoration: underline overline }";
        let mut fonts = load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, ..FontPaths::default() }).unwrap();
        let styles = dump(DumpStage::Style, "<p>", Some(css), 800.0, None, &mut fonts);
        let p = styles.lines().find(|l| l.contains(" p ")).unwrap();
        for field in [
            "box-sizing=BorderBox min=3f800000px,auto max=auto,42480000%",
            "position=Fixed float=None clear=Both inset=40000000px,40400000px,auto,40800000px",
            "flex-direction=Row flex-wrap=Nowrap justify-content=Center align-items=Stretch align-self=FlexEnd",
            "flex=40000000,40400000,auto gap=3f800000px,40000000px",
            "background-image=none border-radius=00000000px,00000000px,00000000px,00000000px",
            "box-shadow=none opacity=3f000000",
            "text-decoration-line=TextDecorationLine(3) decorations=TextDecorationLine(3)/000000ff/3f800000",
            "list-style-type=Square",
        ] {
            assert!(p.contains(field), "{field}: {p}");
        }
        let mut s = ComputedStyle::initial();
        (s.italic, s.z_index, s.border_spacing) = (true, Some(-1), [1.0, 2.0]);
        s.vertical_align = VerticalAlign::Length(Length::Calc { percent: 1.0, px: 2.0 });
        s.border_color[1] = Rgba { r: 1, g: 2, b: 3, a: 4 };
        let fields = style_fields(&s);
        for field in [
            "border-style=None,None,None,None border-color=000000ff,01020304,000000ff,000000ff",
            "italic=true visible=true white-space=Normal text-transform=None word-break=Normal",
            "overflow-wrap=Normal letter-spacing=00000000",
            "text-indent=00000000px vertical-align=3f800000%+40000000px z-index=-1 overflow=Visible",
            "table-fixed=false border-collapse=false border-spacing=3f800000,40000000",
        ] {
            assert!(fields.contains(field), "{field}: {fields}");
        }
        assert!(style_fields(&ComputedStyle::initial()).contains("vertical-align=Baseline z-index=auto"));
        // Nothing new for a page without `order` and `transform`.
        assert!(style_fields(&s).ends_with(" border-spacing=3f800000,40000000"));
        let styles = dump(DumpStage::Style, "<p>", Some("p { transform: translate(1px, 2%); order: -3 }"), 800.0, None, &mut fonts);
        assert!(styles.ends_with(" order=-3 translate=3f800000px,40000000%\n"), "{styles}");
        s.justify_self = AlignSelf::Center;
        assert!(style_fields(&s).ends_with(" align-content=Normal justify-items=Stretch justify-self=Center"));
        let stop = |pos| starfish_style::GradientStop { color: Rgba { r: 1, g: 2, b: 3, a: 4 }, pos };
        let line = GradientLine::Corner { right: true, bottom: false };
        let g = LinearGradient { line, stops: vec![stop(None), stop(Some(Length::Px(1.0)))] };
        assert_eq!(gradient(&g), "corner-tr,01020304/-,01020304/3f800000px");
    }

    #[test]
    fn dumps_are_deterministic() {
        let html = std::fs::read_to_string(DEMO).unwrap();
        for stage in [DumpStage::Dom, DumpStage::Style, DumpStage::Layout, DumpStage::Display] {
            let first = dump_page(stage, &html);
            assert!(!first.is_empty());
            assert_eq!(first, dump_page(stage, &html));
        }
    }

    #[test]
    fn the_demo_has_the_display_list_of_its_vector() {
        let vectors = std::fs::read_to_string(VECTORS).unwrap();
        let expected: Vec<&str> = vectors.lines().filter(|l| !l.starts_with('#')).collect();
        let actual = dump_page(DumpStage::Display, &std::fs::read_to_string(DEMO).unwrap());
        assert_eq!(actual.lines().collect::<Vec<&str>>(), expected);
    }

    /// Chrome has it on one line, too: neither the width nor that of the text is as it is written.
    #[test]
    fn a_heading_that_just_fits() {
        let bold = Some(starfish_font::DEFAULT_BOLD_PATH);
        let mut fonts = load_fonts(&FontPaths { regular: DEFAULT_REGULAR_PATH, bold, ..FontPaths::default() }).unwrap();
        for (width, lines) in [("144.667px", 1), ("144.6px", 2)] {
            let html = format!("<!doctype html><h3 style='width:{width}'>The more city</h3>");
            let boxes = dump(DumpStage::Layout, &html, None, 800.0, None, &mut fonts);
            assert_eq!(boxes.matches("LineBox").count(), lines, "{width}: {boxes}");
        }
    }

    /// In 1/64 px, for `line-height` of `normal` and 1.2, as measured in Chrome.
    #[test]
    fn lines_of_font_sizes_with_a_fraction() {
        for (size, want) in [
            ("19.09px", [1472.0, 1466.0]),
            ("14.4px", [1024.0, 1106.0]),
            ("18.72px", [1344.0, 1437.0]),
            ("15.99px", [1216.0, 1227.0]),
            ("17.129px", [1280.0, 1315.0]),
        ] {
            let heights = ["normal", "1.2"].map(|line_height| {
                let html = format!("<p style='font-size:{size};line-height:{line_height}'>a");
                let boxes = dump_page(DumpStage::Layout, &html);
                let line = boxes.lines().find(|l| l.contains("LineBox")).unwrap();
                let height = line.split(' ').nth(6).unwrap();
                f32::from_bits(u32::from_str_radix(height, 16).unwrap()) * 64.0
            });
            assert_eq!(heights, want, "{size}");
        }
    }

    #[test]
    fn a_line_for_each_command() {
        let rect = |x: f32| Rect { x, y: 1.0, width: 2.0, height: 0.5 };
        let corners = |x: f32| Corners { x: [x, 0.0, 0.0, 0.0], y: [0.0, 0.0, 0.0, 2.0] };
        let red = Rgba { r: 255, g: 0, b: 0, a: 128 };
        let stop = |pos| starfish_style::GradientStop { color: red, pos };
        let gradient = |line, stops| PaintCmd::Gradient {
            rect: rect(0.0),
            corners: corners(1.0),
            gradient: LinearGradient { line, stops },
        };
        let mut images = ImageStore::new();
        let image = images.add(starfish_raster::Image::new(3, 1, vec![0; 12]).unwrap());
        let cmds = [
            PaintCmd::PushLayer { opacity: 0.5 },
            PaintCmd::FillRound { rect: rect(0.0), corners: corners(1.0), color: red },
            PaintCmd::FillRing {
                outer: rect(0.0),
                outer_corners: corners(1.0),
                inner: rect(1.0),
                inner_corners: corners(0.5),
                color: red,
            },
            gradient(GradientLine::Angle(0.5), vec![stop(None), stop(Some(Length::Px(2.0)))]),
            gradient(GradientLine::Corner { right: false, bottom: true }, vec![stop(Some(Length::Percent(50.0)))]),
            PaintCmd::Shadow {
                rect: rect(0.0),
                corners: corners(1.0),
                color: red,
                blur: 1.0,
                spread: 2.0,
                offset: (0.5, -0.5),
            },
            PaintCmd::Image { dest: rect(1.0), corners: Corners::default(), image },
            PaintCmd::Image { dest: rect(1.0), corners: Corners { y: [1.0, 0.0, 0.0, 2.0], ..corners(1.0) }, image },
            PaintCmd::Clip { rect: Some(rect(0.0)), round: vec![(rect(1.0), corners(1.0)), (rect(0.0), corners(0.5))] },
            PaintCmd::Clip { rect: None, round: Vec::new() },
            PaintCmd::FillPath { lines: vec![[0.0, 1.0, 2.0, 0.5]; 2], even_odd: true, color: red, clip: rect(1.0) },
            PaintCmd::PopLayer,
        ];
        let (at0, at1) = ("00000000 3f800000 40000000 3f000000", "3f800000 3f800000 40000000 3f000000");
        let round = |x: &str| format!("{x} 00000000 00000000 00000000 00000000 00000000 00000000 40000000");
        let (c1, c5) = (round("3f800000"), round("3f000000"));
        let expected = [
            "L 3f000000".to_string(),
            format!("R {at0} {c1} ff000080"),
            format!("O {at0} {c1} {at1} {c5} ff000080"),
            format!("G {at0} {c1} 3f000000 2 ff000080 - ff000080 40000000px"),
            format!("G {at0} {c1} corner-bl 1 ff000080 3f000000%"),
            format!("S {at0} {c1} ff000080 3f800000 40000000 3f000000 bf000000"),
            format!("I {at1} 3 1"),
            format!("I {at1} 3 1 3f800000 00000000 00000000 00000000 3f800000 00000000 00000000 40000000"),
            format!("C {at0} {at1} {c1} {at0} {c5}"),
            "C -".to_string(),
            format!("V {at1} ff000080 1 2 00000000 3f800000 40000000 3f000000 00000000 3f800000 40000000 3f000000"),
            "P".to_string(),
        ];
        assert_eq!(dump_commands(&cmds, &images).lines().collect::<Vec<_>>(), expected);
    }
}
