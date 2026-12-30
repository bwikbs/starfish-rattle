// Ported from starfish-rs crates/paint/src/raster.rs @ 31d09d3 (MIT, Copyright (c) 2026 bwikbs).
// The pen arithmetic of glyph runs is from the same file @ 8866dd1.
// The shadows and the places of gradient stops are from raster.rs and gradient.rs @ 8866dd1.
//! Draws a display list onto a white page.

use std::collections::BTreeMap;

use starfish_font::{FaceId, FontDb, FontSpec, GlyphBitmap, ShapedGlyph};
use starfish_glyph::{Coverage, MAX_COVER, cover};
use starfish_layout::Rect;
use starfish_raster::{Mask, Pixmap, RoundRect, Stop};
use starfish_style::{GradientLine, GradientStop, Length, LinearGradient, Rgba, sin_cos};

use crate::display::{Corners, PaintCmd};
use crate::images::ImageStore;

/// What a page can ask for. A few KB of it can have a thousand boxes of its own size.
#[derive(Clone, Copy)]
struct Limits {
    /// The most bytes of the layers that are open at the same time.
    open: usize,
    /// The most `cost` of all that is painted, in ns: 5 seconds. What goes over it gets a `cheap` form.
    work: usize,
}

const LIMITS: Limits = Limits { open: 256 * 1024 * 1024, work: 5_000_000_000 };

/// The time a pixel takes in ns: a layer of its own, and one that `fill_large` does without. Layers of 100 x 100 px and
/// more that are full take 8 to 12 with rustc and 11 to 14 with Rattle, and smaller ones less.
const LAYER_COST: usize = 14;
const FADED_COST: usize = 2;
/// That of a round corner of a clip, and of what is painted in one, on top of its own.
const CLIP_COST: usize = 4;
/// That of each row and column of a mask, which goes along its outline.
const MASK_LINE_COST: usize = 100;
/// That of a line of a path, in each band that it is looked at in, and of each pixel that it goes through.
const PATH_LINE_COST: usize = 20;
const PATH_STEP_COST: usize = 12;

/// The most time in ns for the letters of the page's own faces: 4 seconds. Those after it are left out. A page of
/// 800 x 20,000 px that is full of text of 16 px takes some 2% of it.
const LETTERS: usize = 4_000_000_000;
/// The time for each point of an outline, each line that is made of it, each pixel that these cross, and each of the mask.
/// In real fonts, from 16 to 3000 px, they come to 0.7 to 2.4 times the time that it takes.
const POINT_COST: usize = 75;
const LINE_COST: usize = 90;
const CROSS_COST: usize = 10;
const MASK_COST: usize = 4;
/// That of a letter whose mask is there, and of each pixel of it.
const LETTER_COST: usize = 100;
const INK_COST: usize = 3;
/// The largest letter of these faces in pixels, which take 5 bytes each while it is made. One of 4096 px has 17 million,
/// but in a font it can be 64 times as large.
const MAX_LETTER: usize = 1 << 25;
/// How many bytes of masks are kept.
const MAX_MASKS: usize = 32 * 1024 * 1024;

/// From how many pixels on `fill_large` takes less time than what it stands for.
const LARGE: i64 = 1 << 11;

/// Draws `cmds` in order on a white image of `width × height`, or 1×1 if there can be none of that size.
pub fn rasterize(cmds: &[PaintCmd], width: u32, height: u32, fonts: &FontDb, images: &ImageStore) -> Pixmap {
    rasterize_within(LIMITS, cmds, width, height, fonts, images)
}

fn rasterize_within(
    limits: Limits,
    cmds: &[PaintCmd],
    width: u32,
    height: u32,
    fonts: &FontDb,
    images: &ImageStore,
) -> Pixmap {
    let mut page = Pixmap::new(width, height).or_else(|| Pixmap::new(1, 1)).expect("1x1 is a valid size");
    page.fill([255; 4]);
    let bounds = page.clip();
    let mut spans = layer_spans(cmds, bounds, fonts).into_iter();
    let mut layers: Vec<Pixmap> = Vec::new();
    let mut open: Vec<Option<f32>> = Vec::new();
    let mut left = Left { bytes: limits.open, work: limits.work, spare: LIMITS.work };
    let mut letters = Letters { masks: BTreeMap::new(), bytes: 0, left: LETTERS };
    let mut clip = Clip::new(None, &[], bounds);
    let mut i = 0;
    while let Some(cmd) = cmds.get(i) {
        i += 1;
        let pixmap = layers.last_mut().unwrap_or(&mut page);
        match cmd {
            PaintCmd::Clip { rect, round } => clip = Clip::new(rect.as_ref(), round, bounds),
            PaintCmd::PushLayer { opacity } => {
                let span = spans.next().expect("each layer that shows has a span");
                if is_hidden(*opacity) {
                    let last = cmds[i..span.end].iter().rev().find_map(|cmd| match cmd {
                        PaintCmd::Clip { rect, round } => Some(Clip::new(rect.as_ref(), round, bounds)),
                        _ => None,
                    });
                    clip = last.unwrap_or(clip);
                    i = span.end;
                    continue;
                }
                let pixels = span.area.map_or(0, pixels_in);
                if let [PaintCmd::FillRect { rect, color }, PaintCmd::PopLayer, ..] = &cmds[i..]
                    && pixels * FADED_COST <= left.work
                {
                    clip.set(pixmap, None, &mut left);
                    if fill_large(pixmap, rect, *color, Some(*opacity)) {
                        left.work -= pixels * FADED_COST;
                        i = span.end;
                        continue;
                    }
                }
                // shortcut: a layer over a limit is drawn without its opacity; draw such pages in
                // bands when they matter.
                let fits = pixels * 4 <= left.bytes && pixels * LAYER_COST <= left.work;
                let layer = span.area.filter(|_| fits).and_then(|[left, top, right, bottom]| {
                    Pixmap::new_at(left, top, right.abs_diff(left), bottom.abs_diff(top))
                });
                open.push(layer.as_ref().map(|_| *opacity));
                if let Some(layer) = layer {
                    (left.bytes, left.work) = (left.bytes - pixels * 4, left.work - pixels * LAYER_COST);
                    // What is in the layer is cut there. The layer is not when it is put back, and the
                    // corners of the clip do not take memory until then.
                    pixmap.set_clip(None, Vec::new());
                    layers.push(layer);
                    clip.is_set = false;
                }
            }
            PaintCmd::PopLayer => {
                if let (Some(Some(opacity)), Some(layer)) = (open.pop(), layers.last()) {
                    left.bytes += layer.data().len();
                    close_layer(&mut page, &mut layers, opacity);
                    clip.is_set = false;
                }
            }
            _ => {
                let cost = cost(cmd, clip.area, &clip.corners, fonts, images);
                if cost <= left.work {
                    left.work -= cost;
                    let own = match cmd {
                        PaintCmd::Image { dest, corners, .. } if !corners.is_square() => {
                            Some(round_rect(&snapped(dest), corners))
                        }
                        _ => None,
                    };
                    clip.set(pixmap, own, &mut left);
                    draw(cmd, pixmap, fonts, images, &mut letters);
                    continue;
                }
                clip.set(pixmap, None, &mut left);
                paint_cheap(cmd, pixmap, &clip, &mut left, fonts, images, &mut letters);
            }
        }
    }
    while let Some(opacity) = open.pop() {
        if let Some(opacity) = opacity {
            close_layer(&mut page, &mut layers, opacity);
        }
    }
    page
}

/// Paints the `cheap` form of `cmd`, as long as there is time for that.
// shortcut: at some point even opaque rects are left out, the last ones of the page; leave out those that are
// under others instead if a page needs it.
fn paint_cheap(cmd: &PaintCmd, pixmap: &mut Pixmap, clip: &Clip, left: &mut Left, fonts: &FontDb, images: &ImageStore, letters: &mut Letters) {
    for cmd in cheap(cmd) {
        let cost = cost(&cmd, clip.area, &clip.corners, fonts, images);
        if cost <= left.spare {
            left.spare -= cost;
            draw(&cmd, pixmap, fonts, images, letters);
        }
    }
}

/// The letters of the page's own faces. The outlines can take a thousand times as long as those of real fonts, so each is
/// made once.
struct Letters {
    /// By the face, whether it is italic, the glyph and the bits of the size. `None` for one that takes too much.
    masks: BTreeMap<(u8, bool, u16, u32), Option<GlyphBitmap>>,
    /// Of `masks`.
    bytes: usize,
    /// The time that is left, in ns.
    left: usize,
}

impl Letters {
    /// The letter of the face `rule`, whose `FontDb::glyph_box` is `around`.
    fn get(&mut self, rule: u8, font: &FontSpec, glyph: u16, around: [f32; 4], fonts: &FontDb) -> Option<&GlyphBitmap> {
        let key = (rule, font.italic, glyph, font.size.to_bits());
        let pixels = (around[2] - around[0] + 2.0) as usize * (around[3] - around[1] + 2.0) as usize;
        if !self.masks.contains_key(&key) {
            let face = FaceId::Page(rule);
            if self.bytes > MAX_MASKS {
                (self.masks, self.bytes) = (BTreeMap::new(), 0);
            }
            let mut mask = None;
            if pixels <= MAX_LETTER && self.left > 0 {
                let (made, [points, lines, crossed]) = fonts.rasterize_and_count(face, font.italic, glyph, font.size);
                let time = points * POINT_COST + lines * LINE_COST + crossed * CROSS_COST + pixels * MASK_COST;
                self.left = self.left.saturating_sub(time);
                mask = Some(made);
                self.bytes += pixels;
            }
            self.masks.insert(key, mask);
        }
        let mask = self.masks.get(&key)?.as_ref()?;
        self.left = self.left.checked_sub(LETTER_COST + pixels * INK_COST)?;
        Some(mask)
    }
}

/// What is left of `Limits`.
struct Left {
    bytes: usize,
    work: usize,
    /// As much again, but only for the cheap forms.
    spare: usize,
}

/// The last `PaintCmd::Clip`.
struct Clip {
    /// What of the page is in its rect.
    area: [i32; 4],
    round: Vec<RoundRect>,
    /// The pixels of the round corners in `area`.
    corners: Vec<[i32; 4]>,
    /// Whether what is painted on has it.
    is_set: bool,
}

impl Clip {
    fn new(rect: Option<&Rect>, round: &[(Rect, Corners)], page: [i32; 4]) -> Clip {
        // The casts keep what is far away in range.
        let area = rect.map_or(page, |r| {
            let (left, top) = ((r.x as i32).max(page[0]), (r.y as i32).max(page[1]));
            let (right, bottom) = (((r.x + r.width) as i32).min(page[2]), ((r.y + r.height) as i32).min(page[3]));
            if left < right && top < bottom { [left, top, right, bottom] } else { [page[0], page[1], page[0], page[1]] }
        });
        let round: Vec<RoundRect> = round.iter().map(|(rect, corners)| round_rect(rect, corners)).collect();
        let corners = round.iter().flat_map(|r| r.corners(area)).collect();
        Clip { area, round, corners, is_set: false }
    }

    /// Cuts what is painted on `pixmap`, also to `own`, which only the next command has. The corners are square if
    /// there is no time or memory left for them.
    fn set(&mut self, pixmap: &mut Pixmap, own: Option<RoundRect>, left: &mut Left) {
        if self.is_set && own.is_none() {
            return;
        }
        // `own` goes away with the next `set`.
        self.is_set = own.is_none();
        pixmap.set_clip(Some(self.area), Vec::new());
        let area = pixmap.clip();
        let mut round = Vec::new();
        let (mut pixels, mut work) = (0, 0);
        for shape in self.round.iter().copied().chain(own) {
            for corner in shape.corners(area) {
                pixels += pixels_in(corner);
                work += pixels_in(corner) * CLIP_COST + lines_of(corner) * MASK_LINE_COST;
            }
            round.push(shape);
        }
        if pixels > 0 && pixels <= left.bytes && work <= left.work {
            left.work -= work;
            pixmap.set_clip(Some(self.area), round);
        }
    }
}

/// Puts the last layer onto what is under it.
fn close_layer(page: &mut Pixmap, layers: &mut Vec<Pixmap>, opacity: f32) {
    if let Some(layer) = layers.pop() {
        let under = layers.last_mut().unwrap_or(page);
        under.set_clip(None, Vec::new());
        under.composite(&layer, opacity);
    }
}

/// How many rows and columns there are.
fn lines_of([left, top, right, bottom]: [i32; 4]) -> usize {
    (right.abs_diff(left) + bottom.abs_diff(top)) as usize
}

fn pixels_in([left, top, right, bottom]: [i32; 4]) -> usize {
    right.abs_diff(left) as usize * bottom.abs_diff(top) as usize
}

/// The time that `cmd` takes in ns, by its pixels in `clip` and by how long its outline is there. `corners` are the round
/// corners of the clip. 0 for text, which hardly takes any for its size, unless its letters are huge.
fn cost(cmd: &PaintCmd, clip: [i32; 4], corners: &[[i32; 4]], fonts: &FontDb, images: &ImageStore) -> usize {
    let mut around = 0;
    // For each row and column of a box with round corners: a mask goes along its outline, and a box
    // 1 px wide can be as high as the page. A ring has two, and Rattle takes longest for it.
    let for_line = match cmd {
        PaintCmd::FillRound { .. } | PaintCmd::Shadow { .. } => MASK_LINE_COST,
        PaintCmd::Gradient { corners, gradient, .. } if !is_straight(corners, gradient) => MASK_LINE_COST,
        // Its colors are those of one row or column.
        PaintCmd::Gradient { .. } => 15,
        PaintCmd::FillRing { .. } => 350,
        PaintCmd::FillRect { .. } => 5,
        _ => 0,
    };
    let for_pixel = match cmd {
        PaintCmd::GlyphRun { font, .. } if font.size < 256.0 => return 0,
        PaintCmd::PushLayer { .. } | PaintCmd::PopLayer | PaintCmd::Clip { .. } => return 0,
        PaintCmd::FillRect { .. } => 2,
        PaintCmd::GlyphRun { font, .. } => {
            // A letter that shows takes the time of all of it.
            around = font.size.min(4096.0) as i32;
            2
        }
        PaintCmd::FillRound { .. } | PaintCmd::FillRing { .. } => 4,
        // With Rattle, which takes twice as long as rustc here.
        PaintCmd::FillPath { .. } => 7,
        PaintCmd::Gradient { corners, gradient, .. } if is_straight(corners, gradient) => 1,
        PaintCmd::Gradient { .. } => 20,
        PaintCmd::Shadow { blur, .. } => {
            // Its mask goes past the page as far as the blur looks.
            around = (blur.clamp(0.0, 256.0) * 1.5) as i32;
            12
        }
        PaintCmd::Image { dest, image, .. } => {
            let (image, dest) = (images.get(*image), snapped(dest));
            let is_as_it_is = (dest.width, dest.height) == (image.width() as f32, image.height() as f32);
            if is_as_it_is { 8 } else { 50 }
        }
    };
    let [left, top, right, bottom] = clip;
    if left >= right || top >= bottom {
        return 0;
    }
    let seen = [left - around, top - around, right + around, bottom + around];
    let Some(area) = cmd_area(cmd, seen, fonts) else { return 0 };
    let cut = |c: &[i32; 4]| {
        let both = [area[0].max(c[0]), area[1].max(c[1]), area[2].min(c[2]), area[3].min(c[3])];
        if both[0] < both[2] && both[1] < both[3] { pixels_in(both) * CLIP_COST } else { 0 }
    };
    // `fill_large` copies a color in a third of a ns.
    let of_pixels = match cmd {
        PaintCmd::FillRect { color, .. } if color.a == 255 && pixels_in(area) >= LARGE as usize => pixels_in(area) / 3,
        PaintCmd::FillPath { lines, .. } => pixels_in(area) * for_pixel + cost_of_lines(lines, area),
        _ => pixels_in(area) * for_pixel,
    };
    of_pixels + lines_of(area) * for_line + corners.iter().map(cut).sum::<usize>()
}

/// The part of the time of a path that hangs on its lines.
fn cost_of_lines(lines: &[[f32; 4]], area: [i32; 4]) -> usize {
    let (width, height) = (area[0].abs_diff(area[2]) as f32, area[1].abs_diff(area[3]) as f32);
    let steps = lines.iter().fold(0.0f64, |sum, [x0, y0, x1, y1]| {
        let is_seen = y0.max(*y1) > area[1] as f32 && y0.min(*y1) < area[3] as f32;
        sum + if is_seen { ((x1 - x0).abs().min(width) + (y1 - y0).abs().min(height)) as f64 } else { 0.0 }
    });
    lines.len() * bands(area).len() * PATH_LINE_COST + steps as usize * PATH_STEP_COST
}

/// `area` in parts that `cover` takes.
fn bands([left, top, right, bottom]: [i32; 4]) -> Vec<[i32; 4]> {
    // No page is 2^22 px wide.
    let rows = (MAX_COVER / left.abs_diff(right).max(1) as usize).max(1);
    (top..bottom).step_by(rows).map(|y| [left, y, right, bottom.min(y.saturating_add(rows as i32))]).collect()
}

/// What is painted in place of `cmd` when there is no time left: opaque rects or nothing.
fn cheap(cmd: &PaintCmd) -> Vec<PaintCmd> {
    let fill = |rect: Rect, color: Rgba| match color.a {
        // It is nearer to nothing.
        0..128 => None,
        _ => Some(PaintCmd::FillRect { rect, color: Rgba { a: 255, ..color } }),
    };
    match cmd {
        PaintCmd::FillRect { rect, color } | PaintCmd::FillRound { rect, color, .. } => {
            fill(*rect, *color).into_iter().collect()
        }
        PaintCmd::Gradient { rect, gradient, .. } => {
            gradient.stops.first().and_then(|s| fill(*rect, s.color)).into_iter().collect()
        }
        PaintCmd::FillRing { outer, inner, color, .. } => {
            let (right, bottom) = (inner.x + inner.width, inner.y + inner.height);
            let sides = [
                Rect { height: inner.y - outer.y, ..*outer },
                Rect { y: bottom, height: outer.y + outer.height - bottom, ..*outer },
                Rect { width: inner.x - outer.x, ..*outer },
                Rect { x: right, width: outer.x + outer.width - right, ..*outer },
            ];
            sides.into_iter().filter_map(|side| fill(side, *color)).collect()
        }
        _ => Vec::new(),
    }
}

fn is_hidden(opacity: f32) -> bool {
    opacity.is_nan() || opacity <= 0.0
}

/// Where a layer is.
struct Span {
    /// The index of the command after its `PopLayer`.
    end: usize,
    /// The pixels it may paint, on the page: left, top, right, bottom. `None` for none.
    area: Option<[i32; 4]>,
}

/// The span of each `PushLayer` in turn, but for those inside a hidden layer.
fn layer_spans(cmds: &[PaintCmd], page: [i32; 4], fonts: &FontDb) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut shown = page;
    // How many layers are open from the hidden one on.
    let mut hidden = 0;
    for (i, cmd) in cmds.iter().enumerate() {
        match cmd {
            PaintCmd::Clip { rect, .. } => shown = Clip::new(rect.as_ref(), &[], page).area,
            PaintCmd::PushLayer { .. } if hidden > 0 => hidden += 1,
            PaintCmd::PushLayer { opacity } => {
                hidden = is_hidden(*opacity) as usize;
                open.push(spans.len());
                spans.push(Span { end: cmds.len(), area: None });
            }
            PaintCmd::PopLayer if hidden > 1 => hidden -= 1,
            PaintCmd::PopLayer => {
                hidden = 0;
                if let Some(n) = open.pop() {
                    spans[n].end = i + 1;
                    let area = spans[n].area;
                    if let Some(outer) = open.last() {
                        spans[*outer].area = join(spans[*outer].area, area);
                    }
                }
            }
            _ => {
                if let (0, Some(n)) = (hidden, open.last()) {
                    spans[*n].area = join(spans[*n].area, cmd_area(cmd, shown, fonts));
                }
            }
        }
    }
    // Those without an end go on to that of the list.
    while let Some(n) = open.pop() {
        if let Some(outer) = open.last() {
            spans[*outer].area = join(spans[*outer].area, spans[n].area);
        }
    }
    spans
}

fn join(a: Option<[i32; 4]>, b: Option<[i32; 4]>) -> Option<[i32; 4]> {
    let (Some(p), Some(q)) = (a, b) else { return a.or(b) };
    Some([p[0].min(q[0]), p[1].min(q[1]), p[2].max(q[2]), p[3].max(q[3])])
}

/// The pixels of `page` that `cmd` may paint, and perhaps some around them.
fn cmd_area(cmd: &PaintCmd, page: [i32; 4], fonts: &FontDb) -> Option<[i32; 4]> {
    // One more on each side, as edges are rounded and a rect has at least one pixel.
    let pixels = |left: f32, top: f32, right: f32, bottom: f32| {
        let left = (left.floor() as i32).saturating_sub(1).max(page[0]);
        let top = (top.floor() as i32).saturating_sub(1).max(page[1]);
        let right = (right.ceil() as i32).saturating_add(1).min(page[2]);
        let bottom = (bottom.ceil() as i32).saturating_add(1).min(page[3]);
        (left < right && top < bottom).then_some([left, top, right, bottom])
    };
    let of_rect = |r: &Rect, around: f32| {
        pixels(r.x - around, r.y - around, r.x + r.width + around, r.y + r.height + around)
    };
    match cmd {
        PaintCmd::FillRect { rect, .. }
        | PaintCmd::FillRound { rect, .. }
        | PaintCmd::FillRing { outer: rect, .. }
        | PaintCmd::Gradient { rect, .. }
        | PaintCmd::Image { dest: rect, .. } => of_rect(rect, 0.0),
        PaintCmd::FillPath { lines, clip, .. } => {
            let mut around = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            for [x0, y0, x1, y1] in lines {
                around = [around[0].min(x0.min(*x1)), around[1].min(y0.min(*y1)), around[2].max(x0.max(*x1)), around[3].max(y0.max(*y1))];
            }
            let [left, top, right, bottom] = around;
            pixels(left.max(clip.x), top.max(clip.y), right.min(clip.x + clip.width), bottom.min(clip.y + clip.height))
        }
        // The blur looks 3 times half of `blur` far, and its radius is rounded.
        PaintCmd::Shadow { rect, blur, spread, offset, .. } => {
            of_rect(&moved(rect, *offset), spread + blur.clamp(0.0, 256.0) * 1.5 + 3.0)
        }
        PaintCmd::GlyphRun { origin, text, font, ascent, .. } => {
            let mut area = None;
            place_glyphs(*origin, text, font, *ascent, fonts, |g, (x, y)| {
                if let Some([left, bottom, right, top]) = fonts.glyph_box(g.face, font.italic, g.glyph_id, font.size) {
                    // Rounding to whole pixels moves a mask by less than 3.
                    area = join(area, pixels(x + left - 2.0, y - top - 2.0, x + right + 2.0, y - bottom + 2.0));
                }
            });
            area
        }
        PaintCmd::PushLayer { .. } | PaintCmd::PopLayer | PaintCmd::Clip { .. } => None,
    }
}

/// Paints what `fill_rect` does, or a layer with an `opacity` that holds only that. The pixels are the
/// same, but a page can have many boxes of its own size, and this takes a fifth of the time or less.
/// `false` if there are few pixels: then nothing is painted.
fn fill_large(pixmap: &mut Pixmap, rect: &Rect, color: Rgba, opacity: Option<f32>) -> bool {
    let [x0, y0, x1, y1] = pixmap.clip().map(i64::from);
    // As `fill_rect` rounds. A rect that it does not paint is left to it.
    let snap = |start: f32, size: f32| {
        let first = (start + 0.5).floor();
        let end = (start + size + 0.5).floor().max(first + 1.0);
        let is_painted = start.is_finite() && size.is_finite() && size > 0.0 && start + size > 0.0;
        if is_painted { (first as i64, end as i64) } else { (0, 0) }
    };
    let ((left, right), (top, bottom)) = (snap(rect.x, rect.width), snap(rect.y, rect.height));
    let (left, top, right, bottom) = (left.max(x0), top.max(y0), right.min(x1), bottom.min(y1));
    if left >= right || top >= bottom || (right - left) * (bottom - top) < LARGE {
        return false;
    }
    // Each byte of a pixel goes by what it was only, so one of each value tells what becomes of all.
    let probe = || Pixmap::new(256, 1).expect("256x1 is a valid size");
    let fill = |p: &mut Pixmap| p.fill_rect(0.0, 0.0, 256.0, 1.0, rgba8(color));
    let mut all = probe();
    for (value, pixel) in (0..=255u8).zip(all.data_mut().chunks_exact_mut(4)) {
        pixel.fill(value);
    }
    match opacity {
        None => fill(&mut all),
        Some(opacity) => {
            let mut layer = probe();
            fill(&mut layer);
            all.composite(&layer, opacity);
        }
    }
    let after: [[u8; 256]; 4] = std::array::from_fn(|c| std::array::from_fn(|value| all.data()[value * 4 + c]));
    // An opaque color.
    let one = after.iter().all(|a| a[0] == a[255]).then_some(after.map(|a| a[0]));

    pixmap.paint_rows([left, top, right, bottom], |_, row| {
        for pixel in row.chunks_exact_mut(4) {
            match &one {
                Some(one) => pixel.copy_from_slice(one),
                None => {
                    for (byte, after) in pixel.iter_mut().zip(&after) {
                        *byte = after[*byte as usize];
                    }
                }
            }
        }
    });
    true
}

/// Any command but those of layers and clips. The round corners of an image are those of the pixmap's clip.
fn draw(cmd: &PaintCmd, pixmap: &mut Pixmap, fonts: &FontDb, images: &ImageStore, letters: &mut Letters) {
    let [left, top, right, bottom] = pixmap.clip();
    let (width, height) = (right.abs_diff(left), bottom.abs_diff(top));
    match cmd {
        PaintCmd::FillRect { rect, color } => {
            if !fill_large(pixmap, rect, *color, None) {
                pixmap.fill_rect(rect.x, rect.y, rect.width, rect.height, rgba8(*color));
            }
        }
        // No letter reaches 40 em, and to look at the outlines of all of a long page takes seconds.
        PaintCmd::GlyphRun { origin, font, .. } if (origin.1 - bottom as f32) > 40.0 * font.size => {}
        PaintCmd::GlyphRun { origin, text, font, color, ascent } => {
            place_glyphs(*origin, text, font, *ascent, fonts, |g, at| {
                let around = fonts
                    .glyph_box(g.face, font.italic, g.glyph_id, font.size)
                    .filter(|b| !is_off_page(*b, (at.0 - left as f32, at.1 - top as f32), width, height));
                if let Some(around) = around {
                    let own;
                    let bmp = if let FaceId::Page(rule) = g.face {
                        let Some(mask) = letters.get(rule, font, g.glyph_id, around, fonts) else { return };
                        mask
                    } else {
                        own = fonts.rasterize_indexed_glyph(g.face, font.italic, g.glyph_id, font.size);
                        &own
                    };
                    let gx = round_half_up(at.0 + bmp.left as f32) as i32;
                    let gy = round_half_up(at.1 - bmp.top as f32) as i32;
                    pixmap.blit_coverage(&bmp.coverage, bmp.width, bmp.height, gx, gy, rgba8(*color));
                }
            });
        }
        PaintCmd::FillRound { rect, corners, color } => {
            if let Some(mask) = Mask::inside(&round_rect(rect, corners), pixmap.clip()) {
                pixmap.fill_mask(&mask, rgba8(*color));
            }
        }
        PaintCmd::FillRing { outer, outer_corners, inner, inner_corners, color } => {
            let (outer, inner) = (round_rect(outer, outer_corners), round_rect(inner, inner_corners));
            if let Some(mask) = Mask::new(&outer, Some(&inner), pixmap.clip()) {
                pixmap.fill_mask(&mask, rgba8(*color));
            }
        }
        PaintCmd::FillPath { lines, even_odd, color, clip } => {
            let seen = Clip::new(Some(clip), &[], pixmap.clip()).area;
            for band in cmd_area(cmd, seen, fonts).map_or(Vec::new(), bands) {
                if let Some(Coverage { area: [x, y, right, bottom], data }) = cover(lines, band, *even_odd) {
                    let (width, height) = (x.abs_diff(right) as usize, y.abs_diff(bottom) as usize);
                    pixmap.fill_mask(&Mask { x, y, width, height, coverage: data }, rgba8(*color));
                }
            }
        }
        PaintCmd::Gradient { rect, corners, gradient } => draw_gradient(pixmap, rect, corners, gradient),
        PaintCmd::Shadow { rect, corners, color, blur, spread, offset } => {
            let shape = grown(&moved(rect, *offset), corners, *spread);
            if let Some(mask) = Mask::shadow(&shape, *blur, &round_rect(rect, corners), pixmap.clip()) {
                pixmap.fill_mask(&mask, rgba8(*color));
            }
        }
        PaintCmd::Image { dest, image, .. } => {
            pixmap.draw_image(images.get(*image), (dest.x, dest.y, dest.width, dest.height));
        }
        PaintCmd::PushLayer { .. } | PaintCmd::PopLayer | PaintCmd::Clip { .. } => {}
    }
}

/// Calls `f` with each glyph of a run and its place on the baseline.
fn place_glyphs(
    origin: (f32, f32),
    text: &str,
    font: &FontSpec,
    ascent: f32,
    fonts: &FontDb,
    mut f: impl FnMut(&ShapedGlyph, (f32, f32)),
) {
    let baseline = origin.1 + ascent;
    let mut pen_x = origin.0;
    for g in fonts.shape(text, font) {
        // `y_offset` points up and the page's y points down.
        f(&g, (pen_x + g.x_offset, baseline - g.y_offset));
        pen_x += g.x_advance;
    }
}

fn round_rect(r: &Rect, c: &Corners) -> RoundRect {
    RoundRect { x: r.x, y: r.y, width: r.width, height: r.height, rx: c.x, ry: c.y }
}

fn moved(r: &Rect, offset: (f32, f32)) -> Rect {
    Rect { x: r.x + offset.0, y: r.y + offset.1, ..*r }
}

/// `r` with `spread` more on each side. The round corners grow too, but one with a radius below the
/// spread less than by all of it (CSS Backgrounds 3 §6.1.1). starfish-rs has none of that, but Chrome has.
fn grown(r: &Rect, corners: &Corners, spread: f32) -> RoundRect {
    let cube = |v: f32| v * v * v;
    let grow = |radii: &[f32; 4]| {
        std::array::from_fn(|i| {
            let (x, y) = (corners.x[i], corners.y[i]);
            if x <= 0.0 || y <= 0.0 {
                return 0.0;
            }
            // How much of the box's sides the corner takes: a circle stays one.
            let taken = (2.0 * (x / r.width).min(y / r.height)).min(1.0);
            let less = if radii[i] < spread { cube(1.0 - radii[i] / spread) * (1.0 - cube(taken)) } else { 0.0 };
            (radii[i] + spread * (1.0 - less)).max(0.0)
        })
    };
    RoundRect {
        x: r.x - spread,
        y: r.y - spread,
        width: r.width + 2.0 * spread,
        height: r.height + 2.0 * spread,
        rx: grow(&corners.x),
        ry: grow(&corners.y),
    }
}

/// Whether a gradient in a square box is opaque and goes straight across or down: then all of its
/// columns or rows are equal.
fn is_straight(corners: &Corners, gradient: &LinearGradient) -> bool {
    let along_a_side = matches!(gradient.line, GradientLine::Angle(degrees) if degrees % 90.0 == 0.0);
    along_a_side && corners.is_square() && gradient.stops.iter().all(|s| s.color.a == 255)
}

fn draw_gradient(pixmap: &mut Pixmap, rect: &Rect, corners: &Corners, gradient: &LinearGradient) {
    let mut shape = round_rect(rect, corners);
    if corners.is_square() {
        if rect.x + rect.width <= 0.0 || rect.y + rect.height <= 0.0 {
            return;
        }
        shape = round_rect(&snapped(rect), corners);
    }
    let (width, height) = (rect.width as f64, rect.height as f64);
    let (dx, dy) = match gradient.line {
        GradientLine::Angle(degrees) => {
            let (sin, cos) = sin_cos(degrees);
            (sin, -cos)
        }
        // The other two corners have the color in the middle.
        GradientLine::Corner { right, bottom } => {
            let diagonal = (width * width + height * height).sqrt();
            let sign = |positive: bool| if positive { 1.0 } else { -1.0 };
            (sign(right) * height / diagonal, sign(bottom) * width / diagonal)
        }
    };
    let length = (width * dx).abs() + (height * dy).abs();
    let (cx, cy) = (rect.x as f64 + width / 2.0, rect.y as f64 + height / 2.0);
    let at = |t: f64| ((cx + dx * length * t) as f32, (cy + dy * length * t) as f32);
    let places = stop_places(&gradient.stops, length as f32);
    let stops: Vec<Stop> =
        gradient.stops.iter().zip(places).map(|(s, at)| Stop { at, color: rgba8(s.color) }).collect();
    if is_straight(corners, gradient) {
        draw_straight(pixmap, &shape, at(-0.5), at(0.5), &stops);
    } else if let Some(mask) = Mask::inside(&shape, pixmap.clip()) {
        pixmap.fill_gradient(&mask, at(-0.5), at(0.5), &stops);
    }
}

/// `fill_gradient` of a gradient that `is_straight`, in the whole pixels of `shape`: one row or column
/// has all the colors.
fn draw_straight(pixmap: &mut Pixmap, shape: &RoundRect, from: (f32, f32), to: (f32, f32), stops: &[Stop]) {
    let [x0, y0, x1, y1] = pixmap.clip();
    // The casts keep what is far away in range.
    let (left, right) = ((shape.x as i32).max(x0), ((shape.x + shape.width) as i32).min(x1));
    let (top, bottom) = ((shape.y as i32).max(y0), ((shape.y + shape.height) as i32).min(y1));
    if left >= right || top >= bottom {
        return;
    }
    let is_across = from.1 == to.1;
    let (width, height) = (left.abs_diff(right), top.abs_diff(bottom));
    let (long, high) = if is_across { (width, 1) } else { (1, height) };
    let mut strip = Pixmap::new_at(left, top, long, high).expect("the sides are not 0");
    let (long, high) = (long as usize, high as usize);
    strip.fill_gradient(&Mask { x: left, y: top, width: long, height: high, coverage: vec![255; long * high] }, from, to, stops);
    // Nothing is painted if a place is not finite.
    if strip.data()[3] != 255 {
        return;
    }
    pixmap.paint_rows([left, top, right, bottom].map(i64::from), |y, row| {
        if is_across {
            row.copy_from_slice(strip.data());
        } else {
            let color = &strip.data()[(y - top as i64) as usize * 4..][..4];
            for pixel in row.chunks_exact_mut(4) {
                pixel.copy_from_slice(color);
            }
        }
    });
}

/// Where the stops are on a line of `length` px, whose end is 1 (CSS Images 3 §3.4.3): none before
/// one that is ahead of it in the list, and those without a position evenly between their neighbors.
fn stop_places(stops: &[GradientStop], length: f32) -> Vec<f32> {
    let mut places: Vec<f32> = Vec::with_capacity(stops.len());
    for (i, stop) in stops.iter().enumerate() {
        let place = match stop.pos {
            Some(Length::Percent(v)) => v / 100.0,
            Some(Length::Px(v)) if length > 0.0 => v / length,
            Some(Length::Px(_)) => 0.0,
            Some(Length::Calc { percent, px }) if length > 0.0 => percent / 100.0 + px / length,
            Some(Length::Calc { percent, .. }) => percent / 100.0,
            _ if i == 0 => 0.0,
            _ if i + 1 == stops.len() => 1.0,
            _ => continue,
        };
        // How many before it have none.
        let gap = i - places.len();
        let last = places.last().copied().unwrap_or(place);
        let place = place.max(last);
        let step = (place - last) / (gap + 1) as f32;
        places.extend((1..=gap).map(|k| last + step * k as f32));
        places.push(place);
    }
    places
}

/// The whole pixels that `fill_rect` takes for `r`, which are none if it is empty.
pub(crate) fn snapped(r: &Rect) -> Rect {
    let snap = |start: f32, size: f32| {
        let first = round_half_up(start);
        (first, if size > 0.0 { (round_half_up(start + size) - first).max(1.0) } else { 0.0 })
    };
    let ((x, width), (y, height)) = (snap(r.x, r.width), snap(r.y, r.height));
    Rect { x, y, width, height }
}

/// `v.round()`, but halves below 0 go up as those above 0 do. A box or a line of text then moves as
/// one when it is partly off the page. Chrome rounds this way; starfish-rs takes -0.5 to -1.
pub(crate) fn round_half_up(v: f32) -> f32 {
    let nearest = v.round();
    if nearest - v == -0.5 { nearest + 1.0 } else { nearest }
}

/// Whether a glyph with this `FontDb::glyph_box` cannot have a pixel in an area of this size when its pen is at `at` from
/// the corner of that.
/// Never true if `at` is not finite.
fn is_off_page([left, bottom, right, top]: [f32; 4], at: (f32, f32), width: u32, height: u32) -> bool {
    // Rounding to whole pixels moves a mask by less than 3, and `f32` is less exact far from 0.
    let slack = |at: f32, a: f32, b: f32| 3.0 + (at.abs() + a.abs() + b.abs()) * 1e-6;
    let (dx, dy) = (slack(at.0, left, right), slack(at.1, bottom, top));
    at.0 + right + dx < 0.0
        || at.0 + left - dx > width as f32
        || at.1 - bottom + dy < 0.0
        || at.1 - top - dy > height as f32
}

fn rgba8(c: Rgba) -> [u8; 4] {
    [c.r, c.g, c.b, c.a]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{fonts, plain};
    use starfish_css::parse_stylesheet;
    use starfish_font::{Families, PageFace};

    const RED: Rgba = Rgba { r: 255, g: 0, b: 0, a: 255 };

    fn letters_within(left: usize) -> Letters {
        Letters { masks: BTreeMap::new(), bytes: 0, left }
    }

    /// The fonts with one of the page, and its name in a `font-family`. Every letter is a box.
    fn with_page_face() -> (FontDb, FontSpec) {
        let mut fonts = fonts();
        fonts.set_page_faces(parse_stylesheet("@font-face{font-family:F;src:url(f)}").font_faces);
        let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/m5/fonts/400.ttf")).unwrap();
        let face = starfish_ttf::Face::parse(file).unwrap();
        let boxes = face.check(&mut 100_000).unwrap();
        fonts.put_page_face(0, PageFace::Ready(face, boxes));
        let families = fonts.families(&["F".to_string()], 400, false);
        (fonts, FontSpec { families, ..plain(20.0) })
    }

    #[test]
    fn letters_of_the_page_take_time() {
        let (fonts, font) = with_page_face();
        let glyph = fonts.shape("x", &font)[0].glyph_id;
        // As if it were a box of 8 x 8 px, with 2 more each way.
        // The outline has four points, and two lines that are not level, of 14 px.
        let made = 4 * POINT_COST + 2 * LINE_COST + 28 * CROSS_COST + 100 * MASK_COST;
        let drawn = LETTER_COST + 100 * INK_COST;
        let draws = |left: usize| {
            let mut letters = letters_within(left);
            let is_drawn = [(); 3].map(|_| letters.get(0, &font, glyph, [0.0, 0.0, 8.0, 8.0], &fonts).is_some());
            (is_drawn, letters.left, letters.bytes)
        };
        assert_eq!(draws(made + 3 * drawn), ([true; 3], 0, 100));
        assert_eq!(draws(made + 3 * drawn - 1), ([true, true, false], drawn - 1, 100));
        assert_eq!(draws(0), ([false; 3], 0, 0));
    }

    #[test]
    fn a_letter_of_the_page_has_a_largest_size() {
        let (fonts, font) = with_page_face();
        let glyph = fonts.shape("x", &font)[0].glyph_id;
        let is_drawn = |width: f32| letters_within(LETTERS).get(0, &font, glyph, [0.0, 0.0, width - 2.0, 8190.0], &fonts).is_some();
        assert_eq!([is_drawn(4096.0), is_drawn(4097.0)], [true, false]);
    }

    /// The masks go when there are too many bytes, and are made again.
    #[test]
    fn few_letters_of_the_page_are_kept() {
        let (fonts, font) = with_page_face();
        let glyph = fonts.shape("x", &font)[0].glyph_id;
        let mut letters = letters_within(LETTERS);
        let mut kept = |size: f32| {
            letters.get(0, &FontSpec { size, ..font }, glyph, [0.0, 0.0, 4094.0, 4094.0], &fonts);
            letters.masks.len()
        };
        assert_eq!([20.0, 20.0, 21.0, 22.0, 23.0].map(&mut kept), [1, 1, 2, 3, 1]);
    }

    /// The letters of the fonts of the system are there without any time.
    #[test]
    fn only_letters_of_the_page_are_left_out() {
        let (fonts, font) = with_page_face();
        let ink = |families: Families, left: usize| {
            let mut pm = Pixmap::new(40, 40).unwrap();
            let run = PaintCmd::GlyphRun { origin: (5.0, 5.0), text: "x".to_string(), font: FontSpec { families, ..font }, color: RED, ascent: 20.0 };
            draw(&run, &mut pm, &fonts, &ImageStore::new(), &mut letters_within(left));
            (0..1600).filter(|i| pm.pixel(i % 40, i / 40).unwrap()[3] > 0).count() > 0
        };
        assert_eq!([ink(font.families, LETTERS), ink(font.families, 0), ink(Families::SANS, 0)], [true, false, true]);
    }
    const WHITE: Option<[u8; 4]> = Some([255; 4]);

    fn run(text: &str, x: f32) -> PaintCmd {
        PaintCmd::GlyphRun {
            origin: (x, 2.0),
            text: text.to_string(),
            font: plain(16.0),
            color: RED,
            ascent: 15.0,
        }
    }

    #[test]
    fn fill_rect_paints_red() {
        let rect = Rect { x: 0.0, y: 0.0, width: 3.0, height: 4.0 };
        let pm = rasterize(&[PaintCmd::FillRect { rect, color: RED }], 4, 4, &fonts(), &ImageStore::new());
        assert_eq!(pm.pixel(1, 1), Some([255, 0, 0, 255]));
        assert_eq!(pm.pixel(3, 1), WHITE);
    }

    #[test]
    fn later_commands_paint_over_earlier_ones() {
        let rect = Rect { x: 0.0, y: 0.0, width: 2.0, height: 2.0 };
        let blue = Rgba { r: 0, g: 0, b: 255, a: 255 };
        let cmds = [PaintCmd::FillRect { rect, color: RED }, PaintCmd::FillRect { rect, color: blue }];
        assert_eq!(rasterize(&cmds, 2, 2, &fonts(), &ImageStore::new()).pixel(0, 0), Some([0, 0, 255, 255]));
    }

    #[test]
    fn empty_size_gives_one_white_pixel() {
        let pm = rasterize(&[], 0, 5, &fonts(), &ImageStore::new());
        assert_eq!((pm.width(), pm.height(), pm.pixel(0, 0)), (1, 1, WHITE));
    }

    #[test]
    fn glyphs_stand_where_the_pen_is() {
        let fonts = fonts();
        // The stem of "l" is the only ink, so its place is that of the second glyph's mask.
        let pm = rasterize(&[run(" l", 3.0)], 30, 24, &fonts, &ImageStore::new());
        let glyphs = fonts.shape(" l", &plain(16.0));
        let l = fonts.rasterize_indexed_glyph(glyphs[1].face, false, glyphs[1].glyph_id, 16.0);
        let left = (3.0 + glyphs[0].x_advance + l.left as f32).round() as u32;
        let top = (17.0 - l.top as f32).round() as u32;
        for y in 0..24 {
            for x in 0..30 {
                let inside = (left..left + l.width as u32).contains(&x) && (top..top + l.height as u32).contains(&y);
                let cov = if inside { l.coverage[(y - top) as usize * l.width + (x - left) as usize] } else { 0 };
                assert_eq!(pm.pixel(x, y) != WHITE, cov != 0, "at {x},{y}");
            }
        }
    }

    #[test]
    fn only_glyphs_off_the_page_are_left_out() {
        let fonts = fonts();
        let cases = [("g", 16.0, false), ("\u{c9}", 40.0, false), ("/", 7.3, false), ("/", 40.0, true)];
        for (text, size, italic) in cases {
            let g = fonts.shape(text, &plain(size))[0];
            let b = fonts.glyph_box(g.face, italic, g.glyph_id, size).unwrap();
            let bmp = fonts.rasterize_indexed_glyph(g.face, italic, g.glyph_id, size);
            for step in -300..400 {
                let at = step as f32 * 0.3;
                for pen in [(at, 20.0), (5.0, at)] {
                    let x = (pen.0 + bmp.left as f32).round() as i32;
                    let y = (pen.1 - bmp.top as f32).round() as i32;
                    // How far the mask is from a page of 30 by 24 px.
                    let far = (x - 30).max(-x - bmp.width as i32).max(y - 24).max(-y - bmp.height as i32);
                    let off = is_off_page(b, pen, 30, 24);
                    assert!(!off || far >= 0, "{text} at {pen:?} is on the page");
                    assert!(off || far < 6, "{text} at {pen:?} is off the page");
                }
            }
        }
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(!is_off_page([0.0, 0.0, 9.0, 9.0], (bad, 5.0), 30, 24));
        }
    }

    #[test]
    fn a_slanted_letter_is_drawn_past_its_advance() {
        let fonts = fonts();
        let italic = |x: f32| PaintCmd::GlyphRun {
            origin: (x, 0.0),
            text: "l".to_string(),
            font: FontSpec { italic: true, letter_spacing: -4.0, ..plain(40.0) },
            color: RED,
            ascent: 38.0,
        };
        // The columns with ink in the topmost row of the letter, which goes from 30.4 px up to 0.
        let ink = |x: f32| {
            let pm = rasterize(&[italic(x)], 40, 50, &fonts, &ImageStore::new());
            (0..40).filter(|&x| pm.pixel(x, 9) != WHITE).collect::<Vec<u32>>()
        };
        // The advance is 11.1 - 4.
        assert_eq!(ink(0.0), [10, 11, 12, 13, 14]);
        // Off the page but for its foot, then but for its top.
        assert_eq!(ink(30.0), []);
        assert_eq!(ink(-12.0), [0, 1, 2]);
    }

    #[test]
    fn a_slanted_letter_is_whole_in_a_layer() {
        let cmd = PaintCmd::GlyphRun {
            origin: (0.0, 0.0),
            text: "l".to_string(),
            font: FontSpec { italic: true, ..plain(40.0) },
            color: Rgba { r: 0, g: 0, b: 0, a: 255 },
            ascent: 38.0,
        };
        // The layer is as large as what is in it.
        let layer = [PaintCmd::PushLayer { opacity: 0.5 }, cmd.clone(), PaintCmd::PopLayer];
        let pm = rasterize(&layer, 40, 50, &fonts(), &ImageStore::new());
        let direct = rasterize(&[cmd], 40, 50, &fonts(), &ImageStore::new());
        for (x, y) in (0..50).flat_map(|y| (0..40).map(move |x| (x, y))) {
            let [full, half] = [&direct, &pm].map(|pm| 255 - pm.pixel(x, y).unwrap()[0] as i32);
            assert!((full - 2 * half).abs() <= 2, "at {x},{y}: {full}, {half}");
        }
    }

    #[test]
    fn letters_near_the_end_of_the_page_are_drawn() {
        // The baseline is at the top of the run, so a run below the page still reaches into it.
        let is_seen = |y: f32| {
            let mut cmd = run("l", 3.0);
            if let PaintCmd::GlyphRun { origin, ascent, .. } = &mut cmd {
                (origin.1, *ascent) = (y, 0.0);
            }
            let pm = rasterize(&[cmd], 20, 24, &fonts(), &ImageStore::new());
            (0..20).any(|x| (0..24).any(|y| pm.pixel(x, y) != WHITE))
        };
        assert_eq!([20.0, 30.0, 60.0, 1e6].map(is_seen), [true, true, false, false]);
    }

    #[test]
    fn halves_go_up_and_all_else_to_the_nearest() {
        let cases = [(-1.5, -1.0), (-0.5, 0.0), (0.5, 1.0), (1.5, 2.0), (-0.75, -1.0), (-0.25, 0.0), (-2.0, -2.0)];
        for (v, want) in cases {
            assert_eq!(round_half_up(v), want, "{v}");
        }
        // Where `(v + 0.5).floor()` is wrong.
        for v in [0.49999997, -0.50000006, 8388609.0, -8388609.0, f32::MAX, f32::NEG_INFINITY] {
            assert_eq!(round_half_up(v), v.round(), "{v}");
        }
        assert!(round_half_up(f32::NAN).is_nan());
    }

    #[test]
    fn text_cut_by_an_edge_stays_in_line() {
        // The last column and row with ink.
        let end = |text: &str, at: (f32, f32)| {
            let mut cmd = run(text, 0.0);
            if let PaintCmd::GlyphRun { origin, .. } = &mut cmd {
                *origin = at;
            }
            let pm = rasterize(&[cmd], 24, 24, &fonts(), &ImageStore::new());
            let ink = |x: u32, y: u32| pm.pixel(x, y) != WHITE;
            let column = (0..24).rev().find(|&x| (0..24).any(|y| ink(x, y)));
            (column.unwrap(), (0..24).rev().find(|&y| (0..24).any(|x| ink(x, y))).unwrap())
        };
        // The baseline is at 11.5: the top of "x" is at 2.5, but that of "l" at -0.5.
        assert_eq!((end("x", (0.0, -3.5)).1, end("l", (0.0, -3.5)).1), (11, 11));
        // The left of "l" is at 1.5, then at -1.5.
        assert_eq!(end("l", (0.5, 0.0)).0, end("l", (-2.5, 0.0)).0 + 3);
    }

    #[test]
    fn a_run_that_starts_off_the_page_reaches_into_it() {
        let pm = rasterize(&[run(&"l".repeat(80), -100.0)], 200, 24, &fonts(), &ImageStore::new());
        let inked = |from: u32| (from..from + 20).any(|x| (0..24).any(|y| pm.pixel(x, y) != WHITE));
        assert!((0..200).step_by(20).all(inked));
    }

    #[test]
    fn runs_off_the_page_are_cut() {
        let cmds = [run("Hi", -5.0), run("Hi", 1e30), run("Hi", f32::NAN), run("Hi", f32::NEG_INFINITY)];
        assert_eq!(rasterize(&cmds, 8, 8, &fonts(), &ImageStore::new()).width(), 8);
    }

    const BLUE: Rgba = Rgba { r: 0, g: 0, b: 255, a: 255 };
    const BLACK: Rgba = Rgba { r: 0, g: 0, b: 0, a: 255 };

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect { x, y, width, height }
    }

    fn fill(r: Rect, color: Rgba) -> PaintCmd {
        PaintCmd::FillRect { rect: r, color }
    }

    fn round(r: f32) -> Corners {
        Corners { x: [r; 4], y: [r; 4] }
    }

    /// On a page of 40 x 40.
    fn draw_all(cmds: &[PaintCmd]) -> Pixmap {
        rasterize(cmds, 40, 40, &fonts(), &ImageStore::new())
    }

    fn rgb(pm: &Pixmap, x: u32, y: u32) -> [u8; 3] {
        let [r, g, b, _] = pm.pixel(x, y).unwrap();
        [r, g, b]
    }

    fn layer(opacity: f32, inside: &[PaintCmd]) -> Vec<PaintCmd> {
        [&[PaintCmd::PushLayer { opacity }], inside, &[PaintCmd::PopLayer]].concat()
    }

    #[test]
    fn rounded_fills_and_rings() {
        let square = rect(4.0, 4.0, 32.0, 32.0);
        let pm = draw_all(&[PaintCmd::FillRound { rect: square, corners: round(16.0), color: RED }]);
        assert_eq!([(4, 4), (20, 6), (20, 20)].map(|(x, y)| rgb(&pm, x, y)), [[255; 3], [255, 0, 0], [255, 0, 0]]);
        let ring = |inner: Rect| {
            let (outer_corners, inner_corners) = (round(16.0), round(12.0));
            draw_all(&[PaintCmd::FillRing { outer: square, outer_corners, inner, inner_corners, color: RED }])
        };
        let pm = ring(rect(8.0, 8.0, 24.0, 24.0));
        assert_eq!([(4, 4), (20, 6), (20, 20)].map(|(x, y)| rgb(&pm, x, y)), [[255; 3], [255, 0, 0], [255; 3]]);
        assert_eq!(rgb(&ring(rect(20.0, 20.0, 0.0, 24.0)), 20, 20), [255, 0, 0]);
    }

    fn path(points: &[(f32, f32)], clip: Rect) -> PaintCmd {
        let ends = points.iter().zip(points.iter().cycle().skip(1));
        let lines = ends.map(|(a, b)| [a.0, a.1, b.0, b.1]).collect();
        PaintCmd::FillPath { lines, even_odd: false, color: BLACK, clip }
    }

    #[test]
    fn a_path_is_filled_inside_its_clip() {
        let square = path(&[(-9.0, 4.5), (20.5, 4.5), (20.5, 90.0), (-9.0, 90.0)], rect(2.0, 1.0, 30.0, 30.0));
        let seen = |cmds: &[PaintCmd]| {
            let pm = draw_all(cmds);
            [(1, 9), (2, 9), (9, 3), (9, 4), (19, 9), (20, 9), (21, 9), (9, 30), (9, 31)].map(|(x, y)| rgb(&pm, x, y)[0])
        };
        let want = [255, 0, 255, 127, 0, 127, 255, 0, 255];
        assert_eq!(seen(&[square.clone()]), want);
        // In a layer and in the clip of the page, too.
        assert_eq!(seen(&layer(1.0, &[square.clone()])), want);
        let clip = PaintCmd::Clip { rect: Some(rect(0.0, 0.0, 20.0, 9.0)), round: Vec::new() };
        assert_eq!(seen(&[clip, square]), [255, 255, 255, 127, 255, 255, 255, 255, 255]);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(rgb(&draw_all(&[path(&[(0.0, 0.0), (bad, 0.0), (9.0, 30.0)], rect(0.0, 0.0, 40.0, 40.0))]), 5, 5), [255; 3]);
        }
    }

    #[test]
    fn a_large_path_has_no_seams() {
        // An edge that goes down at 45 degrees, on a page with more pixels than `cover` takes: the second band starts at 998.
        let clip = rect(0.0, 0.0, 4200.0, 1100.0);
        let cmd = path(&[(0.0, 0.0), (4200.0, 0.0), (4200.0, 1100.0), (1100.0, 1100.0)], clip);
        assert_eq!(bands([0, 0, 4200, 1100]), [[0, 0, 4200, 998], [0, 998, 4200, 1100]]);
        let pm = rasterize(&[cmd], 4200, 1100, &fonts(), &ImageStore::new());
        for y in 1..1099 {
            let [before, half, after, last] = [y - 1, y, y + 1, 4199].map(|x| pm.pixel(x, y).unwrap()[0]);
            assert!((before, after, last) == (255, 0, 0) && matches!(half, 127 | 128), "row {y}: {before} {half} {after} {last}");
        }
    }

    #[test]
    fn a_path_takes_its_time() {
        // As `rects_beyond_the_time`: what goes over the limit is not drawn.
        let cmd = path(&[(0.0, 0.0), (40.0, 0.0), (40.0, 40.0), (0.0, 40.0)], rect(0.0, 0.0, 40.0, 40.0));
        let one = cost(&cmd, [0, 0, 40, 40], &[], &fonts(), &ImageStore::new());
        assert!(one >= 40 * 40, "{one}");
        let drawn = |work: usize| {
            let limits = Limits { work, ..LIMITS };
            rgb(&rasterize_within(limits, &[cmd.clone()], 40, 40, &fonts(), &ImageStore::new()), 9, 9)[0]
        };
        assert_eq!([drawn(one), drawn(one - 1)], [0, 255]);
        // Its lines count too, but only where they are in the way.
        let many = |y: f32| PaintCmd::FillPath {
            lines: vec![[0.0, y, 1e9, y + 1e9]; 1000],
            even_odd: false,
            color: BLACK,
            clip: rect(0.0, 0.0, 40.0, 40.0),
        };
        let [seen, below] = [0.0, 41.0].map(|y| cost(&many(y), [0, 0, 40, 40], &[], &fonts(), &ImageStore::new()));
        assert!(seen > 1000 * 80 && below == 0, "{seen} {below}");
        // A line below the area takes no steps, and what the clip cuts off no pixels.
        let costs = |lines: Vec<[f32; 4]>, side: f32| {
            let cmd = PaintCmd::FillPath { lines, even_odd: false, color: BLACK, clip: rect(0.0, 0.0, side, side) };
            cost(&cmd, [0, 0, 400, 400], &[], &fonts(), &ImageStore::new())
        };
        let (across, beneath) = ([0.0, 0.0, 400.0, 400.0], [0.0, 500.0, 400.0, 900.0]);
        assert_eq!(costs(vec![across, beneath], 400.0), costs(vec![across, [0.0; 4]], 400.0));
        assert!(costs(vec![across], 40.0) * 50 < costs(vec![across], 400.0));
    }

    #[test]
    fn shadows_go_around_their_box() {
        let shadow = |blur: f32, spread: f32, corners: Corners| {
            let (rect, offset) = (rect(10.0, 10.0, 10.0, 10.0), (6.0, 4.0));
            draw_all(&[PaintCmd::Shadow { rect, corners, color: BLACK, blur, spread, offset }])
        };
        let seen = |pm: &Pixmap| [(15, 15), (22, 20), (27, 25), (14, 13), (12, 21)].map(|(x, y)| rgb(pm, x, y)[0]);
        assert_eq!(seen(&shadow(0.0, 0.0, round(0.0))), [255, 0, 255, 255, 255]);
        // From (14, 12) to (28, 26), less the box.
        assert_eq!(seen(&shadow(0.0, 2.0, round(0.0))), [255, 0, 0, 255, 255]);
        // Its corners grow with it only if they are round.
        assert_eq!(rgb(&shadow(0.0, 2.0, round(3.0)), 27, 25), [255; 3]);
        let radius = |w: f32, r: f32, spread: f32| grown(&rect(0.0, 0.0, w, 30.0), &round(r), spread).rx[0];
        // 3 + 6 * (1 - 1 / 8), and all of the spread for a circle.
        assert!((radius(1e4, 3.0, 6.0) - 8.25).abs() < 1e-3);
        assert_eq!([radius(1e4, 6.0, 6.0), radius(30.0, 15.0, 20.0), radius(30.0, 5.0, -6.0)], [12.0, 35.0, 0.0]);
        // Chrome 159 has 19.6 to 19.7.
        assert!((radius(30.0, 6.0, 20.0) - 19.58).abs() < 0.01);
        assert_eq!(seen(&shadow(0.0, -6.0, round(0.0))), [255; 5]);
        let blurred = seen(&shadow(6.0, 0.0, round(0.0)));
        assert!(blurred[0] == 255 && (1..255).contains(&blurred[1]) && (1..255).contains(&blurred[4]), "{blurred:?}");
    }

    #[test]
    fn gradients_go_along_their_line() {
        let gradient = |line: GradientLine, r: Rect| {
            let stop = |color| GradientStop { color, pos: None };
            let gradient = LinearGradient { line, stops: vec![stop(BLACK), stop(Rgba { r: 255, ..BLACK })] };
            let pm = draw_all(&[PaintCmd::Gradient { rect: r, corners: round(0.0), gradient }]);
            // Top left, top right, bottom left, bottom right.
            [(0, 0), (39, 0), (0, 19), (39, 19)].map(|(x, y)| pm.pixel(x, y).unwrap()[0])
        };
        let wide = rect(0.0, 0.0, 40.0, 20.0);
        let corner = |right: bool, bottom: bool| GradientLine::Corner { right, bottom };
        for (line, want) in [
            (GradientLine::Angle(0.0), [249, 249, 6, 6]),
            (GradientLine::Angle(90.0), [3, 252, 3, 252]),
            (GradientLine::Angle(180.0), [6, 6, 249, 249]),
            (GradientLine::Angle(-90.0), [252, 3, 252, 3]),
            // The other two corners have the color of the middle.
            (corner(true, true), [5, 128, 127, 250]),
            (corner(false, false), [250, 127, 128, 5]),
            (corner(true, false), [127, 250, 5, 128]),
        ] {
            let got = gradient(line, wide);
            assert!(got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 1), "{line:?}: {got:?}, not {want:?}");
        }
        // Its pixels are those of a rect: 19.6 is 20, and one that is narrow has one.
        let narrow = rect(0.0, 0.0, 0.2, 19.6);
        let got = gradient(GradientLine::Angle(180.0), narrow);
        assert!(got[0] < 9 && got[1] == 255 && got[2] > 246, "{got:?}");
        assert_eq!(gradient(GradientLine::Angle(0.0), rect(-9.0, 0.0, 8.9, 20.0)), [255; 4]);
    }

    #[test]
    fn stops_are_in_order_and_evenly_apart() {
        use Length::{Calc, Percent, Px};
        let places = |pos: &[Option<Length>], length: f32| {
            stop_places(&pos.iter().map(|&pos| GradientStop { color: RED, pos }).collect::<Vec<_>>(), length)
        };
        assert_eq!(places(&[None, None, None], 200.0), [0.0, 0.5, 1.0]);
        assert_eq!(places(&[None, Some(Px(50.0)), None, None, Some(Percent(100.0))], 200.0), [0.0, 0.25, 0.5, 0.75, 1.0]);
        assert_eq!(places(&[Some(Percent(50.0)), Some(Percent(20.0)), None], 200.0), [0.5, 0.5, 1.0]);
        let calc = Some(Calc { percent: 25.0, px: 50.0 });
        assert_eq!(places(&[calc, calc], 200.0), [0.5, 0.5]);
        assert_eq!(places(&[calc, calc], 0.0), [0.25, 0.25]);
        assert_eq!(places(&[Some(Percent(150.0)), None, None], 200.0), [1.5, 1.5, 1.5]);
        assert_eq!(places(&[Some(Px(-50.0)), Some(Px(5.0))], 0.0), [0.0, 0.0]);
    }

    #[test]
    fn images_fill_their_rect() {
        let mut images = ImageStore::new();
        images.add(starfish_raster::Image::new(1, 1, vec![9; 4]).unwrap());
        let image = images.add(starfish_raster::Image::new(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]).unwrap());
        let pm = rasterize(&[PaintCmd::Image { dest: rect(1.0, 2.0, 2.0, 1.0), corners: round(0.0), image }], 4, 4, &fonts(), &images);
        assert_eq!([(1, 2), (2, 2), (3, 2)].map(|(x, y)| rgb(&pm, x, y)), [[255, 0, 0], [0, 0, 255], [255; 3]]);
    }

    /// One command of each kind, partly off the page of 40 x 40.
    fn one_of_each() -> Vec<PaintCmd> {
        let r = rect(-3.4, 20.3, 17.2, 25.1);
        let stop = |color| GradientStop { color, pos: None };
        let gradient = LinearGradient { line: GradientLine::Angle(30.0), stops: vec![stop(RED), stop(BLUE)] };
        let shadow = |blur: f32, spread: f32| PaintCmd::Shadow {
            rect: rect(25.0, 5.0, 4.0, 4.0),
            corners: round(1.0),
            color: BLACK,
            blur,
            spread,
            offset: (2.5, 6.5),
        };
        vec![
            fill(r, RED),
            fill(rect(38.6, 3.0, 0.1, 0.1), RED),
            run("gjf\u{c9}", 7.3),
            PaintCmd::FillRound { rect: r, corners: round(5.0), color: BLUE },
            PaintCmd::FillRing {
                outer: r,
                outer_corners: round(5.0),
                inner: rect(0.0, 24.0, 9.0, 9.0),
                inner_corners: round(3.0),
                color: BLUE,
            },
            PaintCmd::Gradient { rect: r, corners: round(4.0), gradient: gradient.clone() },
            PaintCmd::Gradient { rect: rect(12.6, 33.7, 0.2, 3.3), corners: round(0.0), gradient },
            shadow(0.0, 2.0),
            shadow(9.0, -1.0),
            shadow(7.0, 3.0),
        ]
    }

    #[test]
    fn layers_hold_all_that_is_drawn_in_them() {
        // An opaque layer that is too small would cut what is in it. One rounding may differ.
        for cmd in one_of_each() {
            let (plain, layered) = (draw_all(&[cmd.clone()]), draw_all(&layer(1.0, &[cmd.clone()])));
            assert!(plain.data().iter().any(|v| *v != 255), "{cmd:?}");
            let off = plain.data().iter().zip(layered.data()).map(|(a, b)| a.abs_diff(*b)).max();
            assert!(off <= Some(1), "{cmd:?}: {off:?}");
        }
    }

    #[test]
    fn a_layer_holds_all_of_a_wide_shadow() {
        let (rect, corners, offset) = (rect(100.0, 100.0, 60.0, 60.0), round(0.0), (0.0, 0.0));
        let shadow = PaintCmd::Shadow { rect, corners, color: BLACK, blur: 60.0, spread: 30.0, offset };
        let draw = |cmds: &[PaintCmd]| rasterize(cmds, 260, 260, &fonts(), &ImageStore::new());
        let (plain, layered) = (draw(&[shadow.clone()]), draw(&layer(1.0, &[shadow])));
        assert!(plain.data().iter().zip(layered.data()).all(|(a, b)| a.abs_diff(*b) <= 1));
    }

    #[test]
    fn layers_are_only_as_large_as_what_they_hold() {
        let page = [0, 0, 1000, 2000];
        let area = |cmds: &[PaintCmd]| layer_spans(cmds, page, &fonts())[0].area;
        assert_eq!(area(&layer(0.5, &[fill(rect(10.0, 20.0, 30.0, 40.0), RED)])), Some([9, 19, 41, 61]));
        let two = [fill(rect(10.0, 20.0, 5.0, 5.0), RED), fill(rect(50.0, 1.0, 5.0, 5000.0), RED)];
        assert_eq!(area(&layer(0.5, &two)), Some([9, 0, 56, 2000]));
        assert_eq!(area(&layer(0.5, &layer(0.5, &two))), Some([9, 0, 56, 2000]));
        assert_eq!(area(&layer(0.5, &[])), None);
        assert_eq!(area(&layer(0.5, &[fill(rect(-9.0, 20.0, 5.0, 5.0), RED)])), None);
        // What does not show takes no room, and the layers in it have no span.
        let hidden = [layer(0.0, &layer(0.5, &two)), two[..1].to_vec()].concat();
        assert_eq!(area(&layer(0.5, &hidden)), Some([9, 19, 16, 26]));
        assert_eq!(layer_spans(&layer(0.5, &hidden), page, &fonts()).len(), 2);
        let word = area(&layer(0.5, &[run("Hi", 10.0)])).unwrap();
        assert!(word[0] >= 5 && word[1] >= 0 && word[2] < 40 && word[3] < 30, "{word:?}");
    }

    #[test]
    fn layers_without_a_pair() {
        let red = fill(rect(0.0, 0.0, 40.0, 40.0), RED);
        // A layer without an end goes on to that of the list.
        let pm = draw_all(&[PaintCmd::PushLayer { opacity: 0.5 }, PaintCmd::PushLayer { opacity: 1.0 }, red.clone()]);
        assert_eq!(rgb(&pm, 9, 9), [255, 128, 128]);
        assert_eq!(rgb(&draw_all(&[PaintCmd::PopLayer, red.clone(), PaintCmd::PopLayer]), 9, 9), [255, 0, 0]);
        assert_eq!(rgb(&draw_all(&[PaintCmd::PushLayer { opacity: 0.0 }, red]), 9, 9), [255; 3]);
    }

    #[test]
    fn hidden_layers_are_left_out_with_all_in_them() {
        let red = fill(rect(0.0, 0.0, 40.0, 40.0), RED);
        for opacity in [0.0, -1.0, f32::NAN] {
            let inner = [layer(1.0, &[red.clone()]), vec![red.clone()], layer(0.0, &[red.clone()])].concat();
            let after = layer(0.5, &[fill(rect(0.0, 0.0, 40.0, 40.0), BLUE)]);
            let pm = draw_all(&[layer(opacity, &inner), after].concat());
            assert_eq!(rgb(&pm, 9, 9), [128, 128, 255], "{opacity}");
        }
    }

    #[test]
    fn layers_over_the_limit_are_drawn_without_opacity() {
        let black = fill(rect(0.0, 0.0, 40.0, 40.0), BLACK);
        let small = fill(rect(0.0, 0.0, 4.0, 4.0), BLACK);
        let nested = layer(0.5, &[layer(0.5, &[black.clone()]), layer(0.5, &[small])].concat());
        // There is room for one of 40 x 40 and one of 5 x 5, and again when they are done.
        let cmds = [layer(0.5, &[black.clone()]), nested].concat();
        let draw = |open: usize, page: usize| {
            // And for the three fills.
            let work = page / 4 * LAYER_COST + 2 * 3600 + 100;
            let pm = rasterize_within(Limits { open, work }, &cmds, 40, 40, &fonts(), &ImageStore::new());
            (rgb(&pm, 1, 1)[0], rgb(&pm, 20, 20)[0])
        };
        let one = 40 * 40 * 4;
        assert_eq!(draw(3 * one, 9 * one), (80, 96));
        assert_eq!(draw(one + 100, 9 * one), (64, 64));
        assert_eq!(draw(0, 9 * one), (0, 0));
        // Those that are done count for the page.
        assert_eq!(draw(3 * one, 3 * one + 100), (80, 96));
        assert_eq!(draw(3 * one, 2 * one), (64, 64));
        assert_eq!(draw(3 * one, one), (0, 0));
    }

    #[test]
    fn large_fills_have_the_pixels_of_the_slow_way() {
        // A page and a layer in it, with something of all colors on them.
        let ground = |x: i32| {
            let mut pm = Pixmap::new_at(x, x, 200, 170).unwrap();
            for (i, p) in pm.data_mut().chunks_exact_mut(4).enumerate() {
                let a = (i * 7 % 256) as u8;
                p.copy_from_slice(&[a, a / 2, a / 3, a]);
            }
            pm
        };
        let places = [-20.0, -0.5, -0.49999997, 0.49999997, 0.5, 9.3, 12.5];
        for (n, x) in places.into_iter().enumerate() {
            let r = rect(x, places[n * 3 % places.len()], 180.5, 150.4);
            for a in [0, 1, 99, 254, 255] {
                let color = Rgba { r: 200, g: 100, b: 3, a };
                for (start, opacity) in [(0, None), (10, None), (0, Some(0.3)), (10, Some(0.999)), (0, Some(1.0))] {
                    let (mut fast, mut slow) = (ground(start), ground(start));
                    assert!(fill_large(&mut fast, &r, color, opacity), "{r:?}");
                    let mut layer = Pixmap::new_at(-30, -30, 300, 300).unwrap();
                    let target = if opacity.is_some() { &mut layer } else { &mut slow };
                    target.fill_rect(r.x, r.y, r.width, r.height, rgba8(color));
                    if let Some(opacity) = opacity {
                        slow.composite(&layer, opacity);
                    }
                    assert!(fast == slow, "{r:?} {color:?} {opacity:?} at {start}");
                }
            }
        }
        let is_painted = |x: f32, width: f32| fill_large(&mut ground(0), &rect(x, 0.0, width, 150.0), RED, None);
        assert!(is_painted(0.0, 150.0) && is_painted(-1e9, 2e9));
        assert!(![(0.0, 13.0), (0.0, f32::INFINITY), (f32::NAN, 150.0), (-200.0, 199.0), (200.0, 150.0), (0.0, -150.0)]
            .into_iter()
            .any(|(x, width)| is_painted(x, width)));
        // One side below 0, and the other one so high that one pixel across would do.
        let mut tall = Pixmap::new(2, 20000).unwrap();
        assert!(!fill_large(&mut tall, &rect(1.0, 0.0, -0.5, 20000.0), RED, None));
        // 254 leaves something of white.
        let mut white = ground(0);
        white.fill([255; 4]);
        let mut slow = white.clone();
        let color = Rgba { a: 254, ..BLACK };
        assert!(fill_large(&mut white, &rect(0.0, 0.0, 200.0, 170.0), color, None));
        slow.fill_rect(0.0, 0.0, 200.0, 170.0, rgba8(color));
        assert!(white == slow && white.data()[0] == 1);
    }

    #[test]
    fn a_large_fill_alone_takes_no_layer() {
        let red = fill(rect(0.0, 0.0, 200.0, 200.0), RED);
        let draw_within = |work: usize, cmds: &[PaintCmd]| {
            let pm = rasterize_within(Limits { open: 0, work }, cmds, 200, 200, &fonts(), &ImageStore::new());
            (rgb(&pm, 9, 9), rgb(&pm, 190, 9))
        };
        let blue = fill(rect(0.0, 0.0, 100.0, 200.0), BLUE);
        let alone = [layer(0.5, &[red.clone()]), vec![blue.clone()]].concat();
        // It is opaque over the limit too.
        let one = 200 * 200 * FADED_COST;
        assert_eq!(draw_within(one, &alone), ([0, 0, 255], [255, 128, 128]));
        assert_eq!(draw_within(one - 1, &alone), ([0, 0, 255], [255, 0, 0]));
        // Two are one picture.
        assert_eq!(draw_within(one, &layer(0.5, &[red.clone(), blue])), ([0, 0, 255], [255, 0, 0]));
        // One after the other: the second one has what the first one left.
        let twice = [layer(0.5, &[red.clone()]), layer(0.5, &[red])].concat();
        assert_eq!(draw_within(2 * one, &twice).0, [255, 64, 64]);
        assert_eq!(draw_within(2 * one - 1, &twice).0, [255, 0, 0]);
    }

    #[test]
    fn a_large_fill_in_a_layer_in_a_layer() {
        // The inner one goes into the outer one, not onto the page: it is under the blue half as a whole.
        let red = fill(rect(0.0, 0.0, 200.0, 200.0), RED);
        let blue = fill(rect(0.0, 0.0, 100.0, 200.0), BLUE);
        let cmds = layer(0.5, &[layer(0.5, &[red]), vec![blue]].concat());
        let pm = rasterize(&cmds, 200, 200, &fonts(), &ImageStore::new());
        assert_eq!((rgb(&pm, 9, 9), rgb(&pm, 190, 9)), ([128, 128, 255], [255, 191, 191]));
    }

    #[test]
    fn straight_gradients_have_the_pixels_of_the_slow_way() {
        let stop = |color, at: f32| GradientStop { color, pos: Some(Length::Percent(at)) };
        let stops = vec![stop(RED, 10.0), stop(BLUE, 60.0), stop(BLACK, 60.0), stop(RED, 90.0)];
        for degrees in [0.0, 90.0, 180.0, 270.0, -90.0, 720.0] {
            for r in [rect(3.0, 5.0, 20.0, 30.0), rect(-7.3, -9.6, 90.2, 80.7), rect(12.4, -0.5, 0.2, 90.0)] {
                let gradient = LinearGradient { line: GradientLine::Angle(degrees), stops: stops.clone() };
                assert!(is_straight(&round(0.0), &gradient));
                // A translucent stop far behind the end is not seen, but takes the slow way.
                let mut slow = gradient.clone();
                slow.stops.push(stop(Rgba { a: 254, ..RED }, 1e6));
                assert!(!is_straight(&round(0.0), &slow));
                for start in [0, 10] {
                    let draw = |gradient: &LinearGradient| {
                        let mut pm = Pixmap::new_at(start, start, 40, 40).unwrap();
                        pm.fill([255; 4]);
                        draw_gradient(&mut pm, &r, &round(0.0), gradient);
                        pm
                    };
                    let (fast, slow) = (draw(&gradient), draw(&slow));
                    let off = fast.data().iter().zip(slow.data()).map(|(a, b)| a.abs_diff(*b)).max();
                    assert!(off <= Some(1), "{degrees} {r:?} at {start}: {off:?}");
                }
            }
        }
    }

    #[test]
    fn what_goes_over_the_budget_gets_a_cheap_form() {
        let page = [0, 0, 40, 40];
        let r = rect(5.0, 5.0, 30.0, 30.0);
        let veil = |a: u8| Rgba { a, ..RED };
        let stop = |color| GradientStop { color, pos: None };
        let gradient = |degrees: f32| PaintCmd::Gradient {
            rect: r,
            corners: Corners::default(),
            gradient: LinearGradient { line: GradientLine::Angle(degrees), stops: vec![stop(BLUE), stop(RED)] },
        };
        let mut images = ImageStore::new();
        let image = images.add(starfish_raster::Image::new(1, 1, vec![255, 0, 0, 255]).unwrap());
        let around = Rect { x: 0.0, y: 0.0, width: 40.0, height: 40.0 };
        let shadow = PaintCmd::Shadow {
            rect: r,
            corners: round(0.0),
            color: BLACK,
            blur: 8.0,
            spread: 0.0,
            offset: (0.0, 0.0),
        };
        let ring = PaintCmd::FillRing {
            outer: r,
            outer_corners: round(9.0),
            inner: rect(10.0, 10.0, 20.0, 20.0),
            inner_corners: round(4.0),
            color: BLUE,
        };
        let round_box = |color| PaintCmd::FillRound { rect: r, corners: round(9.0), color };
        let (white, blue, red) = ([255; 3], [0, 0, 255], [255, 0, 0]);
        // The pixels of the corner, the side and the middle without the time for it, and that for each
        // pixel, and row and column.
        for (cmd, want, for_pixel, for_line) in [
            (fill(r, veil(128)), [red; 3], 2, 5),
            (fill(r, veil(127)), [white; 3], 2, 5),
            (round_box(BLUE), [blue; 3], 4, 100),
            (round_box(veil(9)), [white; 3], 4, 100),
            (ring, [blue, blue, white], 4, 350),
            (gradient(45.0), [blue; 3], 20, 100),
            (gradient(90.0), [blue; 3], 1, 15),
            (shadow, [white; 3], 12, 100),
            (PaintCmd::Image { dest: r, corners: round(0.0), image }, [white; 3], 50, 0),
        ] {
            let cost = cost(&cmd, page, &[], &fonts(), &images);
            // The shadow is all over the page and 12 px past it.
            let side = if for_pixel == 12 { 64 } else { 32 };
            let most = side * side * for_pixel + 2 * side * for_line;
            assert!(cost <= most && cost > most * 3 / 4, "{cmd:?}: {cost}");
            let draw = |work: usize| {
                let limits = Limits { open: 0, work };
                rasterize_within(limits, &[cmd.clone()], 40, 40, &fonts(), &images)
            };
            let pm = draw(cost - 1);
            assert_eq!([(5, 5), (7, 20), (20, 20)].map(|(x, y)| rgb(&pm, x, y)), want, "{cmd:?}");
            assert!(draw(cost) != pm, "{cmd:?}");
        }
        let cost = |cmd: &PaintCmd| cost(cmd, page, &[], &fonts(), &images);
        assert_eq!([cost(&fill(around, RED)), cost(&run("Hi", 3.0))], [40 * 40 * 2 + 80 * 5, 0]);
        let mut huge = run("Hi", 3.0);
        if let PaintCmd::GlyphRun { font, .. } = &mut huge {
            font.size = 300.0;
        }
        // Two letters of some 200 x 220 px, though few of these are on the page.
        assert!(cost(&huge) > 100_000, "{}", cost(&huge));
        // Each has what those before it left.
        let twice = [round_box(BLUE), round_box(BLUE)];
        let draw = |work: usize| {
            let pm = rasterize_within(Limits { open: 0, work }, &twice, 40, 40, &fonts(), &images);
            rgb(&pm, 5, 5)
        };
        assert_eq!([draw(cost(&twice[0]) * 2), draw(cost(&twice[0]) * 2 - 1)], [white, blue]);
    }

    #[test]
    fn narrow_round_boxes_reach_the_budget() {
        // 1 x 20,000 px: what a mask takes for its rows, not for its pixels.
        let r = rect(5.0, 0.0, 1.0, 20000.0);
        let outer = rect(4.0, 0.0, 3.0, 20000.0);
        let (corners, outer_corners) = (round(0.5), round(1.5));
        let stops = vec![GradientStop { color: BLUE, pos: None }, GradientStop { color: RED, pos: None }];
        let gradient = LinearGradient { line: GradientLine::Angle(90.0), stops };
        let page = [0, 0, 800, 20000];
        for (cmd, most) in [
            (PaintCmd::FillRound { rect: r, corners, color: RED }, 2300),
            (PaintCmd::FillRing { outer, outer_corners, inner: r, inner_corners: corners, color: RED }, 700),
            (PaintCmd::Gradient { rect: r, corners, gradient }, 1600),
            (PaintCmd::Shadow { rect: r, corners, color: RED, blur: 1.0, spread: 0.0, offset: (0.0, 0.0) }, 1100),
        ] {
            // How many of them a page can have.
            let count = LIMITS.work / cost(&cmd, page, &[], &fonts(), &ImageStore::new());
            assert!((most * 3 / 4..=most).contains(&count), "{cmd:?}: {count}");
        }
        // An ordinary card still costs little more than its pixels.
        let card = PaintCmd::FillRound { rect: rect(20.0, 20.0, 700.0, 300.0), corners: round(12.0), color: RED };
        let cost = cost(&card, page, &[], &fonts(), &ImageStore::new());
        assert!(cost < 700 * 300 * 4 * 6 / 5, "{cost}");
    }

    #[test]
    fn opaque_fills_have_an_end() {
        let page = [0, 0, 800, 20000];
        let cost = |width: f32| {
            cost(&fill(rect(0.0, 0.0, width, 20000.0), RED), page, &[], &fonts(), &ImageStore::new())
        };
        // Of the size of the page, and 1 px wide, which goes by its rows. Twice as many are drawn, half of them as cheap forms.
        assert_eq!([LIMITS.work / cost(800.0), LIMITS.work / cost(1.0)], [919, 44_113]);
        let left = |spare: usize| {
            let mut left = Left { bytes: 0, work: 0, spare };
            let mut pm = Pixmap::new(40, 40).unwrap();
            paint_cheap(&fill(rect(0.0, 0.0, 40.0, 40.0), RED), &mut pm, &Clip::new(None, &[], [0, 0, 40, 40]), &mut left, &fonts(), &ImageStore::new(), &mut letters_within(0));
            (pm.pixel(9, 9).unwrap()[3], left.spare)
        };
        assert_eq!([left(3600), left(3599)], [(255, 0), (0, 3599)]);
    }

    fn clip(r: Rect, radii: &[f32]) -> PaintCmd {
        PaintCmd::Clip { rect: Some(r), round: radii.iter().map(|radius| (r, round(*radius))).collect() }
    }

    #[test]
    fn text_in_a_clip_far_from_the_corner_of_the_page_is_painted() {
        let fonts = fonts();
        let mut run = run("ab", 200.0);
        if let PaintCmd::GlyphRun { origin, .. } = &mut run {
            origin.1 = 100.0;
        }
        let all = rasterize(&[run.clone()], 260, 140, &fonts, &ImageStore::new());
        let cmds = [clip(rect(200.0, 100.0, 40.0, 30.0), &[]), run];
        assert!(all.data().iter().any(|v| *v != 255));
        assert_eq!(rasterize(&cmds, 260, 140, &fonts, &ImageStore::new()).data(), all.data());
    }

    #[test]
    fn a_clip_holds_until_the_next_one() {
        let all = fill(rect(0.0, 0.0, 40.0, 40.0), RED);
        let (left, right) = (clip(rect(0.0, 0.0, 10.0, 40.0), &[]), clip(rect(30.0, 0.0, 10.0, 40.0), &[]));
        let none = PaintCmd::Clip { rect: None, round: Vec::new() };
        let seen = |cmds: &[PaintCmd]| {
            let pm = draw_all(cmds);
            [5, 20, 35].map(|x| 255 - rgb(&pm, x, 20)[1])
        };
        assert_eq!(seen(&[left.clone(), all.clone()]), [255, 0, 0]);
        assert_eq!(seen(&[left.clone(), right.clone(), all.clone()]), [0, 0, 255]);
        assert_eq!(seen(&[left.clone(), none.clone(), all.clone()]), [255; 3]);
        // The same in layers, which it can come before, in and after. This layer is not that of `fill_large`.
        let two = vec![all.clone(), all.clone()];
        assert_eq!(seen(&[vec![left.clone()], layer(0.5, &two)].concat()), [127, 0, 0]);
        let inside = [vec![left.clone()], two.clone(), vec![right.clone()], two.clone()].concat();
        assert_eq!(seen(&layer(0.5, &inside)), [127, 0, 127]);
        assert_eq!(seen(&[layer(0.5, &inside), vec![all.clone()]].concat()), [127, 0, 255]);
        assert_eq!(seen(&[layer(0.0, &inside), vec![all.clone()]].concat()), [0, 0, 255]);
        assert_eq!(seen(&[layer(0.0, &two), vec![all.clone()]].concat()), [255; 3]);
        // And back outside of a layer.
        assert_eq!(seen(&[vec![left.clone()], layer(0.5, &two), vec![all]].concat()), [255, 0, 0]);
        // A layer is no larger than its clip.
        let cmds = [vec![left], layer(0.5, &two)].concat();
        assert_eq!(layer_spans(&cmds, [0, 0, 40, 40], &fonts())[0].area, Some([0, 0, 10, 40]));
    }

    #[test]
    fn round_clips_cut_all_kinds_of_commands() {
        let box_ = rect(2.0, 2.0, 36.0, 36.0);
        for cmd in one_of_each() {
            let (all, cut) = (draw_all(&[cmd.clone()]), draw_all(&[clip(box_, &[18.0, 9.0]), cmd.clone()]));
            for (x, y) in (0..40).flat_map(|y| (0..40).map(move |x| (x, y))) {
                let (dx, dy) = (x as f32 - 19.5, y as f32 - 19.5);
                let far = (dx * dx + dy * dy).sqrt();
                if far < 16.9 {
                    assert_eq!(cut.pixel(x, y), all.pixel(x, y), "{cmd:?}: {x} {y}");
                } else if far > 19.1 {
                    assert_eq!(cut.pixel(x, y), WHITE, "{cmd:?}: {x} {y}");
                }
            }
        }
        // A large fill and a large straight gradient do not go around it.
        let stop = |color| GradientStop { color, pos: None };
        let gradient = LinearGradient { line: GradientLine::Angle(90.0), stops: vec![stop(RED), stop(RED)] };
        let page = rect(0.0, 0.0, 400.0, 400.0);
        for cmd in [fill(page, RED), PaintCmd::Gradient { rect: page, corners: round(0.0), gradient }] {
            for cmds in [vec![cmd.clone()], layer(0.5, &[cmd])] {
                let cmds = [vec![clip(page, &[200.0])], cmds].concat();
                let pm = rasterize(&cmds, 400, 400, &fonts(), &ImageStore::new());
                assert!(rgb(&pm, 50, 50) == [255; 3] && rgb(&pm, 70, 70)[1] < 130, "{cmds:?}");
            }
        }
    }

    #[test]
    fn a_round_image_is_cut_alone() {
        let mut images = ImageStore::new();
        let image = images.add(starfish_raster::Image::new(1, 1, vec![255, 0, 0, 255]).unwrap());
        let all = rect(0.0, 0.0, 40.0, 40.0);
        let cmds = [
            clip(rect(0.0, 0.0, 40.0, 30.0), &[]),
            PaintCmd::Image { dest: all, corners: round(20.0), image },
            fill(rect(0.0, 0.0, 3.0, 40.0), BLUE),
        ];
        let pm = rasterize(&cmds, 40, 40, &fonts(), &images);
        let seen = [(5, 1), (1, 1), (20, 20), (20, 35), (1, 35)].map(|(x, y)| rgb(&pm, x, y));
        assert_eq!(seen, [[255; 3], [0, 0, 255], [255, 0, 0], [255; 3], [255; 3]]);
    }

    #[test]
    fn round_clips_count_and_are_square_over_the_budget() {
        let all = rect(0.0, 0.0, 40.0, 40.0);
        let draw = |work: usize, open: usize| {
            let cmds = [clip(all, &[10.0]), fill(all, RED)];
            let pm = rasterize_within(Limits { open, work }, &cmds, 40, 40, &fonts(), &ImageStore::new());
            rgb(&pm, 0, 0)
        };
        // Its corners are 4 of 10 x 10 px. The fill pays for them again.
        let corners = 400 * CLIP_COST;
        let work = 3600 + corners + corners + 80 * MASK_LINE_COST;
        assert_eq!([draw(work, 400), draw(work - 1, 400), draw(work, 399)], [[255; 3], [255, 0, 0], [255, 0, 0]]);
        // What is cut off costs nothing.
        let page = [0, 0, 800, 20000];
        let cost = |clip: [i32; 4]| {
            cost(&fill(rect(0.0, 0.0, 800.0, 20000.0), RED), clip, &[], &fonts(), &ImageStore::new())
        };
        assert_eq!([cost([5, 5, 15, 15]), cost([5, 5, 5, 5])], [300, 0]);
        assert!(cost(page) > 5_000_000);
    }

    #[test]
    fn a_cheap_ring_has_all_its_sides() {
        let ring = PaintCmd::FillRing {
            outer: rect(5.0, 5.0, 30.0, 30.0),
            outer_corners: round(9.0),
            inner: rect(7.0, 8.0, 24.0, 22.0),
            inner_corners: round(4.0),
            color: BLUE,
        };
        let pm = rasterize_within(Limits { open: 0, work: 0 }, &[ring], 40, 40, &fonts(), &ImageStore::new());
        for y in 0..40 {
            for x in 0..40 {
                let inside = (7..31).contains(&x) && (8..30).contains(&y);
                let on_ring = (5..35).contains(&x) && (5..35).contains(&y) && !inside;
                assert_eq!(rgb(&pm, x, y), if on_ring { [0, 0, 255] } else { [255; 3] }, "{x} {y}");
            }
        }
    }

    #[test]
    fn an_image_of_its_own_size_costs_less() {
        let mut images = ImageStore::new();
        let image = images.add(starfish_raster::Image::new(8, 6, vec![255; 8 * 6 * 4]).unwrap());
        let cost = |width: f32, height: f32| {
            let dest = rect(5.0, 5.0, width, height);
            cost(&PaintCmd::Image { dest, corners: round(0.0), image }, [0, 0, 40, 40], &[], &fonts(), &images)
        };
        // With one more pixel on each side.
        assert_eq!([cost(8.0, 6.0), cost(9.0, 6.0), cost(8.0, 7.0)], [10 * 8 * 8, 11 * 8 * 50, 10 * 9 * 50]);
    }

    #[test]
    fn a_straight_gradient_with_a_stop_beyond_all_numbers_paints_nothing() {
        // `f32::MAX` px on a line of half a pixel.
        let stops = [0.0, f32::MAX].map(|at| GradientStop { color: RED, pos: Some(Length::Px(at)) });
        let gradient = LinearGradient { line: GradientLine::Angle(90.0), stops: stops.to_vec() };
        assert!(is_straight(&round(0.0), &gradient));
        let cmd = PaintCmd::Gradient { rect: rect(1.0, 1.0, 0.5, 2.0), corners: round(0.0), gradient };
        let pm = rasterize(&[cmd], 4, 4, &fonts(), &ImageStore::new());
        assert_eq!(pm.data(), [255; 64]);
    }
}
