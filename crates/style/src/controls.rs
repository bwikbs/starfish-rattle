//! What form controls show: the text of a field, the chosen option and so on becomes boxes in the document, such as
//! `::value`, so that layout and paint only need to know the [`Control`] of a box. As for `::before`, the HTML parser
//! never makes such names. All sizes were compared with Chrome 159.

use std::rc::Rc;

use starfish_dom::{Document, NodeId, NodeKind};

use crate::computed::{
    BorderStyle, BoxSizing, ComputedStyle, Control, Display, Float, Length, LineHeight, Overflow, OverflowWrap, Position,
    Rgba, WhiteSpace,
};
use crate::generate::{MAX_TEXT, MAX_TEXTS, cut};
use crate::hints::integer;
use crate::next_in_document;
use crate::properties::in_range;

/// Takes the room of a line.
const EMPTY: &str = "\u{200b}";
/// The most rows of a <textarea>.
// shortcut: a line of text for each row, for only layout knows how high one is; upgrade when a page has more.
const MAX_ROWS: u32 = 1000;

const GRAY: Rgba = rgb(0x75, 0x75, 0x75);
const EDGE: Rgba = rgb(0x76, 0x76, 0x76);
const PALE_EDGE: Rgba = Rgba { a: 77, ..EDGE };
const BLUE: Rgba = rgb(0, 0x75, 0xff);
const WHITE: Rgba = rgb(255, 255, 255);

const fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    Rgba { r, g, b, a: 255 }
}

/// How a style is made from another one: that of the control from its own in the cascade, and those of the boxes in it
/// from that of the control.
#[derive(Clone, Copy, PartialEq)]
enum How {
    Own(Control),
    /// An <input> that is a button.
    TextButton,
    Tick { radio: bool, checked: bool },
    /// The first <legend>, with what is above it and the padding of its <fieldset>.
    Legend { above: f32, padding: f32 },
    /// The text of a field that is `width` wide.
    Value { width: f32, gray: bool },
    /// The text of a <textarea>, and what makes it as large as its `rows` and `cols`.
    AreaText { gray: bool },
    Rows { width: f32 },
    /// All options, which make a <select> as wide as the widest one, and the chosen one.
    Options { arrow: bool },
    Chosen { arrow: bool },
    /// The options of a list with so many rows.
    List { rows: f32 },
    /// In a checked radio button.
    Dot,
}

struct Maker<'a> {
    doc: &'a mut Document,
    styles: &'a mut Vec<Option<Rc<ComputedStyle>>>,
    /// The bytes of all texts so far.
    spent: usize,
    /// The last styles made, since equal controls share theirs.
    recent: Vec<(Rc<ComputedStyle>, How, Rc<ComputedStyle>)>,
}

/// Puts what the controls show into `doc`, and its styles into `styles`.
pub(crate) fn make_controls(doc: &mut Document, styles: &mut Vec<Option<Rc<ComputedStyle>>>) {
    let mut maker = Maker { doc, styles, spent: 0, recent: Vec::new() };
    let mut next = Some(maker.doc.root());
    while let Some(node) = next {
        let shows = maker.styles[node.index()].as_ref().is_some_and(|s| s.display != Display::None);
        match maker.doc.tag_name(node) {
            Some("input") if shows => maker.input(node),
            Some("button") if shows => {
                maker.own(node, How::Own(Control::Button));
            }
            Some("select") if shows => maker.select(node),
            Some("textarea") if shows => maker.textarea(node),
            Some("fieldset") if shows => maker.fieldset(node),
            _ => {}
        }
        next = next_in_document(maker.doc, node);
    }
}

impl Maker<'_> {
    fn style(&mut self, from: &Rc<ComputedStyle>, how: How) -> Rc<ComputedStyle> {
        if let Some((_, _, made)) = self.recent.iter().find(|(f, h, _)| Rc::ptr_eq(f, from) && *h == how) {
            return Rc::clone(made);
        }
        let made = Rc::new(make(from, how));
        if self.recent.len() == 8 {
            self.recent.remove(0);
        }
        self.recent.push((Rc::clone(from), how, Rc::clone(&made)));
        made
    }

    /// Changes the style of the element `node`, and returns it.
    fn own(&mut self, node: NodeId, how: How) -> Option<Rc<ComputedStyle>> {
        let from = self.styles[node.index()].clone()?;
        let made = self.style(&from, how);
        self.styles[node.index()] = Some(Rc::clone(&made));
        Some(made)
    }

    /// The start of `text` that there is room for.
    fn take(&mut self, text: &str) -> String {
        let taken = cut(text, MAX_TEXT.min(MAX_TEXTS.saturating_sub(self.spent)));
        self.spent += taken.len();
        taken.to_string()
    }

    fn put_text(&mut self, of: NodeId, text: &str) {
        let text = self.doc.create_text(if text.is_empty() { EMPTY } else { text });
        self.styles.push(None);
        self.doc.append_child(of, text);
    }

    /// Puts a box as the last child into the control `of`, whose style is `from`.
    fn put(&mut self, of: NodeId, from: &Rc<ComputedStyle>, name: &str, how: How, text: Option<&str>) {
        let style = self.style(from, how);
        let element = self.doc.create_element(name);
        self.styles.push(Some(style));
        if let Some(text) = text {
            self.put_text(element, text);
        }
        self.doc.append_child(of, element);
    }

    fn input(&mut self, node: NodeId) {
        let attr = |name: &str| self.doc.get_attribute(node, name).unwrap_or("");
        let kind = attr("type").to_ascii_lowercase();
        // The width of the text in `em`, where `size` does not decide it. They are those of DejaVu Sans.
        // shortcut: dates show as they are in the page, and not in the order of a language.
        let (width, shown) = match kind.as_str() {
            "hidden" => return,
            "checkbox" | "radio" => {
                let (radio, checked) = (kind == "radio", self.doc.get_attribute(node, "checked").is_some());
                let own = self.own(node, How::Tick { radio, checked });
                if let Some(own) = own.filter(|s| radio && checked && s.native) {
                    self.put(node, &own, "::dot", How::Dot, None);
                }
                return;
            }
            "submit" | "reset" | "button" | "image" => {
                let name = if kind == "image" { "alt" } else { "value" };
                let default = match kind.as_str() {
                    "reset" => "Reset",
                    "button" => "",
                    _ => "Submit",
                };
                let text = self.doc.get_attribute(node, name).unwrap_or(default).to_string();
                let text = self.take(&text);
                self.own(node, How::TextButton);
                self.put_text(node, &text);
                return;
            }
            "color" | "range" => {
                self.own(node, How::Own(Control::Field));
                return;
            }
            "file" => (Some(21.6), "Choose File No file chosen"),
            "date" => (Some(9.2), "mm/dd/yyyy"),
            "time" => (Some(6.9), "--:-- --"),
            "month" => (Some(11.0), "--------- ----"),
            "week" => (Some(10.1), "Week --, ----"),
            "datetime-local" => (Some(14.9), "mm/dd/yyyy --:-- --"),
            _ => (None, attr("placeholder")),
        };
        let value = if kind == "file" { "" } else { attr("value") };
        let gray = value.is_empty() && width.is_none();
        let shown = if value.is_empty() { shown } else { value };
        // A field has one line.
        let mut text: String = cut(shown, MAX_TEXT).chars().filter(|c| !matches!(c, '\n' | '\r')).collect();
        if kind == "password" && !gray {
            text = "\u{2022}".repeat(text.chars().count());
        }
        let size = integer(attr("size")).filter(|n| *n > 0).unwrap_or(20);
        let text = self.take(&text);
        let Some(own) = self.own(node, How::Own(Control::Field)) else { return };
        let width = width.map_or_else(|| field_width(&own, size), |em: f32| (em * own.font_size).ceil());
        self.put(node, &own, "::value", How::Value { width, gray }, Some(&text));
    }

    fn textarea(&mut self, node: NodeId) {
        let number = |name: &str| self.doc.get_attribute(node, name).and_then(integer).filter(|n| *n > 0);
        let (cols, rows) = (number("cols").unwrap_or(20), number("rows").unwrap_or(2).min(MAX_ROWS));
        let mut value = String::new();
        let mut child = self.doc.first_child(node);
        while let Some(n) = child {
            if let NodeKind::Text(text) = self.doc.kind(n) {
                value.push_str(text);
            }
            child = self.doc.next_sibling(n);
        }
        let gray = value.is_empty();
        if gray {
            value = self.doc.get_attribute(node, "placeholder").unwrap_or("").to_string();
        }
        self.clear(node);
        let text = self.take(&value);
        // A line costs far more than its bytes.
        let lines = (rows as usize).min(1 + MAX_TEXTS.saturating_sub(self.spent) / 16);
        self.spent += lines * 16;
        let Some(from) = self.styles[node.index()].clone() else { return };
        // The room of the scroll bar, unless the page has set `overflow`.
        let bar = if from.overflow == Overflow::Hidden { 0.0 } else { 15.0 };
        let Some(own) = self.own(node, How::Own(Control::Area)) else { return };
        let width = in_range((font_width(&own).0 * cols as f32).ceil() + bar);
        self.put(node, &own, "::value", How::AreaText { gray }, Some(&text));
        let mut room = EMPTY.to_string();
        room.push_str(&"\n\u{200b}".repeat(lines - 1));
        self.put(node, &own, "::rows", How::Rows { width }, Some(&room));
    }

    fn select(&mut self, node: NodeId) {
        let size = self.doc.get_attribute(node, "size").and_then(integer).filter(|n| *n > 0);
        let multiple = self.doc.get_attribute(node, "multiple").is_some();
        let rows = size.unwrap_or(if multiple { 4 } else { 1 });
        let (all, chosen) = options(self.doc, node, rows > 1);
        self.clear(node);
        let all = self.take(&all);
        if rows > 1 {
            // shortcut: a chosen row and the name of a group look like the others.
            let Some(own) = self.own(node, How::Own(Control::Area)) else { return };
            self.put(node, &own, "::value", How::List { rows: rows as f32 }, Some(&all));
            return;
        }
        let chosen = self.take(&chosen);
        let Some(own) = self.own(node, How::Own(Control::Field)) else { return };
        // shortcut: the arrow has its room, but does not show.
        let arrow = own.native;
        self.put(node, &own, "::options", How::Options { arrow }, Some(&all));
        self.put(node, &own, "::value", How::Chosen { arrow }, Some(&chosen));
    }

    /// The first <legend> is on the top border.
    // shortcut: that border is above it and has no gap; upgrade with a border of its own in paint.
    fn fieldset(&mut self, node: NodeId) {
        let mut child = self.doc.first_child(node);
        while let Some(n) = child.filter(|n| self.doc.tag_name(*n) != Some("legend")) {
            child = self.doc.next_sibling(n);
        }
        let Some(own) = self.own(node, How::Own(Control::Fieldset)) else { return };
        let Some((legend, style)) = child.and_then(|n| Some((n, self.styles[n.index()].clone()?))) else { return };
        let in_flow = style.float == Float::None && !matches!(style.position, Position::Absolute | Position::Fixed);
        if let Length::Px(padding) = own.padding_top
            && in_flow
            && !matches!(own.display, Display::Flex | Display::InlineFlex)
        {
            self.own(legend, How::Legend { above: own.border_top_width + padding, padding });
        }
    }

    fn clear(&mut self, node: NodeId) {
        while let Some(child) = self.doc.first_child(node) {
            self.doc.detach(child);
        }
    }
}

/// The options of a <select>, one on each line, and the chosen one. Those in a group are indented, whose name has a
/// line in a list.
fn options(doc: &Document, select: NodeId, is_list: bool) -> (String, String) {
    let mut all = String::new();
    // The one that shows, and whether the page has selected it.
    let mut chosen: Option<(String, bool)> = None;
    let mut line = |text: &str| {
        if all.len() < MAX_TEXT {
            all.push_str(if all.is_empty() { "" } else { "\n" });
            all.push_str(text);
        }
    };
    let mut at = doc.first_child(select);
    while let Some(node) = at {
        let tag = doc.tag_name(node);
        let mut inside = doc.first_child(node);
        if tag == Some("option") {
            let mut text = String::new();
            let mut n = inside;
            while let Some(part) = n {
                if let NodeKind::Text(t) = doc.kind(part) {
                    text.push_str(t);
                }
                n = doc.next_sibling(part);
            }
            let label = doc.get_attribute(node, "label").filter(|l| !l.is_empty());
            let words: Vec<&str> = label.unwrap_or(&text).split_ascii_whitespace().collect();
            let text = words.join(" ");
            let grouped = doc.parent(node).is_some_and(|p| doc.tag_name(p) == Some("optgroup"));
            line(&if grouped { format!("    {text}") } else { text.clone() });
            let selected = doc.get_attribute(node, "selected").is_some();
            let first = chosen.is_none() && doc.get_attribute(node, "disabled").is_none();
            if selected || first {
                chosen = Some((text, selected));
            }
            inside = None;
        } else if tag == Some("optgroup") && is_list {
            line(doc.get_attribute(node, "label").unwrap_or("").trim());
        }
        at = inside;
        let mut n = node;
        while at.is_none() && n != select {
            at = doc.next_sibling(n);
            let Some(parent) = doc.parent(n) else { break };
            n = parent;
        }
    }
    (all, chosen.map(|(text, _)| text).unwrap_or_default())
}

/// The average width of a letter as Chrome has it, and the width of the widest one.
fn font_width(style: &ComputedStyle) -> (f32, f32) {
    // In `em`: Arial (Liberation Sans), DejaVu Sans and a monospace font, normal and bold.
    // shortcut: all other fonts count as Arial, whatever they are; upgrade with the tables of the fonts used.
    let fonts = [[(0.5796, 1.816), (0.6045, 1.751)], [(0.5068, 2.785), (0.5737, 3.05)], [(0.602, 1.25); 2]];
    let mut font = if style.monospace { 2 } else { 0 };
    for name in style.font_family.iter() {
        let name = name.to_ascii_lowercase();
        if name.contains("mono") || name.contains("courier") {
            font = 2;
        } else if name == "dejavu sans" {
            font = 1;
        } else if !matches!(name.as_str(), "arial" | "helvetica" | "sans-serif") {
            continue;
        }
        break;
    }
    let (average, widest) = fonts[font][usize::from(style.font_weight.0 >= 600)];
    let average = average * style.font_size;
    (average.max(average.round()), (widest * style.font_size).ceil())
}

/// The width of a field for `size` letters.
fn field_width(style: &ComputedStyle, size: u32) -> f32 {
    let (average, widest) = font_width(style);
    in_range((average * (size - 1) as f32 + widest).ceil())
}

fn make(from: &ComputedStyle, how: How) -> ComputedStyle {
    if let How::Own(_) | How::TextButton | How::Tick { .. } | How::Legend { .. } = how {
        return make_own(from.clone(), how);
    }
    let mut s = from.inherit_from();
    s.display = Display::Block;
    let full = Length::Percent(100.0);
    match how {
        How::Value { width, gray } => {
            // As percentages count for nothing in the widths of a content, the field is `width` wide by itself, and this
            // box fills it if the page gives it another width.
            (s.width, s.min_width, s.max_width) = (Length::Px(width), full, full);
            s.overflow = Overflow::Hidden;
            s.white_space = WhiteSpace::Pre;
            // Chrome does not heed a lower one.
            let least = s.font_size + 1.0;
            s.line_height = match s.line_height {
                LineHeight::Number(n) if n * s.font_size < least => LineHeight::Normal,
                LineHeight::Px(px) if px < least => LineHeight::Normal,
                other => other,
            };
            if gray {
                s.color = GRAY;
            }
        }
        How::AreaText { gray } => {
            (s.width, s.min_width, s.height) = (Length::Px(0.0), full, Length::Px(0.0));
            s.overflow_wrap = OverflowWrap::BreakWord;
            if gray {
                s.color = GRAY;
            }
        }
        How::Rows { width } => {
            s.width = Length::Px(width);
            s.white_space = WhiteSpace::Pre;
            s.visible = false;
        }
        How::Options { arrow } | How::Chosen { arrow } => {
            s.white_space = WhiteSpace::Pre;
            s.overflow = Overflow::Hidden;
            let edge = Length::Px(if arrow { 1.0 } else { 0.0 });
            if arrow {
                s.line_height = LineHeight::Normal;
                (s.padding_left, s.padding_right) = (Length::Px(4.0), Length::Px(16.0));
            }
            if let How::Options { .. } = how {
                (s.height, s.padding_top, s.visible) = (Length::Px(0.0), edge, false);
            } else {
                s.padding_bottom = edge;
            }
        }
        How::List { rows } => {
            let row = 1.2 * s.font_size + 1.0;
            s.white_space = WhiteSpace::Pre;
            s.line_height = LineHeight::Px(row);
            s.height = Length::Px(in_range(row * rows));
            (s.padding_left, s.padding_right) = (Length::Px(2.0), Length::Px(2.0));
            s.overflow = Overflow::Hidden;
        }
        How::Dot => {
            (s.width, s.height) = (Length::Px(7.0), Length::Px(7.0));
            (s.margin_left, s.margin_right) = (Length::Auto, Length::Auto);
            s.border_radius = [Length::Percent(50.0); 4];
            s.background_color = BLUE;
        }
        How::Own(_) | How::TextButton | How::Tick { .. } | How::Legend { .. } => {}
    }
    s
}

/// The style of a control or a <legend>.
fn make_own(mut s: ComputedStyle, how: How) -> ComputedStyle {
    if let How::Legend { above, padding } = how {
        s.control = Control::Legend;
        s.margin_top = Length::Px(-above);
        if let Length::Px(bottom) = s.margin_bottom {
            s.margin_bottom = Length::Px(bottom + padding);
        }
        return s;
    }
    s.control = match how {
        How::Own(control) => control,
        How::TextButton => Control::Button,
        // Without the look of the system, one to check is a box as any other.
        _ if !s.native => Control::None,
        _ => Control::Field,
    };
    if s.control == Control::Fieldset {
        return s;
    }
    match s.control {
        // The box inside cuts the text, and this one keeps its baseline.
        Control::Field => s.overflow = Overflow::Visible,
        Control::Area => s.overflow = Overflow::Hidden,
        _ => {}
    }
    if !s.native {
        return s;
    }
    if let How::Tick { radio, checked } = how {
        for size in [&mut s.width, &mut s.height] {
            if *size == Length::Auto {
                *size = Length::Px(13.0);
            }
        }
        // The look of the page counts only without that of the system.
        s.box_sizing = BoxSizing::BorderBox;
        let edge = if checked { BLUE } else { EDGE };
        set_border(&mut s, 1.0, edge);
        (s.padding_top, s.padding_right) = (Length::Px(0.0), Length::Px(0.0));
        (s.padding_bottom, s.padding_left) = (Length::Px(0.0), Length::Px(0.0));
        s.border_radius = [if radio { Length::Percent(50.0) } else { Length::Px(2.0) }; 4];
        // shortcut: a checked box has no mark but its color.
        s.background_color = if checked && !radio { BLUE } else { WHITE };
        s.background_image = None;
    } else if is_plain(&s) {
        // The border of the UA sheet is 2px wide, but shows as 1px until the page changes it or the background.
        let edge = if s.border_color[0] == PALE_EDGE { PALE_EDGE } else { EDGE };
        set_border(&mut s, 1.0, edge);
        for side in [&mut s.padding_top, &mut s.padding_right, &mut s.padding_bottom, &mut s.padding_left] {
            if let Length::Px(px) = side {
                *px += 1.0;
            }
        }
        if how == How::TextButton {
            s.line_height = LineHeight::Normal;
        }
    }
    s
}

/// Whether a field or a button has the border and the background of the UA sheet.
fn is_plain(s: &ComputedStyle) -> bool {
    let widths = [s.border_top_width, s.border_right_width, s.border_bottom_width, s.border_left_width];
    let (dark, light, pale) = (rgb(0x54, 0x54, 0x54), rgb(0xa8, 0xa8, 0xa8), rgb(0xef, 0xef, 0xef));
    let inset = rgb(0x21, 0x21, 0x21);
    let edges = [[inset, EDGE, EDGE, inset], [light, dark, dark, light], [PALE_EDGE; 4]];
    widths == [2.0; 4]
        && edges.contains(&s.border_color)
        && [WHITE, pale, Rgba { a: 77, ..pale }].contains(&s.background_color)
        && s.background_image.is_none()
        && s.border_radius == [Length::Px(0.0); 4]
}

fn set_border(s: &mut ComputedStyle, width: f32, color: Rgba) {
    (s.border_top_width, s.border_right_width) = (width, width);
    (s.border_bottom_width, s.border_left_width) = (width, width);
    s.border_style = [BorderStyle::Solid; 4];
    s.border_color = [color; 4];
}
