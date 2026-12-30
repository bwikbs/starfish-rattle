// Ported from starfish-rs crates/paint/src/svg_path.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
// Arcs are split without angles, as the functions for these have other last bits in Rattle. As in Chrome, a path ends at
// its first error, `points` with one are none, and a path starts with `M`.
//! The data of `<path>` and `<polygon>`, and its lines.

use starfish_style::{sin_cos, svg_number};

use crate::svg::{Budget, MAX_LINES};

/// A part of a path, from where the one before it ends. All places are absolute.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Seg {
    Move((f32, f32)),
    Line((f32, f32)),
    Cubic((f32, f32), (f32, f32), (f32, f32)),
    /// Back to the last `Move`.
    Close,
}

/// The corners of a contour, and whether it is closed. That matters for its stroke only.
pub(crate) type Contour = (Vec<(f32, f32)>, bool);

/// How far a line can be from its curve, in px, which is 6 of the 255 of a pixel, and the most lines of a curve. With
/// these a quarter of a circle of 330 px is as exact as that, and one of 1300 px is 0.1 px off.
pub(crate) const FLATNESS: f32 = 0.025;
const MAX_CURVE_LINES: f32 = 64.0;

/// The distance of the controls from the ends of a quarter of a circle with a radius of 1.
pub(crate) const QUARTER: f32 = 0.552_284_8;

struct Reader<'a> {
    rest: &'a str,
}

impl Reader<'_> {
    fn skip_space(&mut self) {
        self.rest = self.rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
    }

    /// Whitespace with at most one comma in it.
    fn skip_separator(&mut self) {
        self.skip_space();
        if let Some(rest) = self.rest.strip_prefix(',') {
            self.rest = rest;
            self.skip_space();
        }
    }

    fn number(&mut self) -> Option<f32> {
        let (number, rest) = svg_number(self.rest)?;
        self.rest = rest;
        self.skip_separator();
        Some(number)
    }

    /// Nothing has to be between a flag and what follows it.
    fn flag(&mut self) -> Option<bool> {
        let is_set = self.rest.starts_with('1');
        self.rest = self.rest.strip_prefix(if is_set { '1' } else { '0' })?;
        self.skip_separator();
        Some(is_set)
    }
}

struct Pen {
    path: Vec<Seg>,
    at: (f32, f32),
    start: (f32, f32),
    /// The last control of the cubic, or of the quadratic curve, that ends at `at`.
    cubic: Option<(f32, f32)>,
    quadratic: Option<(f32, f32)>,
}

/// The attribute `d`, up to its first error.
pub(crate) fn parse_path(d: &str) -> Vec<Seg> {
    let mut read = Reader { rest: d };
    let none = (0.0, 0.0);
    let mut pen = Pen { path: Vec::new(), at: none, start: none, cubic: None, quadratic: None };
    let mut command = ' ';
    read.skip_space();
    // One with more is not drawn at all.
    while let Some(c) = read.rest.chars().next().filter(|_| pen.path.len() <= MAX_LINES) {
        if c.is_ascii_alphabetic() {
            command = c;
            read.rest = &read.rest[1..];
            read.skip_space();
        } else {
            // More numbers are for the same command again.
            command = match command {
                'M' => 'L',
                'm' => 'l',
                'Z' | 'z' => break,
                c => c,
            };
        }
        if pen.path.is_empty() && !matches!(command, 'M' | 'm') || pen.run(command, &mut read).is_none() {
            break;
        }
        read.skip_space();
    }
    pen.path
}

impl Pen {
    /// Runs a command with one group of its numbers. `None` for an error.
    fn run(&mut self, command: char, read: &mut Reader) -> Option<()> {
        let at = self.at;
        let from = if command.is_ascii_lowercase() { at } else { (0.0, 0.0) };
        let point = |read: &mut Reader| Some((from.0 + read.number()?, from.1 + read.number()?));
        // Smooth curves go on as the one before them, if it is of their kind.
        let mirrored = |control: Option<(f32, f32)>| control.map_or(at, |c| (2.0 * at.0 - c.0, 2.0 * at.1 - c.1));
        let (mut cubic, mut quadratic) = (None, None);
        let seg = match command.to_ascii_lowercase() {
            'm' => {
                self.start = point(read)?;
                Seg::Move(self.start)
            }
            'l' => Seg::Line(point(read)?),
            'h' => Seg::Line((from.0 + read.number()?, at.1)),
            'v' => Seg::Line((at.0, from.1 + read.number()?)),
            'c' => Seg::Cubic(point(read)?, point(read)?, point(read)?),
            's' => Seg::Cubic(mirrored(self.cubic), point(read)?, point(read)?),
            'q' | 't' => {
                let control = if matches!(command, 'q' | 'Q') { point(read)? } else { mirrored(self.quadratic) };
                quadratic = Some(control);
                let end = point(read)?;
                let near = |p: (f32, f32)| (p.0 + (control.0 - p.0) * 2.0 / 3.0, p.1 + (control.1 - p.1) * 2.0 / 3.0);
                Seg::Cubic(near(at), near(end), end)
            }
            'a' => {
                let radii = (read.number()?, read.number()?);
                let (turned, large, sweep) = (read.number()?, read.flag()?, read.flag()?);
                let end = point(read)?;
                self.arc(radii, turned, large, sweep, end);
                self.at = end;
                (self.cubic, self.quadratic) = (None, None);
                return Some(());
            }
            'z' => Seg::Close,
            _ => return None,
        };
        self.at = match seg {
            Seg::Move(p) | Seg::Line(p) | Seg::Cubic(_, _, p) => p,
            Seg::Close => self.start,
        };
        if let Seg::Cubic(_, control, _) = seg && quadratic.is_none() {
            cubic = Some(control);
        }
        (self.cubic, self.quadratic) = (cubic, quadratic);
        self.path.push(seg);
        Some(())
    }

    /// An arc of an ellipse from `at` to `end`, in quarters and what is left (SVG 2, "Elliptical arc implementation notes").
    fn arc(&mut self, radii: (f32, f32), turned: f32, large: bool, sweep: bool, end: (f32, f32)) {
        let at = self.at;
        let (mut rx, mut ry) = (radii.0.abs() as f64, radii.1.abs() as f64);
        // Without a length it is a line that has none, which has caps.
        if rx == 0.0 || ry == 0.0 || at == end {
            self.path.push(Seg::Line(end));
            return;
        }
        let (sin, cos) = sin_cos(turned);
        let ((x0, y0), (x1, y1)) = ((at.0 as f64, at.1 as f64), (end.0 as f64, end.1 as f64));
        // Half the way back, on a circle with a radius of 1.
        let (dx, dy) = ((x0 - x1) / 2.0, (y0 - y1) / 2.0);
        let (mut hx, mut hy) = ((cos * dx + sin * dy) / rx, (cos * dy - sin * dx) / ry);
        let mut square = hx * hx + hy * hy;
        if square > 1.0 {
            // The radii grow until both ends are on the ellipse.
            let grown = square.sqrt();
            (rx, ry, hx, hy, square) = (rx * grown, ry * grown, hx / grown, hy / grown, 1.0);
        }
        // The center is to one side of the middle.
        let side = if large == sweep { -1.0 } else { 1.0 } * ((1.0 - square) / square).max(0.0).sqrt();
        let (cx, cy) = (side * hy, -side * hx);
        let (mut ux, mut uy) = (hx - cx, hy - cy);
        let (vx, vy) = (-hx - cx, -hy - cy);
        let way = if sweep { 1.0 } else { -1.0 };
        let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let place = |x: f64, y: f64| {
            let (x, y) = ((x + cx) * rx, (y + cy) * ry);
            ((mx + cos * x - sin * y) as f32, (my + sin * x + cos * y) as f32)
        };
        // From (ux, uy), over the angle whose fourth has the tangent `t`, to (wx, wy).
        let mut turn = |ux: f64, uy: f64, wx: f64, wy: f64, t: f64, end: Option<(f32, f32)>| {
            let k = t * 4.0 / 3.0 * way;
            let end = end.unwrap_or_else(|| place(wx, wy));
            self.path.push(Seg::Cubic(place(ux - k * uy, uy + k * ux), place(wx + k * wy, wy - k * wx), end));
        };
        // The flag tells whether it is more than half of the ellipse: the ends do not where they are close.
        let mut quarters = if large { 2 } else { 0 };
        while quarters > 0 || ux * vx + uy * vy < 0.0 {
            let (wx, wy) = (-way * uy, way * ux);
            let quarter = std::f64::consts::SQRT_2 - 1.0;
            turn(ux, uy, wx, wy, quarter, None);
            (ux, uy) = (wx, wy);
            if quarters == 0 {
                break;
            }
            quarters -= 1;
        }
        let (dot, cross) = (ux * vx + uy * vy, (way * (ux * vy - uy * vx)).max(0.0));
        // The tangents of a half and of a fourth of the angle.
        let half = cross / (1.0 + dot);
        turn(ux, uy, vx, vy, half / (1.0 + (1.0 + half * half).sqrt()), Some(end));
    }
}

/// The attribute `points`. None if there is an error in it, and a last one without its y is left out.
pub(crate) fn parse_points(points: &str) -> Vec<(f32, f32)> {
    let mut read = Reader { rest: points };
    let mut out = Vec::new();
    read.skip_space();
    while !read.rest.is_empty() {
        let x = read.number();
        if x.is_some() && read.rest.is_empty() {
            break;
        }
        let Some(point) = x.zip(read.number()) else { return Vec::new() };
        out.push(point);
    }
    out
}

/// How many lines a curve is, at `scale` px for a unit.
pub(crate) fn curve_lines(start: (f32, f32), a: (f32, f32), b: (f32, f32), end: (f32, f32), scale: f32) -> f32 {
    let bend = |p: (f32, f32), q: (f32, f32), r: (f32, f32)| {
        let (x, y) = (p.0 - 2.0 * q.0 + r.0, p.1 - 2.0 * q.1 + r.1);
        x * x + y * y
    };
    // The most that a chord is off is an eighth of the second derivative, by the square of its part.
    let off = bend(start, a, b).max(bend(a, b, end)).sqrt() * 0.75 * scale;
    (off / FLATNESS).sqrt().ceil().clamp(1.0, MAX_CURVE_LINES)
}

/// The point of a curve at `t`, from 0 to 1.
pub(crate) fn curve_point([start, a, b, end]: [(f32, f32); 4], t: f32) -> (f32, f32) {
    let s = 1.0 - t;
    let by = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
    let of = |p: [f32; 4]| p[0] * by[0] + p[1] * by[1] + p[2] * by[2] + p[3] * by[3];
    (of([start.0, a.0, b.0, end.0]), of([start.1, a.1, b.1, end.1]))
}

/// The path as lines. `scale` is how many px a unit is. A contour that is only a `Move` is left out, and if the page has
/// no more lines there are none.
pub(crate) fn flatten(path: &[Seg], scale: f32, left: &mut Budget) -> Vec<Contour> {
    let mut out: Vec<Contour> = Vec::new();
    let mut points: Vec<(f32, f32)> = Vec::new();
    for seg in path {
        let count = match seg {
            Seg::Cubic(a, b, end) => curve_lines(points.last().copied().unwrap_or(*a), *a, *b, *end, scale),
            _ => 1.0,
        };
        if !left.take_lines(count as usize) {
            return Vec::new();
        }
        match *seg {
            Seg::Move(p) => {
                if points.len() > 1 {
                    out.push((std::mem::take(&mut points), false));
                }
                points.clear();
                points.push(p);
            }
            Seg::Line(p) => points.push(p),
            Seg::Cubic(a, b, end) => {
                let start = points.last().copied().unwrap_or(a);
                for i in 1..count as u32 {
                    points.push(curve_point([start, a, b, end], i as f32 / count));
                }
                points.push(end);
            }
            Seg::Close => {
                let start = points.first().copied();
                out.push((std::mem::take(&mut points), true));
                points.extend(start);
            }
        }
    }
    if points.len() > 1 {
        out.push((points, false));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use Seg::{Close, Cubic, Line, Move};

    fn near(a: (f32, f32), b: (f32, f32), eps: f32) -> bool {
        (a.0 - b.0).abs() <= eps && (a.1 - b.1).abs() <= eps
    }

    #[test]
    fn triangle_move_line_close() {
        let path = parse_path("M10 10 L90 10 L90 90 Z");
        assert_eq!(path, [Move((10.0, 10.0)), Line((90.0, 10.0)), Line((90.0, 90.0)), Close]);
    }

    #[test]
    fn h_v_become_lineto() {
        let path = parse_path("M0 0 H10 V10 H0 Z");
        assert_eq!(path, [Move((0.0, 0.0)), Line((10.0, 0.0)), Line((10.0, 10.0)), Line((0.0, 10.0)), Close]);
        let path = parse_path("m1 2 h10 v10 h-10");
        assert_eq!(path, [Move((1.0, 2.0)), Line((11.0, 2.0)), Line((11.0, 12.0)), Line((1.0, 12.0))]);
    }

    #[test]
    fn cubic() {
        let want = [Move((0.0, 0.0)), Cubic((0.0, 10.0), (10.0, 10.0), (10.0, 0.0))];
        assert_eq!(parse_path("M0 0 C0 10 10 10 10 0"), want);
    }

    #[test]
    fn smooth_cubic_reflection() {
        // The first control of the second one is (5, 5) around (10, 0).
        let path = parse_path("M0 0 C0 5 5 5 10 0 S15 -5 20 0");
        assert_eq!(path[2..], [Cubic((15.0, -5.0), (15.0, -5.0), (20.0, 0.0))]);
        assert_eq!(parse_path("M0 0 c0 5 5 5 10 0 s5 -5 10 0"), path);
    }

    #[test]
    fn smooth_cubic_no_prev_uses_current() {
        assert_eq!(parse_path("M0 0 S5 5 10 0")[1..], [Cubic((0.0, 0.0), (5.0, 5.0), (10.0, 0.0))]);
        // Nor does it go on from a quadratic one.
        assert_eq!(parse_path("M0 0 Q5 5 10 0 S15 5 20 0")[2..], [Cubic((10.0, 0.0), (15.0, 5.0), (20.0, 0.0))]);
        for between in ["L10 0", "A5 5 0 0 1 10 0"] {
            let path = parse_path(&format!("M0 0 C0 5 5 5 10 0 {between} S15 5 20 0"));
            assert_eq!(path.last(), Some(&Cubic((10.0, 0.0), (15.0, 5.0), (20.0, 0.0))), "{between}");
        }
    }

    #[test]
    fn quad_and_smooth_quad_reflection() {
        // The control of the second one is (5, 5) around (10, 0), which is (15, -5). Both are cubic here.
        let path = parse_path("M0 0 Q5 5 10 0 T20 0");
        let third = 10.0 / 3.0;
        for (seg, want) in path[1..].iter().zip([
            [(third, third), (2.0 * third, third), (10.0, 0.0)],
            [(10.0 + third, -third), (10.0 + 2.0 * third, -third), (20.0, 0.0)],
        ]) {
            let Cubic(a, b, end) = *seg else { panic!("{seg:?}") };
            assert!(near(a, want[0], 1e-5) && near(b, want[1], 1e-5) && end == want[2], "{seg:?}");
        }
        assert_eq!(path.len(), 3);
        // After another command it is a line.
        let Cubic(a, b, _) = parse_path("M0 0 C0 5 5 5 9 0 T18 0")[2] else { panic!() };
        assert!(near(a, (9.0, 0.0), 0.0) && near(b, (12.0, 0.0), 1e-5));
        assert_eq!(parse_path("M0 0 q5 5 10 0 t10 0"), path);
    }

    #[test]
    fn relative_to_absolute() {
        assert_eq!(parse_path("m10 10 l5 0 l0 5"), [Move((10.0, 10.0)), Line((15.0, 10.0)), Line((15.0, 15.0))]);
        // After `z` from where the contour starts.
        assert_eq!(parse_path("m10 10 h5 z l1 1 m1 1")[2..], [Close, Line((11.0, 11.0)), Move((12.0, 12.0))]);
    }

    #[test]
    fn implicit_repeat_move_becomes_line() {
        assert_eq!(parse_path("M0 0 10 0 10 10"), [Move((0.0, 0.0)), Line((10.0, 0.0)), Line((10.0, 10.0))]);
        assert_eq!(parse_path("m1 1 10 0 0 10"), [Move((1.0, 1.0)), Line((11.0, 1.0)), Line((11.0, 11.0))]);
    }

    #[test]
    fn number_quirks() {
        assert_eq!(parse_path("M1-2"), [Move((1.0, -2.0))]);
        assert_eq!(parse_path("M.5.5"), [Move((0.5, 0.5))]);
        assert_eq!(parse_path("M1e1 2e1"), [Move((10.0, 20.0))]);
    }

    #[test]
    fn arc_quarter_circle() {
        let path = parse_path("M10 0 A10 10 0 0 1 0 10");
        let [_, Cubic(a, b, end)] = path[..] else { panic!("{path:?}") };
        assert!(near(a, (10.0, 5.523), 1e-3) && near(b, (5.523, 10.0), 1e-3) && end == (0.0, 10.0), "{path:?}");
        assert_eq!(parse_path("M10 0 A-10 -10 0 0 1 0 10"), path);
    }

    #[test]
    fn arc_abutted_flags() {
        let path = parse_path("M0 0 A10 10 0 011 1");
        assert!(matches!(path.last(), Some(Cubic(_, _, (1.0, 1.0)))), "{path:?}");
        assert_eq!(parse_path("M0 0a10 10 0 01.5.5"), parse_path("M0 0 A10,10 0 0,1 .5,.5"));
    }

    #[test]
    fn arc_degenerate_zero_radius_is_line() {
        assert_eq!(parse_path("M0 0 A0 5 0 0 1 10 0"), [Move((0.0, 0.0)), Line((10.0, 0.0))]);
        assert_eq!(parse_path("M0 0 A5 0 0 0 1 10 0"), [Move((0.0, 0.0)), Line((10.0, 0.0))]);
    }

    #[test]
    fn arc_degenerate_same_point_skipped() {
        // Not there, but a line without a length: as in Chrome, it has caps.
        assert_eq!(parse_path("M0 0 A5 5 0 0 1 0 0"), [Move((0.0, 0.0)), Line((0.0, 0.0))]);
    }

    #[test]
    fn malformed_parses_valid_prefix() {
        let start = [Move((10.0, 10.0))];
        for d in [
            "M10 10 Lfoo",
            "M10 10 L5",
            "M10 10 L5 Z",
            "M10 10 5 x Z",
            "M10 10 L,5 5",
            "M10 10 L5,,5",
            "M10 10 L5. 5",
            "M10 10 L5 5e",
            "M10 10 L1e39 5 6 6",
            "M10 10 B5 5",
            "M10 10 A5 5 0 2 0 9 9",
            "M10 10 A5 5 0 0 9 9",
            "M10 10\u{b}L5 5",
            "M10 10\u{a0}L5 5",
            "M10 10 \u{e9}",
        ] {
            assert_eq!(parse_path(d), start, "{d}");
        }
        assert_eq!(parse_path("M10 10 Z 5 5 L9 9"), [Move((10.0, 10.0)), Close]);
        assert_eq!(parse_path("M10 10 Z, L9 9"), [Move((10.0, 10.0)), Close]);
        assert_eq!(parse_path("M10 10,\u{c}Z\n"), [Move((10.0, 10.0)), Close]);
    }

    #[test]
    fn a_path_starts_with_a_move() {
        for d in ["L5 5 M1 1 L2 2", "Z", "5 5", "z M1 1", "none", ",M1 1", "M", "M5"] {
            assert_eq!(parse_path(d), [], "{d}");
        }
    }

    #[test]
    fn empty_is_empty() {
        assert_eq!(parse_path(""), []);
        assert_eq!(parse_path("   \t\n "), []);
    }

    #[test]
    fn a_path_is_read_up_to_the_most_lines() {
        assert_eq!(parse_path(&("M0 0".to_string() + &"Z".repeat(MAX_LINES + 9))).len(), MAX_LINES + 1);
    }

    #[test]
    fn points_basic() {
        assert_eq!(parse_points("50,5 90,90 10,90"), [(50.0, 5.0), (90.0, 90.0), (10.0, 90.0)]);
        assert_eq!(parse_points(" 1 , 2 , "), [(1.0, 2.0)]);
    }

    #[test]
    fn points_sign_separator() {
        assert_eq!(parse_points("0,0 1-2"), [(0.0, 0.0), (1.0, -2.0)]);
    }

    #[test]
    fn points_odd_trailing_dropped() {
        assert_eq!(parse_points("0,0 5"), [(0.0, 0.0)]);
        assert_eq!(parse_points("0,0 5,"), [(0.0, 0.0)]);
    }

    #[test]
    fn points_with_an_error_are_none() {
        for points in ["0,0 1,1 x", "0,0 5 x", ",0,0", "0,0,,1,1", "0,0 1,1.", "0,0 1,1px", "0,0 1e39,1", "x"] {
            assert_eq!(parse_points(points), [], "{points}");
        }
    }

    fn all_lines() -> Budget<'static> {
        Budget::new()
    }

    /// Every way around: each point is on the ellipse, they go one way, and the ends are where they should be.
    #[test]
    fn arcs_are_on_their_ellipse() {
        for (turned, (rx, ry)) in [(0.0f32, (10.0f32, 10.0f32)), (30.0, (20.0, 8.0)), (-100.0, (9.0, 30.0)), (725.0, (12.0, 11.0))] {
            for (x, y) in [(5.0, 3.0), (-9.0, 4.0), (0.01, -0.01), (-7.0, -7.0), (0.0, 15.9)] {
                for (large, sweep) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    let d = format!("M3 4a{rx} {ry} {turned} {large} {sweep} {x} {y}");
                    let contours = flatten(&parse_path(&d), 40.0, &mut all_lines());
                    let [(points, false)] = &contours[..] else { panic!("{d}: {contours:?}") };
                    assert_eq!((points[0], points[points.len() - 1]), ((3.0, 4.0), (3.0 + x, 4.0 + y)));
                    let (sin, cos) = sin_cos(turned);
                    // In the frame of the ellipse, where that is a circle.
                    let round: Vec<(f64, f64)> = points
                        .iter()
                        .map(|p| (p.0 as f64, p.1 as f64))
                        .map(|(x, y)| ((cos * x + sin * y) / rx as f64, (cos * y - sin * x) / ry as f64))
                        .collect();
                    // Its center, from three points of it that are not close.
                    let [a, b, c] = [0, round.len() / 2, round.len() - 1].map(|i| round[i]);
                    let (p, q) = ((b.0 - a.0, b.1 - a.1), (c.0 - a.0, c.1 - a.1));
                    let det = 2.0 * (p.0 * q.1 - p.1 * q.0);
                    let (pp, qq) = (p.0 * p.0 + p.1 * p.1, q.0 * q.0 + q.1 * q.1);
                    let center = (a.0 + (q.1 * pp - p.1 * qq) / det, a.1 + (p.0 * qq - q.0 * pp) / det);
                    let is_short = pp < 1e-3;
                    let mut angle = 0.0;
                    for pair in round.windows(2) {
                        let [u, v] = [pair[0], pair[1]].map(|p| (p.0 - center.0, p.1 - center.1));
                        let radius = (u.0 * u.0 + u.1 * u.1).sqrt();
                        assert!(is_short || (radius - 1.0).abs() < 2e-3, "{d}: {radius}");
                        let turn = u.0 * v.1 - u.1 * v.0;
                        assert!(is_short || (turn > 0.0) == (sweep == 1), "{d} turns back");
                        angle += turn.abs();
                    }
                    assert!(is_short || (angle > 3.1) == (large == 1), "{d}: {angle}");
                }
            }
        }
    }

    #[test]
    fn arcs_between_close_ends_are_short() {
        // Not all around, though the two directions from the center are the same number.
        for d in ["M0 0A1e7 1e7 0 0 1 1e-3 0", "M5 5A1e9 1e9 0 0 0 5.001 5", "M0 0A3e38 3e38 0 0 1 9 9"] {
            let path = parse_path(d);
            for p in flatten(&path, 1.0, &mut all_lines()).iter().flat_map(|(points, _)| points) {
                assert!(p.0.abs() < 9.1 && p.1.abs() < 9.1, "{d}: {p:?}");
            }
        }
        // And all around with the other flag, in four parts.
        assert_eq!(parse_path("M5 5A9 9 0 1 0 5.001 5").len(), 5);
    }

    #[test]
    fn an_arc_with_small_radii_is_half_an_ellipse() {
        let path = parse_path("M0 20A1 2 0 0 1 40 20");
        assert!(matches!(path[..], [_, Cubic(..), Cubic(_, _, (40.0, 20.0))]), "{path:?}");
        let (Cubic(_, _, top), Cubic(on, _, _)) = (path[1], path[2]) else { panic!() };
        assert!(near(top, (20.0, -20.0), 1e-4) && near(on, (31.046, -20.0), 1e-3), "{top:?} {on:?}");
    }

    #[test]
    fn curves_are_as_exact_as_they_have_to_be() {
        let circle = |r: f32, scale: f32| {
            let k = r * QUARTER;
            flatten(&[Move((r, 0.0)), Cubic((r, k), (k, r), (0.0, r))], scale, &mut all_lines())[0].0.clone()
        };
        let off = |r: f32, scale: f32| {
            let points = circle(r, scale);
            let middle = |p: &[(f32, f32)]| ((p[0].0 + p[1].0) / 2.0, (p[0].1 + p[1].1) / 2.0);
            points.windows(2).map(middle).map(|(x, y)| (r - (x * x + y * y).sqrt()) * scale).fold(0.0, f32::max)
        };
        for (r, scale, most) in [
            (0.5, 1.0, FLATNESS),
            (9.7, 1.0, FLATNESS),
            (3.3, 100.0, FLATNESS),
            (1e-3, 3e5, FLATNESS),
            (1300.0, 1.0, 0.1),
        ] {
            assert!(off(r, scale) <= most * 1.1, "{r} {scale}: {}", off(r, scale));
        }
        // No more than needed, and no more than there can be.
        assert_eq!([(0.02, 1.0), (9.7, 1.0), (1e9, 1.0)].map(|(r, scale)| circle(r, scale).len() - 1), [1, 12, 64]);
        assert_eq!(flatten(&[Move((0.0, 0.0)), Cubic((f32::NAN, 0.0), (0.0, f32::INFINITY), (1.0, 1.0))], 1.0, &mut all_lines()).len(), 1);
    }

    #[test]
    fn contours() {
        let of = |d: &str| flatten(&parse_path(d), 1.0, &mut all_lines());
        let (a, b, c) = ((0.0, 0.0), (1.0, 0.0), (1.0, 1.0));
        assert_eq!(of("M0 0H1V1"), [(vec![a, b, c], false)]);
        assert_eq!(of("M0 0H1V1Z"), [(vec![a, b, c], true)]);
        // It goes on from the start of the one before.
        assert_eq!(of("M0 0H1ZH1V1"), [(vec![a, b], true), (vec![a, b, c], false)]);
        assert_eq!(of("M5 5M0 0H1M9 9M1 0V1ZM3 3"), [(vec![a, b], false), (vec![b, c], true)]);
        assert_eq!(of("M0 0Z"), [(vec![a], true)]);
        assert_eq!(of("M0 0"), []);
    }

    #[test]
    fn a_page_has_only_so_many_lines() {
        let mut left = Budget::new();
        left.take_lines(MAX_LINES - 10);
        assert_eq!(flatten(&parse_path("M0 0H1V1Z"), 1.0, &mut left).len(), 1);
        assert_eq!(flatten(&parse_path("M0 0H1V1H0V0H1V1Z"), 1.0, &mut left).len(), 0);
        // None after that, not even a small one.
        assert_eq!(flatten(&parse_path("M0 0H1"), 1.0, &mut left).len(), 0);
    }

    #[test]
    fn random_bytes_are_read() {
        let mut seed = 7u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed >> 16
        };
        let words = [
            "M", "m", "L", "l", "H", "h", "V", "v", "C", "c", "S", "s", "Q", "q", "T", "t", "A", "a", "Z", "z", " ", ",", "-",
            "+", ".", "e", "0", "1", "9", "1e38", "-3e38", "1e-45", "1e39", "0.5", "\u{e9}", "x", "\n", " 1 1", " 1 1 0 0 1 1 1",
        ];
        for _ in 0..3000 {
            let d: String = "M0 0".chars().chain((0..next() % 40).flat_map(|_| words[next() as usize % words.len()].chars())).collect();
            for scale in [0.0, 1.0, f32::INFINITY, f32::NAN] {
                flatten(&parse_path(&d), scale, &mut all_lines());
            }
            parse_points(&d[4..]);
        }
    }
}
