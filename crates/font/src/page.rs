//! The faces that a page brings by `@font-face`, and which of them draws a character. All as measured in Chrome 159.

use std::collections::BTreeMap;

use starfish_css::FontFace;
use starfish_ttf::{Extent, Face};

use crate::FontSpec;

/// How many `@font-face`s of a page count: the first ones.
pub const MAX_PAGE_FACES: usize = 255;
/// How many names of a `font-family` can be those of the page's faces.
pub(crate) const MAX_PAGE_FAMILIES: usize = 8;

/// The file of an `@font-face`. With the font is what `Face::check` says of it.
pub enum PageFace { Waiting, Ready(Face, Vec<Extent>), Failed }

/// The rules of the page for the same family, weights and style. Of two, the later one is asked first.
struct Group {
    /// In lowercase.
    family: String,
    weight: (u16, u16),
    italic: bool,
    /// By their places among the rules.
    rules: Vec<u8>,
    /// The first rule for the space whose file is there. The lines are as high as that face says.
    line: Option<u8>,
}

#[derive(Default)]
pub(crate) struct PageFaces {
    rules: Vec<FontFace>,
    files: Vec<PageFace>,
    /// By family.
    groups: Vec<Group>,
    /// What `Families::new` said of each list in the text, by weight and style. A list can have 4 KB.
    known: BTreeMap<Vec<String>, BTreeMap<(u16, bool), Families>>,
    /// What `find` said of each character that groups with many rules were asked for.
    found: BTreeMap<(u64, usize, char), Option<(u8, u16)>>,
    /// By rule, how many letters of the text its face draws, and whether that is more than there are steps for.
    letters: Vec<usize>,
    is_long: Vec<bool>,
}

/// How many letters of a page can have all the steps of shaping that an icon font with thousands of names takes. With the
/// slowest tables 500,000 letters take 5 seconds.
const MANY_LETTERS: usize = 100_000;

/// From how many rules of the groups on `found` takes less time than to go through them.
const MANY_RULES: usize = 5;
/// The same for a group alone, whose answers are for all lists that it is in.
const MANY_RULES_OF_ONE: usize = 16;
/// The most entries of `found` for lists of groups, each of about 50 bytes.
const MAX_FOUND: usize = 1 << 20;

impl PageFaces {
    pub fn new(mut rules: Vec<FontFace>) -> PageFaces {
        rules.truncate(MAX_PAGE_FACES);
        let mut groups: Vec<Group> = Vec::new();
        for (i, rule) in rules.iter_mut().enumerate() {
            rule.ranges = joined(std::mem::take(&mut rule.ranges));
            let family: String = rule.family.chars().flat_map(char::to_lowercase).collect();
            match groups.iter_mut().find(|g| g.family == family && g.weight == rule.weight && g.italic == rule.italic) {
                Some(group) => group.rules.insert(0, i as u8),
                None => groups.push(Group { family, weight: rule.weight, italic: rule.italic, rules: vec![i as u8], line: None }),
            }
        }
        groups.sort_by(|a, b| a.family.cmp(&b.family));
        let files = rules.iter().map(|_| PageFace::Waiting).collect();
        let (letters, is_long) = (vec![0; rules.len()], vec![false; rules.len()]);
        PageFaces { rules, files, groups, known: BTreeMap::new(), found: BTreeMap::new(), letters, is_long }
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn put(&mut self, at: usize, file: PageFace) {
        self.files[at] = file;
        for i in 0..self.groups.len() {
            if self.groups[i].rules.contains(&(at as u8)) {
                let line = self.rules_for(' ', i as u8).find(|&r| self.face(r).is_some());
                self.groups[i].line = line;
            }
        }
    }

    pub fn face(&self, rule: u8) -> Option<&Face> {
        match self.files.get(rule as usize) {
            Some(PageFace::Ready(face, _)) => Some(face),
            _ => None,
        }
    }

    /// `None` for a glyph without an outline.
    pub fn extent(&self, rule: u8, glyph: u16) -> Option<&Extent> {
        let Some(PageFace::Ready(_, extents)) = self.files.get(rule as usize) else { return None };
        extents.get(glyph as usize).filter(|e| e.area[0] < e.area[2] || e.area[1] < e.area[3])
    }

    pub fn is_long(&self, rule: u8) -> bool {
        self.is_long[rule as usize]
    }

    /// Whether the letters of the face lean without our help.
    pub fn is_italic(&self, rule: u8) -> bool {
        self.rules.get(rule as usize).is_some_and(|r| r.italic)
    }

    /// The group of the family that comes nearest to the weight and style (CSS Fonts 4 §5.2). The style counts first.
    pub fn group(&self, family: &str, weight: u16, italic: bool) -> Option<u8> {
        let name: String = family.chars().flat_map(char::to_lowercase).collect();
        let start = self.groups.partition_point(|g| g.family < name);
        let end = self.groups.partition_point(|g| g.family <= name);
        // Of two ranges that hold the weight Chrome takes the one that starts later, or ends later.
        let rank = |(_, g): &(usize, &Group)| {
            let (from, to) = g.weight;
            (g.italic != italic, distance(weight, g.weight), 1000 - from, 1000 - to)
        };
        self.groups[start..end].iter().enumerate().min_by_key(rank).map(|(i, _)| (start + i) as u8)
    }

    pub fn line(&self, group: u8) -> Option<u8> {
        self.groups[group as usize].line
    }

    /// The rules of a group whose ranges have the character.
    fn rules_for(&self, c: char, group: u8) -> impl Iterator<Item = u8> {
        self.groups[group as usize].rules.iter().copied().filter(move |&r| {
            let ranges = &self.rules[r as usize].ranges;
            let after = ranges.partition_point(|&(from, _)| from <= c as u32);
            ranges.is_empty() || (after > 0 && ranges[after - 1].1 >= c as u32)
        })
    }

    /// The first face of the groups that draws the character, and its glyph.
    pub fn find(&self, c: char, groups: &[u8]) -> Option<(u8, u16)> {
        if self.has_many_rules(groups) && let Some(found) = self.found.get(&key(groups, c)) {
            return *found;
        }
        if groups.len() > 1 {
            return groups.chunks(1).find_map(|group| self.find(c, group));
        }
        groups.iter().flat_map(|&g| self.rules_for(c, g)).find_map(|r| Some((r, self.face(r)?.glyph_index(c)?)))
    }

    fn has_many_rules(&self, groups: &[u8]) -> bool {
        let many = if groups.len() == 1 { MANY_RULES_OF_ONE } else { MANY_RULES };
        groups.iter().map(|&g| self.groups[g as usize].rules.len()).sum::<usize>() >= many
    }

    /// The first rule of the groups whose file has to be read before `find` knows the answer. Without a character it is
    /// `line` that has to know.
    fn wanted(&mut self, c: Option<char>, groups: &[u8]) -> Option<u8> {
        let is_many = self.has_many_rules(groups);
        if let Some(c) = c && is_many && self.found.contains_key(&key(groups, c)) {
            return None;
        }
        let is_large = |g: &u8| self.groups[*g as usize].rules.len() >= MANY_RULES_OF_ONE;
        if let Some(c) = c && groups.len() > 1 && groups.iter().any(is_large) {
            for group in groups.chunks(1) {
                let first = self.wanted(Some(c), group);
                if first.is_some() {
                    return first;
                }
                if self.find(c, group).is_some() {
                    break;
                }
            }
        } else {
            let first = groups.iter().flat_map(|&g| self.rules_for(c.unwrap_or(' '), g)).find(|&r| match &self.files[r as usize] {
                PageFace::Waiting => true,
                PageFace::Ready(face, _) => c.is_none_or(|c| face.glyph_index(c).is_some()),
                PageFace::Failed => false,
            });
            if let Some(rule) = first && matches!(self.files[rule as usize], PageFace::Waiting) {
                return first;
            }
        }
        // Groups alone have room of their own, so that they are fast for any number of lists.
        let limit = if groups.len() == 1 { 2 * MAX_FOUND } else { MAX_FOUND };
        if let Some(c) = c && is_many && self.found.len() < limit {
            let found = self.find(c, groups);
            self.found.insert(key(groups, c), found);
        }
        None
    }

    /// Whether `find` or `line` has an answer, when nothing is `wanted` for it. Counts the letter.
    fn is_drawn(&mut self, c: Option<char>, groups: &[u8]) -> bool {
        let Some(c) = c else { return groups.iter().any(|&g| self.line(g).is_some()) };
        let found = self.find(c, groups);
        if let Some((rule, _)) = found {
            self.letters[rule as usize] += 1;
        }
        found.is_some()
    }
}

/// For `PageFaces::found`. There are up to `MAX_PAGE_FAMILIES` groups, each of a byte.
fn key(groups: &[u8], c: char) -> (u64, usize, char) {
    (groups.iter().fold(0, |all, &g| all << 8 | u64::from(g)), groups.len(), c)
}

/// How far a face is from the weight that is asked for.
fn distance(weight: u16, (from, to): (u16, u16)) -> u16 {
    match weight {
        _ if from <= weight && weight <= to => 0,
        // Up to 500, then the lighter ones, then the others.
        400..=500 if from > weight && from <= 500 => from - weight,
        400..=500 if to < weight => 1000 + weight - to,
        400..=500 => 2000 + from,
        0..400 if to < weight => weight - to,
        0..400 => 1000 + from,
        _ if from > weight => from - weight,
        _ => 1000 + weight - to,
    }
}

/// Sorted, and none of them touches another.
fn joined(mut ranges: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    ranges.sort_unstable();
    let mut out: Vec<(u32, u32)> = Vec::new();
    for (from, to) in ranges {
        match out.last_mut() {
            Some(last) if from <= last.1 + 1 => last.1 = last.1.max(to),
            _ => out.push((from, to)),
        }
    }
    out
}

/// Which fonts a `font-family` names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Families {
    /// Whether the first name that is known is of a monospace font.
    pub mono: bool,
    /// The groups of the page's faces for the names in turn, for a weight and a style.
    page: [u8; MAX_PAGE_FAMILIES],
    /// How many there are, and how many of them come before the first name of a font of the system.
    count: u8,
    first: u8,
}

impl Families {
    /// Those of a list without a known name, and of `monospace`.
    pub const SANS: Families = Families { mono: false, page: [0; MAX_PAGE_FAMILIES], count: 0, first: 0 };
    pub const MONO: Families = Families { mono: true, ..Families::SANS };

    pub(crate) fn new(faces: &PageFaces, list: &[String], weight: u16, italic: bool) -> Families {
        if let Some(known) = faces.known.get(list).and_then(|of_list| of_list.get(&(weight, italic))) {
            return *known;
        }
        let mut out = Families::SANS;
        let mut system = None;
        for name in list {
            let found = crate::system_family(name);
            // No face of a page has these names, but it can have that of any font.
            let is_page = !faces.is_empty() && (out.count as usize) < MAX_PAGE_FAMILIES && !is_generic(name);
            let group = if is_page { faces.group(name, weight, italic) } else { None };
            if let Some(group) = group {
                out.page[out.count as usize] = group;
                out.count += 1;
                out.first += system.is_none() as u8;
            } else if system.is_none() {
                system = found;
                if system.is_some() && faces.is_empty() {
                    break;
                }
            }
        }
        out.mono = system.unwrap_or(false);
        out
    }

    /// The groups to ask before the fonts of the system, and those after them.
    pub fn groups(&self) -> (&[u8], &[u8]) {
        self.page[..self.count as usize].split_at(self.first as usize)
    }
}

fn is_generic(name: &str) -> bool {
    const NAMES: [&str; 10] = [
        "sans-serif", "serif", "monospace", "system-ui", "cursive", "fantasy", "ui-monospace", "ui-sans-serif", "ui-serif",
        "ui-rounded",
    ];
    NAMES.iter().any(|n| n.eq_ignore_ascii_case(name))
}

impl crate::FontDb {
    /// Takes the place of the faces of the last page. Each is `Waiting` for its file.
    pub fn set_page_faces(&mut self, rules: Vec<FontFace>) {
        self.page = PageFaces::new(rules);
    }

    /// `at` is the place among the rules.
    pub fn put_page_face(&mut self, at: usize, file: PageFace) {
        self.page.put(at, file);
    }

    /// Whether `know_families` was called for this. For tests.
    pub fn knows_families(&self, list: &[String], weight: u16, italic: bool) -> bool {
        self.page.known.get(&*crate::known_part(list)).is_some_and(|of_list| of_list.contains_key(&(weight, italic)))
    }

    /// Makes `families` fast for a list that is in the text, as each word asks for it.
    pub fn know_families(&mut self, list: &[String], weight: u16, italic: bool) {
        let list = crate::known_part(list);
        let families = Families::new(&self.page, &list, weight, italic);
        if let Some(of_list) = self.page.known.get_mut(&*list) {
            of_list.insert((weight, italic), families);
        } else {
            self.page.known.insert(list.into_owned(), BTreeMap::from([((weight, italic), families)]));
        }
    }

    /// Call it when nothing in the text is `wanted`. The faces with the fewest letters, which are those of icons, can have
    /// the most steps of shaping for each word.
    pub fn end_page_text(&mut self) {
        let mut order: Vec<usize> = (0..self.page.letters.len()).collect();
        order.sort_by_key(|&rule| self.page.letters[rule]);
        let mut sum = 0;
        for rule in order {
            sum += self.page.letters[rule];
            self.page.is_long[rule] = sum > MANY_LETTERS;
        }
    }

    /// The `@font-face` whose file has to be read before it is known what draws `c`, or without a character how high the
    /// lines of the font are. Ask again after each `put_page_face`, until there is none.
    pub fn wanted(&mut self, c: Option<char>, font: &FontSpec) -> Option<usize> {
        if c.is_some_and(crate::is_default_ignorable) {
            return None;
        }
        let (before, after) = font.families.groups();
        if let Some(rule) = self.page.wanted(c, before) {
            return Some(rule as usize);
        }
        if self.page.is_drawn(c, before) {
            return None;
        }
        // Without a glyph in the font of the system the others are asked.
        let c = c?;
        if after.is_empty() || self.face(self.system_face(font)).glyph_index(c).is_some() {
            return None;
        }
        let rule = self.page.wanted(Some(c), after);
        if rule.is_none() {
            self.page.is_drawn(Some(c), after);
        }
        rule.map(usize::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DEFAULT_MONO_PATH, DEFAULT_REGULAR_PATH, FaceId, FontDb, FontMetrics};

    const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/m5/fonts/");

    fn system() -> FontDb {
        let read = |path: &str| std::fs::read(path).expect("the DejaVu fonts are installed");
        FontDb::from_bytes(read(DEFAULT_REGULAR_PATH), None).unwrap().with_mono(read(DEFAULT_MONO_PATH), None).unwrap()
    }

    /// The rules of a sheet. The `src` is the name of a file of `tool/make-fonts.py`, whose letters are as wide as it says.
    fn with(rules: &str) -> FontDb {
        let mut fonts = system();
        fonts.set_page_faces(starfish_css::parse_stylesheet(rules).font_faces);
        fonts
    }

    /// `family: descriptors` as rules, with the name of a file in front: `400 A font-weight:700`.
    fn faces(rules: &[&str]) -> FontDb {
        let rule = |r: &&str| {
            let mut words = r.splitn(3, ' ');
            let (file, family) = (words.next().unwrap(), words.next().unwrap());
            format!("@font-face{{font-family:{family};src:url({file}.ttf);{}}}", words.next().unwrap_or(""))
        };
        with(&rules.iter().map(rule).collect::<String>())
    }

    /// Reads what the text needs, and says which rules that was.
    fn load(fonts: &mut FontDb, text: &str, font: &FontSpec) -> Vec<usize> {
        let mut read = Vec::new();
        for c in std::iter::once(None).chain(text.chars().map(Some)) {
            while let Some(i) = fonts.wanted(c, font) {
                assert!(!read.contains(&i), "{i} is asked for twice");
                read.push(i);
                let file = std::fs::read(format!("{FONTS}{}", fonts.page.rules[i].sources[0])).ok();
                let face = file.and_then(|data| Face::parse(data).ok());
                let ready = |face: Face| face.check(&mut { usize::MAX }).map(|boxes| PageFace::Ready(face, boxes));
                fonts.put_page_face(i, face.and_then(ready).unwrap_or(PageFace::Failed));
            }
        }
        read
    }

    fn spec(fonts: &FontDb, list: &str, weight: u16, italic: bool) -> FontSpec {
        let list: Vec<String> = list.split(',').map(str::to_string).collect();
        FontSpec { families: fonts.families(&list, weight, italic), weight, italic, size: 1000.0, letter_spacing: 0.0 }
    }

    /// The width of a text in 1/1000 em, which tells the faces. A letter of the system's fonts is 602 or 592 wide.
    fn width(fonts: &mut FontDb, list: &str, weight: u16, italic: bool, text: &str) -> f32 {
        let font = spec(fonts, list, weight, italic);
        load(fonts, text, &font);
        fonts.advance_width(text, &font).round()
    }

    // From starfish-rs crates/paint/src/font.rs @ 8866dd1, with our own fonts.

    #[test]
    fn add_face_registers_and_resolves() {
        let mut fonts = faces(&["300 MyWebFont"]);
        assert_eq!(width(&mut fonts, "MyWebFont", 400, false, "x"), 300.0);
        assert_eq!(width(&mut fonts, "NoSuchFamily", 400, false, "x"), 592.0);
    }

    #[test]
    fn add_face_resolves_case_insensitively() {
        let mut fonts = faces(&["300 MyWebFont", "500 '\u{dc}n\u{ef}'"]);
        assert_eq!(width(&mut fonts, "mywebFONT", 400, false, "x"), 300.0);
        assert_eq!(width(&mut fonts, "\u{fc}N\u{cf}", 400, false, "x"), 500.0);
        assert_eq!(width(&mut fonts, "MyWebFon", 400, false, "x"), 592.0);
        assert_eq!(width(&mut fonts, "MyWebFonts", 400, false, "x"), 592.0);
    }

    #[test]
    fn add_face_bad_bytes_returns_false_and_falls_back() {
        for file in ["bad", "no-such-file"] {
            let mut fonts = faces(&[&format!("{file} Garbage"), "300 B"]);
            assert_eq!(width(&mut fonts, "Garbage", 400, false, "x"), 592.0);
            assert_eq!(width(&mut fonts, "Garbage,B", 400, false, "x"), 300.0);
        }
    }

    #[test]
    fn add_face_weight_picks_bold() {
        let mut fonts = faces(&["400 F", "700 F font-weight:bold"]);
        assert_eq!([400, 700].map(|w| width(&mut fonts, "F", w, false, "x")), [400.0, 700.0]);
    }

    #[test]
    fn add_face_style_picks_italic() {
        let mut fonts = faces(&["400 F", "300 F font-style:italic"]);
        assert_eq!([false, true].map(|i| width(&mut fonts, "F", 400, i, "x")), [400.0, 300.0]);
        // The letters of the italic face are not slanted once more, but those of an upright one are.
        let left = |rule: u8, italic| {
            let glyph = fonts.page.face(rule).unwrap().glyph_index('x').unwrap();
            fonts.glyph_box(FaceId::Page(rule), italic, glyph, 1000.0).unwrap()[2]
        };
        assert_eq!([left(0, false), left(0, true), left(1, true)], [350.0, 525.0, 250.0]);
    }

    /// The letters are where the widths of the words say.
    #[test]
    fn add_face_measure_equals_paint() {
        let mut fonts = faces(&["300 F unicode-range:U+61-6d", "500 F unicode-range:U+6e-7a"]);
        assert_eq!(width(&mut fonts, "F", 400, false, "ax,xa"), 300.0 + 500.0 + 318.0 + 500.0 + 300.0);
        let font = spec(&fonts, "F", 400, false);
        let ids: Vec<FaceId> = fonts.shape("ax,xa", &font).iter().map(|g| g.face).collect();
        assert_eq!(ids, [FaceId::Page(0), FaceId::Page(1), FaceId::Regular, FaceId::Page(1), FaceId::Page(0)]);
    }

    // The rest is not from there.

    /// The table of PLAN-M5 1.6, by the files that are named as the weights.
    #[test]
    fn the_nearest_weight_draws() {
        for (weights, wanted) in [
            (&[300, 400, 500, 700, 900][..], &[(100, 300), (350, 300), (400, 400), (450, 500), (500, 500), (550, 700), (700, 700), (800, 900), (900, 900)][..]),
            (&[300, 700], &[(300, 300), (400, 300), (500, 300), (550, 700), (600, 700)]),
            (&[400, 700], &[(500, 400)]),
            (&[400, 600], &[(550, 600)]),
            (&[500, 700], &[(100, 500)]),
            (&[600, 700], &[(450, 600), (900, 700)]),
        ] {
            let rules: Vec<String> = weights.iter().map(|w| format!("{w} F font-weight:{w}")).collect();
            for turned in [false, true] {
                let mut rules: Vec<&str> = rules.iter().map(String::as_str).collect();
                if turned {
                    rules.reverse();
                }
                for &(asked, width_of) in wanted {
                    let mut fonts = faces(&rules);
                    assert_eq!(width(&mut fonts, "F", asked, false, "x"), width_of as f32, "{asked} of {weights:?}");
                }
            }
        }
    }

    #[test]
    fn ranges_of_weights() {
        // The files are not named by the weights here.
        for (rules, asked, want) in [
            (["300 F font-weight:200", "400 F font-weight:300"], 200, 300.0),
            (["300 F font-weight:200", "400 F font-weight:300"], 250, 300.0),
            (["300 F font-weight:200", "400 F font-weight:300"], 301, 400.0),
            (["300 F font-weight:100 900", "500 F font-weight:700"], 700, 500.0),
            (["500 F font-weight:700", "300 F font-weight:100 900"], 700, 500.0),
            (["500 F font-weight:700", "300 F font-weight:100 900"], 699, 300.0),
            (["300 F font-weight:600 800", "500 F font-weight:600 900"], 700, 500.0),
            (["500 F font-weight:600 900", "300 F font-weight:600 800"], 700, 500.0),
            (["300 F font-weight:650 900", "500 F font-weight:500 701"], 700, 300.0),
            (["300 F font-weight:100 500", "500 F font-weight:650 900"], 520, 500.0),
        ] {
            assert_eq!(width(&mut faces(&rules), "F", asked, false, "x"), want, "{asked} of {rules:?}");
        }
    }

    #[test]
    fn the_style_counts_before_the_weight() {
        let rules = ["400 F font-style:italic", "700 F font-weight:700"];
        assert_eq!(width(&mut faces(&rules), "F", 700, true, "x"), 400.0);
        assert_eq!(width(&mut faces(&rules), "F", 400, false, "x"), 700.0);
        // One of another style is better than none.
        assert_eq!(width(&mut faces(&rules[..1]), "F", 400, false, "x"), 400.0);
    }

    #[test]
    fn of_two_equal_rules_the_later_one_draws_if_it_can() {
        assert_eq!(width(&mut faces(&["300 F", "500 F"]), "F", 400, false, "x"), 500.0);
        assert_eq!(width(&mut faces(&["300 F", "a F"]), "F", 400, false, "xa"), 300.0 + 800.0);
        assert_eq!(width(&mut faces(&["300 F", "bad F"]), "F", 400, false, "x"), 300.0);
        // Overlapping ranges.
        let rules = ["300 F unicode-range:U+61-7a", "500 F unicode-range:U+70-7a"];
        assert_eq!(width(&mut faces(&rules), "F", 400, false, "ax"), 300.0 + 500.0);
    }

    /// Not to another weight of the same one, also if the file is missing.
    #[test]
    fn what_the_nearest_face_lacks_goes_to_the_next_family() {
        for file in ["a", "bad"] {
            let rules = [&format!("{file} F font-weight:700"), "300 F", "500 G"];
            assert_eq!(width(&mut faces(&rules), "F,G", 700, false, "x"), 500.0, "{file}");
        }
        // Outside of the range, and through the fonts of the system to the families after them.
        let mut fonts = faces(&["300 F unicode-range:U+61", "a G"]);
        assert_eq!(width(&mut fonts, "F,G,monospace", 400, false, "ax"), 300.0 + 602.0);
        assert_eq!(width(&mut fonts, "monospace,G", 400, false, "a"), 602.0);
        assert_eq!(spec(&fonts, "monospace,G", 400, false).families.groups(), (&[][..], &[1][..]));
    }

    #[test]
    fn names_of_the_system() {
        let all = ["'DejaVu Sans'", "'serif'", "'monospace'", "Arial"].map(|name| format!("@font-face{{font-family:{name};src:url(300.ttf)}}"));
        for (list, want) in [("DejaVu Sans", 300.0), ("serif", 592.0), ("monospace", 602.0), ("Arial", 300.0), ("Helvetica,Arial", 592.0)] {
            assert_eq!(width(&mut with(&all.concat()), list, 400, false, "x"), want, "{list}");
        }
    }

    #[test]
    fn lists_have_limits() {
        let rules: Vec<String> = (0..9).map(|i| format!("{} F{i}", if i == 7 { "a" } else { "icon" })).collect();
        let rules: Vec<&str> = rules.iter().map(String::as_str).collect();
        let list = |last: usize| (0..=last).map(|i| format!("F{i}")).collect::<Vec<_>>().join(",");
        assert_eq!(width(&mut faces(&rules), &list(7), 400, false, "a"), 800.0);
        assert_eq!(width(&mut faces(&rules), &list(7).replace("F7", "F8,F7"), 400, false, "a"), 613.0);
        // The first 255 rules of a page.
        let rules = |n: usize| "@font-face{font-family:G;src:url(300.ttf)}".repeat(n) + "@font-face{font-family:F;src:url(300.ttf)}";
        assert_eq!([254, 255].map(|n| width(&mut with(&rules(n)), "F", 400, false, "x")), [300.0, 592.0]);
    }

    #[test]
    fn only_what_the_text_needs_is_read() {
        let rules = [
            "300 F unicode-range:U+20-7f", "500 F unicode-range:U+400-4ff", "700 F font-weight:700", "400 G", "900 H",
        ];
        let read = |list: &str, text: &str| {
            let mut fonts = faces(&rules);
            let font = spec(&fonts, list, 400, false);
            load(&mut fonts, text, &font)
        };
        assert_eq!(read("F,G", "x x"), [0]);
        assert_eq!(read("F,G", "\u{400}"), [0, 1, 3]);
        assert_eq!(read("F,G", ""), [0]);
        assert_eq!(read("sans-serif,F", "x"), []);
        assert_eq!(read("None", "x"), []);
        assert_eq!(read("sans-serif,H", "\u{e001}"), [4]);
    }

    /// The first face with the space gives the height of the line, also without a glyph for it.
    #[test]
    fn heights_of_lines() {
        let metrics = |rules: &[&str], list: &str, text: &str| {
            let mut fonts = faces(rules);
            let font = spec(&fonts, list, 400, false);
            load(&mut fonts, text, &font);
            let numbers = |m: FontMetrics| (m.ascent, m.descent, m.line_gap);
            (numbers(fonts.line_metrics(&font)), fonts.fallback_metrics(text, &font).map(numbers))
        };
        let (dejavu, high) = ((928.0, 236.0, 0.0), (1600.0, 600.0, 0.0));
        assert_eq!(metrics(&["a F"], "F", "a"), (high, None));
        assert_eq!(metrics(&["a F"], "F", "ax"), (high, Some(dejavu)));
        assert_eq!(metrics(&["a F unicode-range:U+61"], "F", "x"), (dejavu, None));
        assert_eq!(metrics(&["a F unicode-range:U+61"], "F", "xa"), (dejavu, Some(high)));
        assert_eq!(metrics(&["300 F", "a F unicode-range:U+61"], "F", "xa"), ((800.0, 200.0, 0.0), Some(high)));
        // Each side is that of the largest.
        assert_eq!(metrics(&["300 F unicode-range:U+62", "a F unicode-range:U+61"], "F", "xab"), (dejavu, Some(high)));
        assert_eq!(metrics(&["bad F", "300 G"], "F,G", "x"), ((800.0, 200.0, 0.0), None));
        assert_eq!(metrics(&["typo F"], "F", "x").0, (1000.0, 400.0, 100.0));
        assert_eq!(metrics(&["zero F"], "F", "x").0, (1000.0, 400.0, 100.0));
    }

    /// Those that all fail, too: each file is asked for once.
    #[test]
    fn many_faces_end() {
        let rules = |file: &str| (0..255).map(|i| format!("{file} F unicode-range:U+{:X},U+20", 0x4e00 + i)).collect::<Vec<_>>();
        let text: String = (0..10_000).map(|i| char::from_u32(0x4e00 + i % 300).unwrap()).collect();
        for file in ["bad", "300"] {
            let rules = rules(file);
            let mut fonts = faces(&rules.iter().map(String::as_str).collect::<Vec<_>>());
            let font = spec(&fonts, "F", 400, false);
            let start = std::time::Instant::now();
            assert_eq!(load(&mut fonts, &text, &font).len(), 255);
            assert_eq!(fonts.shape(&text, &font).len(), 10_000);
            assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
        }
    }

    /// They are not looked for again.
    #[test]
    fn families_of_the_text_are_known() {
        let mut fonts = faces(&["300 F", "400 G", "500 G font-weight:700"]);
        let list = ["F", "no", "g"].map(str::to_string);
        fonts.know_families(&list, 700, false);
        let known = fonts.families(&list, 700, false);
        assert_eq!(known.groups(), (&[0, 2][..], &[][..]));
        fonts.page.groups.clear();
        assert_eq!(fonts.families(&list, 700, false), known);
        for (list, weight, italic) in [(&list[..], 400, false), (&list, 700, true), (&list[..1], 700, false)] {
            assert_eq!(fonts.families(list, weight, italic).count, 0);
        }
    }

    /// Each list is kept once, and no name that is too long for a font.
    #[test]
    fn lists_are_kept_once() {
        let mut fonts = faces(&["300 F", "400 G"]);
        let list = ["n".repeat(129), "F".to_string(), "o".repeat(128)];
        for weight in 1..=1000 {
            fonts.know_families(&list, weight, weight % 2 == 0);
        }
        assert_eq!(fonts.page.known.keys().map(Vec::as_slice).collect::<Vec<_>>(), [&list[1..]]);
        assert_eq!(fonts.page.known.values().map(BTreeMap::len).collect::<Vec<_>>(), [1000]);
        assert_eq!(fonts.families(&list, 9, false).groups(), (&[0][..], &[][..]));
        assert_eq!([128, 129].map(|n| spec(&faces(&[&format!("300 {}", "n".repeat(n))]), &"n".repeat(n), 400, false).families.count), [1, 0]);
    }

    /// The rules of a large group are not gone through again for another list.
    #[test]
    fn a_large_group_is_found_once() {
        let rules: Vec<String> = (0..20).map(|_| "a F".to_string()).chain(["300 G".to_string(), "400 H".to_string()]).collect();
        let mut fonts = faces(&rules.iter().map(String::as_str).collect::<Vec<_>>());
        for list in ["F,G,H", "F,H,G"] {
            let font = spec(&fonts, list, 400, false);
            load(&mut fonts, "xyx", &font);
        }
        let alone = fonts.page.found.keys().filter(|k| k.1 == 1).count();
        assert_eq!((alone, fonts.page.found.len()), (2, 6));
        // As if it had the letter, to see that a third list asks no rule.
        let (font, other) = (spec(&fonts, "F,G", 400, false), spec(&fonts, "G,F", 400, false));
        let group = font.families.groups().0[0];
        fonts.page.found.insert(key(&[group], 'x'), Some((0, 1)));
        load(&mut fonts, "x", &font);
        assert_eq!(fonts.shape("x", &font)[0].face, FaceId::Page(0));
        load(&mut fonts, "x", &other);
        assert_eq!(fonts.shape("x", &other)[0].face, FaceId::Page(20));
    }

    /// One entry for each character, and none for few rules.
    #[test]
    fn a_character_is_found_once_in_many_groups() {
        let count = |names: &[&str]| {
            let rules: Vec<String> = names.iter().map(|name| format!("300 {name} unicode-range:U+20-61")).collect();
            let mut fonts = faces(&rules.iter().map(String::as_str).collect::<Vec<_>>());
            let font = spec(&fonts, &names.join(","), 400, false);
            load(&mut fonts, "abcabc", &font);
            assert_eq!(fonts.shape("ab", &font).iter().map(|g| g.face).collect::<Vec<_>>(), [FaceId::Page(0), FaceId::Regular]);
            fonts.page.found.len()
        };
        assert_eq!([count(&["A", "B", "C", "D"]), count(&["A", "B", "C", "D", "E", "F"])], [0, 3]);
    }

    #[test]
    fn ranges_are_joined() {
        assert_eq!(joined(vec![(5, 6), (1, 9), (2, 3), (10, 11), (13, 14)]), [(1, 11), (13, 14)]);
    }

    /// `many.ttf` has a ligature for `xx` after 400 others that start with `x`.
    #[test]
    fn shaping_has_those_steps() {
        let mut fonts = faces(&["many F"]);
        let widths = [2, 100_001].map(|letters| {
            let font = spec(&fonts, "F", 400, false);
            load(&mut fonts, &"x".repeat(letters), &font);
            fonts.end_page_text();
            fonts.advance_width("xx", &font)
        });
        assert_eq!(widths, [500.0, 1000.0]);
    }

    #[test]
    fn long_texts_have_fewer_steps() {
        let is_long = |icons: usize, letters: usize| {
            let mut fonts = faces(&["300 Text unicode-range:U+61", "500 Icons unicode-range:U+62"]);
            let font = spec(&fonts, "Text,Icons", 400, false);
            load(&mut fonts, &("a".repeat(letters) + &"b".repeat(icons)), &font);
            fonts.end_page_text();
            fonts.page.is_long
        };
        assert_eq!(is_long(1000, 99_000), [false, false]);
        assert_eq!(is_long(1000, 99_001), [true, false]);
        assert_eq!(is_long(99_001, 1000), [false, true]);
        assert_eq!(is_long(100_001, 100_001), [true, true]);
    }

    #[test]
    fn a_new_page_has_none_of_the_last_one() {
        let mut fonts = faces(&["300 F"]);
        assert_eq!(width(&mut fonts, "F", 400, false, "x"), 300.0);
        fonts.set_page_faces(Vec::new());
        assert_eq!(width(&mut fonts, "F", 400, false, "x"), 592.0);
    }
}
