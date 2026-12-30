// Follows ttf-parser 0.25.1 src/tables/glyf.rs (MIT OR Apache-2.0, Copyright (c) 2018 Yevhenii Reizner).

use crate::PathSeg;
use crate::read::{Reader, u16_at, u32_at};

const MAX_DEPTH: u32 = 32;

/// Limits the points and components of one glyph together. A small file can nest components into
/// billions. The largest real glyph that was found, of Handjet, has 10,615.
pub const MAX_POINTS: usize = 1 << 14;

pub struct Tables<'a> {
    pub loca: &'a [u8],
    pub long_loca: bool,
    pub glyf: &'a [u8],
    pub number_of_glyphs: u16,
}

impl<'a> Tables<'a> {
    fn glyph(&self, id: u16) -> Option<&'a [u8]> {
        if id >= self.number_of_glyphs {
            return None;
        }
        let id = usize::from(id);
        let (start, end) = if self.long_loca {
            (
                u32_at(self.loca, id * 4)? as usize,
                u32_at(self.loca, id * 4 + 4)? as usize,
            )
        } else {
            (
                usize::from(u16_at(self.loca, id * 2)?) * 2,
                usize::from(u16_at(self.loca, id * 2 + 2)?) * 2,
            )
        };
        if start < end {
            self.glyf.get(start..end)
        } else {
            None
        }
    }
}

/// Adds the points and components that it reads to `points`, also if there is no outline then. With
/// more than `MAX_POINTS` it stops.
pub fn outline(tables: &Tables, id: u16, points: &mut usize) -> Option<Vec<PathSeg>> {
    let mut outliner = Outliner {
        tables,
        segments: Vec::new(),
        points,
    };
    outliner.glyph(tables.glyph(id)?, IDENTITY, 0)?;

    // ttf-parser returns the bounding box in i16, so a glyph without one has no outline.
    let mut has_points = false;
    for segment in &outliner.segments {
        let fits = match *segment {
            PathSeg::MoveTo { x, y } | PathSeg::LineTo { x, y } => fits_i16(x) && fits_i16(y),
            PathSeg::QuadTo { x1, y1, x, y } => {
                fits_i16(x1) && fits_i16(y1) && fits_i16(x) && fits_i16(y)
            }
            PathSeg::Close => continue,
        };
        if !fits {
            return None;
        }
        has_points = true;
    }
    if has_points {
        Some(outliner.segments)
    } else {
        None
    }
}

/// Whether the value, truncated toward zero, is an `i16`.
fn fits_i16(value: f32) -> bool {
    -32769.0 < value && value < 32768.0
}

#[derive(Clone, Copy)]
struct Transform {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    e: f32,
    f: f32,
}

const IDENTITY: Transform = Transform {
    a: 1.0,
    b: 0.0,
    c: 0.0,
    d: 1.0,
    e: 0.0,
    f: 0.0,
};

impl Transform {
    // The order of operations is ttf-parser's: another one rounds differently.
    fn combine(self, inner: Transform) -> Transform {
        Transform {
            a: self.a * inner.a + self.c * inner.b,
            b: self.b * inner.a + self.d * inner.b,
            c: self.a * inner.c + self.c * inner.d,
            d: self.b * inner.c + self.d * inner.d,
            e: self.a * inner.e + self.c * inner.f + self.e,
            f: self.b * inner.e + self.d * inner.f + self.f,
        }
    }

    fn apply(self, p: Point) -> Point {
        Point {
            x: self.a * p.x + self.c * p.y + self.e,
            y: self.b * p.x + self.d * p.y + self.f,
        }
    }
}

#[derive(Clone, Copy)]
struct Point {
    x: f32,
    y: f32,
}

impl Point {
    fn middle(self, other: Point) -> Point {
        Point {
            x: self.x + 0.5 * (other.x - self.x),
            y: self.y + 0.5 * (other.y - self.y),
        }
    }
}

struct Outliner<'a> {
    tables: &'a Tables<'a>,
    segments: Vec<PathSeg>,
    points: &'a mut usize,
}

impl Outliner<'_> {
    fn charge(&mut self, points: usize) -> Option<()> {
        *self.points += points;
        (*self.points <= MAX_POINTS).then_some(())
    }

    /// `None` discards the whole outline, not only this component.
    fn glyph(&mut self, data: &[u8], transform: Transform, depth: u32) -> Option<()> {
        if depth >= MAX_DEPTH {
            return None;
        }
        let mut r = Reader(data);
        let contours = r.i16()?;
        if contours == 0 {
            return Some(());
        }
        r.take(8)?; // the bounding box
        if contours > 0 {
            return self.simple(r, usize::from(contours as u16), transform);
        }
        while let Some(component) = read_component(&mut r) {
            self.charge(1)?;
            if let Some(data) = self.tables.glyph(component.glyph) {
                self.glyph(data, transform.combine(component.transform), depth + 1)?;
            }
            if !component.more {
                break;
            }
        }
        Some(())
    }

    fn simple(&mut self, mut r: Reader, contours: usize, transform: Transform) -> Option<()> {
        const ON_CURVE: u8 = 0x01;
        const X_SHORT: u8 = 0x02;
        const Y_SHORT: u8 = 0x04;
        const REPEAT: u8 = 0x08;
        const X_SAME: u8 = 0x10;
        const Y_SAME: u8 = 0x20;

        let ends = r.take(contours * 2)?;
        let points = usize::from(u16_at(ends, contours * 2 - 2)?.checked_add(1)?);
        // A lone point is an anchor, not a contour.
        if points == 1 {
            return Some(());
        }
        self.charge(points)?;
        let instructions = usize::from(r.u16()?);
        r.take(instructions)?;

        let mut flags: Vec<u8> = Vec::with_capacity(points);
        let (mut x_length, mut y_length) = (0, 0);
        while flags.len() < points {
            let flag = r.u8()?;
            let count = if flag & REPEAT != 0 {
                usize::from(r.u8()?) + 1
            } else {
                1
            };
            if count > points - flags.len() {
                return None;
            }
            flags.resize(flags.len() + count, flag);
            x_length += count * delta_length(flag, X_SHORT, X_SAME);
            y_length += count * delta_length(flag, Y_SHORT, Y_SAME);
        }
        let mut xs = Reader(r.take(x_length)?);
        let mut ys = Reader(r.take(y_length)?);

        let mut pen = Pen {
            segments: &mut self.segments,
            transform,
            first_on: None,
            first_off: None,
            last_off: None,
        };
        let (mut x, mut y) = (0i16, 0i16);
        let mut contour = 0;
        let mut left = u16_at(ends, 0)?;
        for flag in flags {
            x = x.wrapping_add(read_delta(&mut xs, flag, X_SHORT, X_SAME)?);
            y = y.wrapping_add(read_delta(&mut ys, flag, Y_SHORT, Y_SAME)?);
            pen.point(
                Point {
                    x: f32::from(x),
                    y: f32::from(y),
                },
                flag & ON_CURVE != 0,
            );

            // Ends that do not increase are malformed, and split the points as ttf-parser does.
            if left > 0 {
                left -= 1;
                continue;
            }
            pen.close();
            if let (Some(end), Some(next)) =
                (u16_at(ends, contour * 2), u16_at(ends, contour * 2 + 2))
            {
                left = next.saturating_sub(end).saturating_sub(1);
            }
            contour += 1;
        }
        Some(())
    }
}

fn delta_length(flag: u8, short: u8, same: u8) -> usize {
    if flag & short != 0 {
        1
    } else if flag & same != 0 {
        0
    } else {
        2
    }
}

fn read_delta(r: &mut Reader, flag: u8, short: u8, same: u8) -> Option<i16> {
    if flag & short != 0 {
        let size = i16::from(r.u8()?);
        // Of a short delta, the "same" bit is the sign.
        Some(if flag & same != 0 { size } else { -size })
    } else if flag & same != 0 {
        Some(0)
    } else {
        r.i16()
    }
}

struct Pen<'a> {
    segments: &'a mut Vec<PathSeg>,
    transform: Transform,
    first_on: Option<Point>,
    /// Set only if the contour starts with an off-curve point.
    first_off: Option<Point>,
    last_off: Option<Point>,
}

impl Pen<'_> {
    fn move_to(&mut self, p: Point) {
        let p = self.transform.apply(p);
        self.segments.push(PathSeg::MoveTo { x: p.x, y: p.y });
    }

    fn line_to(&mut self, p: Point) {
        let p = self.transform.apply(p);
        self.segments.push(PathSeg::LineTo { x: p.x, y: p.y });
    }

    fn quad_to(&mut self, control: Point, p: Point) {
        let control = self.transform.apply(control);
        let p = self.transform.apply(p);
        self.segments.push(PathSeg::QuadTo {
            x1: control.x,
            y1: control.y,
            x: p.x,
            y: p.y,
        });
    }

    fn point(&mut self, p: Point, on_curve: bool) {
        if self.first_on.is_none() {
            if on_curve {
                self.first_on = Some(p);
                self.move_to(p);
            } else if let Some(first) = self.first_off {
                let middle = first.middle(p);
                self.first_on = Some(middle);
                self.last_off = Some(p);
                self.move_to(middle);
            } else {
                self.first_off = Some(p);
            }
            return;
        }
        match (self.last_off, on_curve) {
            (Some(off), true) => {
                self.last_off = None;
                self.quad_to(off, p);
            }
            (Some(off), false) => {
                self.last_off = Some(p);
                self.quad_to(off, off.middle(p));
            }
            (None, true) => self.line_to(p),
            (None, false) => self.last_off = Some(p),
        }
    }

    fn close(&mut self) {
        if let (Some(first), Some(last)) = (self.first_off, self.last_off) {
            self.last_off = None;
            self.quad_to(last, last.middle(first));
        }
        if let Some(start) = self.first_on {
            match self.first_off.or(self.last_off) {
                Some(off) => self.quad_to(off, start),
                None => self.line_to(start),
            }
        }
        self.first_on = None;
        self.first_off = None;
        self.last_off = None;
        self.segments.push(PathSeg::Close);
    }
}

struct Component {
    glyph: u16,
    transform: Transform,
    more: bool,
}

fn read_component(r: &mut Reader) -> Option<Component> {
    const ARGS_ARE_WORDS: u16 = 0x0001;
    const ARGS_ARE_XY: u16 = 0x0002;
    const SCALE: u16 = 0x0008;
    const MORE: u16 = 0x0020;
    const X_AND_Y_SCALE: u16 = 0x0040;
    const TWO_BY_TWO: u16 = 0x0080;

    let flags = r.u16()?;
    let glyph = r.u16()?;
    let mut t = IDENTITY;
    // If the arguments are point numbers, ttf-parser neither aligns the points nor skips the
    // arguments. The outlines have to equal its outlines.
    if flags & ARGS_ARE_XY != 0 {
        if flags & ARGS_ARE_WORDS != 0 {
            t.e = f32::from(r.i16()?);
            t.f = f32::from(r.i16()?);
        } else {
            t.e = f32::from(r.u8()? as i8);
            t.f = f32::from(r.u8()? as i8);
        }
    }
    if flags & TWO_BY_TWO != 0 {
        t.a = read_f2dot14(r)?;
        t.b = read_f2dot14(r)?;
        t.c = read_f2dot14(r)?;
        t.d = read_f2dot14(r)?;
    } else if flags & X_AND_Y_SCALE != 0 {
        t.a = read_f2dot14(r)?;
        t.d = read_f2dot14(r)?;
    } else if flags & SCALE != 0 {
        t.a = read_f2dot14(r)?;
        t.d = t.a;
    }
    Some(Component {
        glyph,
        transform: t,
        more: flags & MORE != 0,
    })
}

fn read_f2dot14(r: &mut Reader) -> Option<f32> {
    Some(f32::from(r.i16()?) / 16384.0)
}
