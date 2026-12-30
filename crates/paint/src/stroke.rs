//! The outline of a stroke, and what any contours that lie on each other cover together.

use starfish_style::{LineCap, LineJoin};

use crate::svg::Budget;
use crate::svg_path::{FLATNESS, Seg, curve_lines, curve_point};

type Point = (f64, f64);

pub(crate) struct Stroke {
    pub width: f32,
    pub cap: LineCap,
    pub join: LineJoin,
    pub miter_limit: f32,
}

/// A line that is shorter than this in px has no direction, as in Chrome: a path that comes back to 2.9999998 instead of 3
/// has no corner there.
const SHORTEST: f64 = 1.0 / 4096.0;

/// The most lines of a round join or cap.
const MAX_ARC_LINES: u32 = 64;

/// Follows a path with its two sides. A corner adds what is missing on its outer side, and goes through the point itself
/// on the inner one. A curve covers what a line of the width sweeps that goes along it upright to it, in pieces from one of
/// its points to the next. Each piece turns the same way, also where that line turns faster than it goes on.
struct Pen<'a> {
    stroke: &'a Stroke,
    half: f64,
    shortest: f64,
    /// The cosine and the sine of a step of an arc.
    step: Point,
    /// The cosine of the most that a curve turns at one of its points without an arc on its inner side.
    gentle: f64,
    /// To the right and to the left of the path where y is down.
    sides: [Vec<Point>; 2],
    start: Point,
    at: Point,
    /// Where the line to `at` starts, and `at` itself after a corner: then nothing crosses.
    before: Point,
    /// The directions that the contour starts with and has now. `None` before its first line that has one.
    first: Option<Point>,
    now: Option<Point>,
    /// Whether there is anything after the `Move`, also without a length.
    is_open: bool,
    lines: Vec<[f64; 4]>,
}

/// The stroke of a path as closed contours in its units, of which `scale` is how many px one is. They all go the same
/// way around, and overlap. Empty if the page has no more lines.
pub(crate) fn outline(path: &[Seg], stroke: &Stroke, scale: f64, left: &mut Budget) -> Vec<[f64; 4]> {
    let half = stroke.width as f64 / 2.0;
    // Of half a step. The chord is as far from its arc as that of a curve, if that is not too many lines.
    let cos = (1.0 - FLATNESS as f64 / (half * scale)).clamp(0.5f64.sqrt(), LEAST_STEP);
    let step = (2.0 * cos * cos - 1.0, 2.0 * cos * (1.0 - cos * cos).sqrt());
    let mut pen = Pen {
        stroke,
        half,
        shortest: SHORTEST / scale,
        step,
        // Two steps, for which the chord is 4 times as far from its arc.
        gentle: (2.0 * step.0 * step.0 - 1.0).max(0.0),
        sides: [Vec::new(), Vec::new()],
        start: (0.0, 0.0),
        at: (0.0, 0.0),
        before: (0.0, 0.0),
        first: None,
        now: None,
        is_open: false,
        lines: Vec::new(),
    };
    let mut from = (0.0, 0.0);
    let mut start = from;
    let mut taken = 0;
    for seg in path {
        match *seg {
            Seg::Move(p) => {
                pen.end(false);
                (pen.start, pen.at) = (wide(p), wide(p));
                (start, from) = (p, p);
            }
            Seg::Line(p) => {
                pen.line(wide(p));
                from = p;
            }
            Seg::Cubic(a, b, end) => {
                pen.curve([from, a, b, end], scale as f32);
                from = end;
            }
            Seg::Close => {
                pen.end(true);
                from = start;
            }
        }
        if !pen.pay(&mut taken, left) {
            return Vec::new();
        }
    }
    pen.end(false);
    if pen.pay(&mut taken, left) { pen.lines } else { Vec::new() }
}

/// The cosine of half of a step when a half of a circle has `MAX_ARC_LINES`.
const LEAST_STEP: f64 = 0.999_698_818_696_204_2;

fn wide((x, y): (f32, f32)) -> Point {
    (x as f64, y as f64)
}

fn cross(a: Point, b: Point) -> f64 {
    a.0 * b.1 - a.1 * b.0
}

impl Pen<'_> {
    /// Takes the lines from the budget that came since the last time.
    fn pay(&self, taken: &mut usize, left: &mut Budget) -> bool {
        let all = self.lines.len() + self.sides[0].len() + self.sides[1].len();
        let more = all.saturating_sub(*taken);
        *taken = all.max(*taken);
        left.take_lines(more)
    }

    /// The direction from `a` to `b`, `None` if they are too close for one.
    fn direction(&self, a: Point, b: Point) -> Option<Point> {
        let (x, y) = (b.0 - a.0, b.1 - a.1);
        let length = (x * x + y * y).sqrt();
        (length > self.shortest).then(|| (x / length, y / length))
    }

    /// From the path to its first side.
    fn out(&self, direction: Point) -> Point {
        (-direction.1 * self.half, direction.0 * self.half)
    }

    fn push(&mut self, side: usize, (x, y): Point) {
        let (x, y) = (self.at.0 + x, self.at.1 + y);
        self.sides[side].push((x, y));
    }

    fn line(&mut self, to: Point) {
        self.is_open = true;
        let Some(direction) = self.direction(self.at, to) else { return };
        self.turn(direction);
        self.go(to, direction);
    }

    fn go(&mut self, to: Point, direction: Point) {
        self.before = std::mem::replace(&mut self.at, to);
        self.push_both(self.out(direction));
    }

    fn curve(&mut self, [start, a, b, end]: [(f32, f32); 4], scale: f32) {
        self.is_open = true;
        let (first, last) = (wide(start), wide(end));
        let leaves = [a, b, end].iter().find_map(|p| self.direction(first, wide(*p)));
        let arrives = [b, a, start].iter().find_map(|p| self.direction(wide(*p), last));
        let (Some(leaves), Some(arrives)) = (leaves, arrives) else { return };
        // Its corners and caps go by the curve, and not by its first and its last chord.
        self.turn(leaves);
        // Its sides turn as much as it does, but where it is rounder than the stroke is wide they are the longer ones. So
        // about its radius, and as if it was as much larger.
        let far = |p: (f32, f32), q: (f32, f32)| ((q.0 - p.0) * (q.0 - p.0) + (q.1 - p.1) * (q.1 - p.1)).sqrt();
        let bend = |p: (f32, f32), q: (f32, f32), r: (f32, f32)| far((p.0 + r.0, p.1 + r.1), (2.0 * q.0, 2.0 * q.1));
        let leg = (far(start, a) + far(a, b) + far(b, end)) / 3.0;
        let radius = 1.5 * leg * leg / bend(start, a, b).max(bend(a, b, end));
        let larger = if radius < self.half as f32 { 1.0 + self.half as f32 / radius } else { 1.0 };
        let count = curve_lines(start, a, b, end, scale * larger);
        let mut middle = Some(leaves);
        for i in 1..=count as u32 {
            let to = if i == count as u32 { last } else { wide(curve_point([start, a, b, end], i as f32 / count)) };
            let Some(direction) = self.direction(self.at, to) else { continue };
            let now = self.now.unwrap_or(direction);
            let between = self.direction((0.0, 0.0), (now.0 + direction.0, now.1 + direction.1)).unwrap_or(direction);
            self.bend(direction, middle.take().unwrap_or(between));
            self.go(to, direction);
        }
        self.bend(arrives, arrives);
    }

    /// Goes on in another direction inside of a curve, whose own one is `middle` there.
    fn bend(&mut self, to: Point, middle: Point) {
        let Some(from) = self.now.replace(to).filter(|from| *from != to) else { return };
        let way = cross(from, to);
        let (outer, sign) = if way > 0.0 { (1, -1.0) } else { (0, 1.0) };
        let half = self.half;
        let of = |direction: Point, sign: f64| (-direction.1 * half * sign, direction.0 * half * sign);
        let (old, new) = (of(from, sign), of(to, sign));
        self.settle(outer, old);
        self.arc(outer, old, new, -sign);
        self.push(outer, new);
        let (inner, old, new) = (1 - outer, of(from, -sign), of(to, -sign));
        if from.0 * to.0 + from.1 * to.1 >= self.gentle {
            self.settle(inner, of(middle, -sign));
        } else {
            // The lines on both sides can be too short to cover what is between them. So that part of a circle comes, too.
            self.settle(inner, old);
            self.push(inner, (0.0, 0.0));
            self.push(inner, new);
            self.arc(inner, new, old, sign);
            self.push(inner, old);
            self.push(inner, (0.0, 0.0));
            self.push(inner, new);
        }
        self.before = self.at;
    }

    /// Moves the last point of a side, which is the end of a line of a curve, to where the next one starts.
    fn settle(&mut self, side: usize, (x, y): Point) {
        self.sides[side].pop();
        let (at, end) = (self.at, (self.at.0 + x, self.at.1 + y));
        if let Some(start) = self.sides[side].last().copied() {
            let (u, v, w) = ((start.0 - self.before.0, start.1 - self.before.1), (x, y), (at.0 - self.before.0, at.1 - self.before.1));
            let (s, t) = (cross(w, v) / cross(u, v), cross(w, u) / cross(u, v));
            if 0.0 < s && s < 1.0 && 0.0 < t && t < 1.0 {
                // Its two ends cross where the curve is rounder than the stroke is wide. What is past there is a triangle
                // that turns the other way, so it goes around it once more than back.
                let crossing = (self.before.0 + u.0 * s, self.before.1 + u.1 * s);
                self.sides[side].extend([crossing, end, start, crossing]);
            }
        }
        self.sides[side].push(end);
    }

    fn push_both(&mut self, (x, y): Point) {
        self.push(0, (x, y));
        self.push(1, (-x, -y));
    }

    /// Goes on in another direction from where it is.
    fn turn(&mut self, to: Point) {
        self.before = self.at;
        let new = self.out(to);
        let Some(from) = self.now.replace(to) else {
            self.first = Some(to);
            self.push_both(new);
            return;
        };
        if from == to {
            return;
        }
        let old = self.out(from);
        let way = cross(from, to);
        // The first side is the outer one if it turns away from it, and then the arc goes against the numbers.
        let (outer, sign) = if way > 0.0 { (1, -1.0) } else { (0, 1.0) };
        let dot = from.0 * to.0 + from.1 * to.1;
        match self.stroke.join {
            LineJoin::Round => self.arc(outer, (sign * old.0, sign * old.1), (sign * new.0, sign * new.1), -sign),
            // The length of the miter by the width, squared, is 2 / (1 + dot).
            LineJoin::Miter if 2.0 <= (self.stroke.miter_limit as f64) * (self.stroke.miter_limit as f64) * (1.0 + dot) => {
                let by = sign / (1.0 + dot);
                self.push(outer, ((old.0 + new.0) * by, (old.1 + new.1) * by));
            }
            _ => {}
        }
        self.push(1 - outer, (0.0, 0.0));
        self.push_both(new);
    }

    /// The points of an arc around `at` but for its ends, which are at most half a circle apart.
    fn arc(&mut self, side: usize, from: Point, to: Point, way: f64) {
        let (cos, sin) = (self.step.0, self.step.1 * way);
        let mut now = from;
        for _ in 1..MAX_ARC_LINES {
            now = (now.0 * cos - now.1 * sin, now.0 * sin + now.1 * cos);
            if cross(now, to) * way <= 0.0 {
                break;
            }
            self.push(side, now);
        }
    }

    /// Adds the cap to the first side where the path ends in this direction.
    fn cap(&mut self, direction: Point) {
        let (x, y) = self.out(direction);
        match self.stroke.cap {
            LineCap::Butt => {}
            LineCap::Round => self.arc(0, (x, y), (-x, -y), -1.0),
            LineCap::Square => {
                let ahead = (y, -x);
                self.push(0, (x + ahead.0, y + ahead.1));
                self.push(0, (ahead.0 - x, ahead.1 - y));
            }
        }
    }

    /// Ends a contour, and goes back to its start.
    fn end(&mut self, is_closed: bool) {
        if is_closed {
            self.line(self.start);
        }
        if self.is_open && self.now.is_none() && self.stroke.cap != LineCap::Butt {
            // A line without a length has caps, but no corners.
            self.turn((1.0, 0.0));
        } else if let Some(first) = self.first.filter(|_| is_closed) {
            self.turn(first);
            for side in [0, 1] {
                self.close(side);
            }
        }
        if let Some((first, last)) = self.first.zip(self.now).filter(|_| !self.sides[0].is_empty()) {
            self.cap(last);
            let back = std::mem::take(&mut self.sides[1]);
            self.sides[0].extend(back.iter().rev());
            self.at = self.start;
            self.cap((-first.0, -first.1));
            self.close(0);
        }
        self.at = self.start;
        (self.first, self.now, self.is_open) = (None, None, false);
    }

    /// Makes lines of a side. Those of the second one go back.
    fn close(&mut self, side: usize) {
        let points = std::mem::take(&mut self.sides[side]);
        let Some(mut from) = points.last().copied() else { return };
        for to in points {
            let (a, b) = if side == 0 { (from, to) } else { (to, from) };
            self.lines.push([a.0, a.1, b.0, b.1]);
            from = to;
        }
    }
}

/// A line of the pieces, which goes down.
struct Edge {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    way: i32,
    /// From where it is an edge of them all, and whether they are to the right of it.
    since: Option<(f64, bool)>,
}

impl Edge {
    fn x(&self, y: f64) -> f64 {
        if y <= self.y0 {
            self.x0
        } else if y >= self.y1 {
            self.x1
        } else {
            self.x0 + (self.x1 - self.x0) * ((y - self.y0) / (self.y1 - self.y0))
        }
    }

    /// Puts out what has been an edge of them all, down to `y`.
    fn stop(&mut self, y: f64, out: &mut Vec<[f32; 4]>) {
        let Some((since, is_left)) = self.since.take() else { return };
        let (top, bottom) = ([self.x(since) as f32, since as f32], [self.x(y) as f32, y as f32]);
        let (a, b) = if is_left { (bottom, top) } else { (top, bottom) };
        out.push([a[0], a[1], b[0], b[1]]);
    }
}

/// Two lines that are closer than this in px are not told apart, and neither are two crossings.
const CLOSE: f64 = 1.0 / 256.0;

/// The lines around all that closed contours cover, between two rows. `cover` counts the sum of areas, and where
/// pieces lie on each other within a pixel, that is too much.
///
/// It goes down from one end of a line to the next. Between them the lines have an order, which changes only where two
/// cross. The left and the right ends of what is covered are always added in pairs, so a wrong order is wrong only there.
// shortcut: with no steps left in the budget the pieces stay as they are; a tree in place of `active` would take fewer.
pub(crate) fn merged(lines: &[[f64; 4]], even_odd: bool, rows: (f32, f32), left: &mut Budget) -> Vec<[f32; 4]> {
    let mut edges: Vec<Edge> = Vec::new();
    for &[x0, y0, x1, y1] in lines {
        // As in the list of commands, so that the ends of two that belong together are the same.
        let (y0, y1) = (y0 as f32 as f64, y1 as f32 as f64);
        let (x0, y0, x1, y1, way) = if y0 < y1 { (x0, y0, x1, y1, 1) } else { (x1, y1, x0, y0, -1) };
        let whole = Edge { x0, y0, x1, y1, way, since: None };
        let (top, bottom) = (y0.max(rows.0 as f64), y1.min(rows.1 as f64));
        if top < bottom {
            edges.push(Edge { x0: whole.x(top), y0: top, x1: whole.x(bottom), y1: bottom, ..whole });
        }
    }
    edges.sort_by(|a, b| a.y0.total_cmp(&b.y0));
    let mut ends: Vec<f64> = edges.iter().flat_map(|e| [e.y0, e.y1]).collect();
    ends.sort_by(f64::total_cmp);
    ends.dedup();

    let is_out = |turns: i32| if even_odd { turns % 2 == 0 } else { turns == 0 };
    let mut out = Vec::new();
    // Those between two ends, from left to right, with their places at both.
    let mut active: Vec<(f64, f64, usize)> = Vec::new();
    let mut cuts: Vec<f64> = Vec::new();
    let mut started = 0;
    for pair in ends.windows(2) {
        let (top, bottom) = (pair[0], pair[1]);
        active.retain(|&(_, _, i)| {
            let stays = edges[i].y1 > top;
            if !stays {
                let end = edges[i].y1;
                edges[i].stop(end, &mut out);
            }
            stays
        });
        let new = edges[started..].partition_point(|e| e.y0 <= top);
        active.extend((started..started + new).map(|i| (0.0, 0.0, i)));
        started += new;
        for (x0, x1, i) in &mut active {
            (*x0, *x1) = (edges[*i].x(top), edges[*i].x(bottom));
        }
        if !left.take_steps(active.len() + 1) || !sort_by_middle(&mut active, left) {
            return summed(lines);
        }
        cuts.clear();
        // In the order of their middles, those that do not cross are in order at both ends.
        let mut most = (f64::MIN, f64::MIN);
        let is_in_order = active.iter().all(|&(x0, x1, _)| {
            let is_next = x0 >= most.0 - CLOSE && x1 >= most.1 - CLOSE;
            most = (most.0.max(x0), most.1.max(x1));
            is_next
        });
        if !is_in_order && !crossings(&active, (top, bottom), &mut cuts, left) {
            return summed(lines);
        }
        cuts.push(bottom);
        let mut from = top;
        for &to in &cuts {
            if to != bottom && (to - from < CLOSE || bottom - to < CLOSE) {
                continue;
            }
            if from > top || to < bottom {
                for (x0, x1, i) in &mut active {
                    (*x0, *x1) = (edges[*i].x(from), edges[*i].x(to));
                }
                if !left.take_steps(active.len()) || !sort_by_middle(&mut active, left) {
                    return summed(lines);
                }
            }
            let mut turns = 0;
            for &(_, _, i) in &active {
                let edge = &mut edges[i];
                let before = turns;
                turns += edge.way;
                let is_left = is_out(before);
                if is_left == is_out(turns) {
                    edge.stop(from, &mut out);
                } else if edge.since.is_none_or(|(_, was_left)| was_left != is_left) {
                    edge.stop(from, &mut out);
                    edge.since = Some((from, is_left));
                }
            }
            from = to;
        }
    }
    for (_, _, i) in active {
        let end = edges[i].y1;
        edges[i].stop(end, &mut out);
    }
    // Those that crossings add. If they do not fit, there are still some left for the next shapes.
    let more = out.len().saturating_sub(lines.len());
    if more <= left.lines && left.take_lines(more) { out } else { summed(lines) }
}

/// Mostly they are in order already. `false` if there are no steps left for it.
fn sort_by_middle(active: &mut [(f64, f64, usize)], left: &mut Budget) -> bool {
    if active.is_sorted_by(|a, b| a.0 + a.1 <= b.0 + b.1) {
        return true;
    }
    active.sort_by(|a, b| (a.0 + a.1).total_cmp(&(b.0 + b.1)));
    left.take_steps(active.len() * active.len().ilog2() as usize)
}

/// Finds the rows where lines cross, between two. `false` if there are no steps left for it.
fn crossings(active: &[(f64, f64, usize)], (top, bottom): (f64, f64), rows: &mut Vec<f64>, left: &mut Budget) -> bool {
    let mut places: Vec<(f64, f64)> = active.iter().map(|&(x0, x1, _)| (x0, x1)).collect();
    places.sort_by(|a, b| a.0.total_cmp(&b.0));
    if !left.take_steps(places.len() * places.len().max(1).ilog2() as usize) {
        return false;
    }
    // Sorts them as they are at the bottom, one by one: who passes another one crosses it.
    for i in 1..places.len() {
        for at in (1..=i).rev() {
            let (a, b) = (places[at - 1], places[at]);
            if a.1 <= b.1 {
                break;
            }
            if !left.take_steps(1) {
                return false;
            }
            let (above, below) = (b.0 - a.0, a.1 - b.1);
            if above > CLOSE && below > CLOSE {
                // As it is in the list of commands, too.
                rows.push((top + (bottom - top) * (above / (above + below))) as f32 as f64);
            }
            places.swap(at - 1, at);
        }
    }
    rows.sort_by(f64::total_cmp);
    rows.dedup();
    true
}

/// The pieces as they are.
fn summed(lines: &[[f64; 4]]) -> Vec<[f32; 4]> {
    lines.iter().map(|l| l.map(|v| v as f32)).filter(|l| l[1] != l[3]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::svg::{MAX_LINES, MAX_STEPS};
    use crate::svg_path::parse_path;
    use LineCap::{Butt, Square};
    use LineJoin::{Bevel, Miter};
    use starfish_glyph::{Coverage, cover};

    const SIDE: usize = 40;
    const ROWS: (f32, f32) = (0.0, SIDE as f32);

    fn stroke_of(d: &str, width: f32, cap: LineCap, join: LineJoin) -> Vec<[f64; 4]> {
        outline(&parse_path(d), &Stroke { width, cap, join, miter_limit: 4.0 }, 1.0, &mut Budget::new())
    }

    fn whole(lines: &[[f64; 4]]) -> Vec<[f32; 4]> {
        merged(lines, false, ROWS, &mut Budget::new())
    }

    /// The lines around some corners.
    fn polygon(points: &[Point]) -> Vec<[f64; 4]> {
        (0..points.len()).map(|i| (points[i], points[(i + 1) % points.len()])).map(|(a, b)| [a.0, a.1, b.0, b.1]).collect()
    }

    fn page(lines: &[[f32; 4]]) -> Vec<u8> {
        let mut out = vec![0; SIDE * SIDE];
        if let Some(Coverage { area: [left, top, right, _], data }) = cover(lines, [0, 0, SIDE as i32, SIDE as i32], false) {
            let width = (right - left) as usize;
            for (i, covered) in data.iter().enumerate() {
                out[(top as usize + i / width) * SIDE + left as usize + i % width] = *covered;
            }
        }
        out
    }

    /// How often the lines go around a point.
    fn turns_at(lines: &[[f64; 4]], (x, y): Point) -> i32 {
        let is_left = |l: &&[f64; 4]| (l[1] <= y) != (l[3] <= y) && l[0] + (y - l[1]) * (l[2] - l[0]) / (l[3] - l[1]) <= x;
        lines.iter().filter(is_left).map(|l| if l[1] < l[3] { 1 } else { -1 }).sum()
    }

    /// The part of each pixel that is covered, by the exact crossings of 64 rows in each.
    fn sampled(lines: &[[f64; 4]], even_odd: bool) -> Vec<f64> {
        let mut out = vec![0.0; SIDE * SIDE];
        for row in 0..SIDE * 64 {
            let y = (row as f64 + 0.5) / 64.0;
            let mut hits: Vec<(f64, i32)> = Vec::new();
            for [x0, y0, x1, y1] in lines {
                if (*y0 <= y) != (*y1 <= y) {
                    hits.push((x0 + (y - y0) * (x1 - x0) / (y1 - y0), if y0 < y1 { 1 } else { -1 }));
                }
            }
            hits.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut turns = 0;
            for pair in hits.windows(2) {
                turns += pair[0].1;
                let is_in = if even_odd { turns % 2 != 0 } else { turns != 0 };
                let (from, to) = (pair[0].0.clamp(0.0, SIDE as f64), pair[1].0.clamp(0.0, SIDE as f64));
                for x in from as usize..(to.ceil() as usize).min(SIDE) {
                    let part = (to.min(x as f64 + 1.0) - from.max(x as f64)).max(0.0);
                    out[row / 64 * SIDE + x] += if is_in { part * 255.0 / 64.0 } else { 0.0 };
                }
            }
        }
        out
    }

    fn assert_near(lines: &[[f64; 4]], most: f64, what: &str) {
        for even_odd in [false, true] {
            let got = page(&merged(lines, even_odd, ROWS, &mut Budget::new()));
            for (i, (got, want)) in got.iter().zip(sampled(lines, even_odd)).enumerate() {
                assert!((*got as f64 - want).abs() <= most, "{what}, {even_odd}: {got}, not {want}, at {}, {}", i % SIDE, i / SIDE);
            }
        }
    }

    struct Random(u32);

    impl Random {
        fn next(&mut self, most: f64) -> f64 {
            self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
            (self.0 >> 8) as f64 / (1 << 24) as f64 * most
        }
    }

    #[test]
    fn a_line_is_a_rectangle() {
        for (d, corners) in [
            ("M5 10H30", [(5.0, 8.0), (30.0, 8.0), (30.0, 12.0), (5.0, 12.0)]),
            // 3, 4 and 5: half of the width is 1.2 across and 1.6 down.
            ("M7 5L22 25", [(8.6, 3.8), (23.6, 23.8), (20.4, 26.2), (5.4, 6.2)]),
        ] {
            let want: Vec<[f32; 4]> = polygon(&corners).iter().map(|l| l.map(|v| v as f32)).collect();
            assert_eq!(page(&whole(&stroke_of(d, 4.0, Butt, Miter))), page(&want), "{d}");
            // A point in the middle, and back again over all of it, change nothing.
            let twice = if d.contains('H') { "M5 10H17H30H5" } else { "M7 5L13 13 22 25 7 5" };
            assert_eq!(page(&whole(&stroke_of(twice, 4.0, Butt, Miter))), page(&want), "{twice}");
        }
        // Not even a line as thin as this is more or less than its area.
        for width in [0.01f32, 0.3, 0.9] {
            let ink: f64 = whole(&stroke_of("M5 10.5H35", width, Butt, Miter)).iter().map(|l| (l[0] + l[2]) as f64 / 2.0 * (l[1] - l[3]) as f64).sum();
            assert!((ink.abs() - 30.0 * width as f64).abs() < 1e-3, "{width}: {ink}");
        }
    }

    /// Where the lines go around, against the distance from the path, whose caps and joins are round.
    #[test]
    fn a_round_stroke_is_what_is_near_its_path() {
        let mut random = Random(5);
        for round in 0..60 {
            let points: Vec<Point> = (0..2 + round % 5).map(|_| (4.0 + random.next(32.0), 4.0 + random.next(32.0))).collect();
            // Also with lines that are much shorter than it is wide.
            let points: Vec<Point> = if round % 3 == 0 { points.iter().map(|p| (18.0 + p.0 / 10.0, 18.0 + p.1 / 10.0)).collect() } else { points };
            let is_closed = round % 2 == 0;
            let d: String = points.iter().enumerate().map(|(i, p)| format!("{}{} {}", if i == 0 { "M" } else { "L" }, p.0, p.1)).collect();
            let half = 0.5 + random.next(6.0);
            let lines = stroke_of(&format!("{d}{}", if is_closed { "Z" } else { "" }), 2.0 * half as f32, LineCap::Round, LineJoin::Round);
            let segments = &polygon(&points)[..points.len() - usize::from(!is_closed)];
            for _ in 0..400 {
                let (x, y) = (random.next(40.0), random.next(40.0));
                let distance = |l: &[f64; 4]| {
                    let (dx, dy) = (l[2] - l[0], l[3] - l[1]);
                    let t = (((x - l[0]) * dx + (y - l[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                    ((x - l[0] - t * dx) * (x - l[0] - t * dx) + (y - l[1] - t * dy) * (y - l[1] - t * dy)).sqrt()
                };
                let least = segments.iter().map(distance).fold(f64::MAX, f64::min);
                let turns = turns_at(&lines, (x, y));
                // Always the same way around, and the chords are within `FLATNESS` of the arcs.
                assert!(turns >= 0 && (turns > 0 || least > half - 0.026) && (turns == 0 || least < half + 1e-3), "{d} {half}: {turns}, {least} at {x}, {y}");
            }
        }
    }

    #[test]
    fn caps_and_joins() {
        let turns = |d: &str, cap: LineCap, join: LineJoin, at: Point| turns_at(&stroke_of(d, 8.0, cap, join), at) > 0;
        let line = "M10 20H30";
        assert_eq!([Butt, LineCap::Round, Square].map(|cap| [31.0, 33.9].map(|x| turns(line, cap, Miter, (x, 20.1)))), [[false; 2], [true; 2], [true; 2]]);
        assert_eq!([LineCap::Round, Square].map(|cap| turns(line, cap, Miter, (6.5, 16.5))), [false, true]);
        let corner = "M10 30V10H30";
        assert_eq!([Miter, LineJoin::Round, Bevel].map(|join| [6.1, 7.5, 9.0].map(|at| turns(corner, Butt, join, (at, at)))), [
            [true, true, true],
            [false, true, true],
            [false, false, true],
        ]);
        // The corner where it closes is as the others, but not one that only comes back to its start.
        assert_eq!(["M10 10H30V30H10Z", "M10 10H30V30H10V10"].map(|d| turns(d, Butt, Miter, (6.1, 6.1))), [true, false]);
        // Back again, only a round join goes on past the end.
        assert_eq!([Miter, LineJoin::Round, Bevel].map(|join| turns("M10 20H30H10", Butt, join, (31.0, 20.1))), [false, true, false]);
        // Corners in a curve are round, and those between two of them are not.
        assert!(turns("M10 20C40 20 40 20 10 20", Butt, Bevel, (36.0, 20.1)));
        assert!(!turns("M10 30C10 20 10 20 10 10C20 10 20 10 30 10", Butt, Bevel, (7.5, 7.5)));
    }

    /// Against what the definition covers: a line of the width that goes along the curve, upright to it.
    #[test]
    fn a_curve_covers_what_its_normal_sweeps() {
        let arc = |r: f32, end: &str| format!("M20 20a{r} {r} 0 {end}");
        let mut cases: Vec<(String, f32)> = Vec::new();
        for (r, width) in [(1.0, 24.0), (2.0, 30.0), (3.2, 9.0), (4.0, 14.0), (5.0, 11.0), (7.0, 14.0), (8.0, 14.0), (12.0, 10.0)] {
            for way in [0, 1] {
                let there = if way == 1 { r } else { -r };
                cases.push((arc(r, &format!("0 {way} {r} {there}")), width));
                cases.push((arc(r, &format!("1 {way} {} 0", 2.0 * r)), width));
                cases.push((arc(r, &format!("1 {way} {r} {}", -there)), width));
                cases.push((format!("{}a{r} {r} 0 0 {way} {} 0", arc(r, &format!("0 {way} {} 0", 2.0 * r)), -2.0 * r), width));
            }
        }
        // Tight ones, with a loop, a cusp and a bend the other way.
        for d in ["M12 28C12 8 28 8 28 28", "M12 26C36 8 4 8 28 26", "M10 26C32 10 8 10 30 26", "M14 26C22 6 18 34 26 14", "M20 20C20 24 24 24 24 20", "M18 28C18 14 22 14 22 28"] {
            cases.extend([3.0, 8.0, 16.0, 34.0].map(|width| (d.to_string(), width)));
        }
        for (d, width) in cases {
            let half = width as f64 / 2.0;
            let mut points: Vec<(Point, Point)> = Vec::new();
            let mut from = (0.0, 0.0);
            for seg in parse_path(&d) {
                let Seg::Cubic(a, b, end) = seg else {
                    let Seg::Move(p) = seg else { panic!("{d}") };
                    from = p;
                    continue;
                };
                for i in 0..=600 {
                    let (t, p) = (i as f64 / 600.0, [wide(from), wide(a), wide(b), wide(end)]);
                    let s = 1.0 - t;
                    let of = |by: [f64; 4]| (0..4).fold((0.0, 0.0), |sum, i| (sum.0 + p[i].0 * by[i], sum.1 + p[i].1 * by[i]));
                    let along = [-s * s, s * s - 2.0 * s * t, 2.0 * s * t - t * t, t * t];
                    points.push((of([s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t]), of(along)));
                }
                from = end;
                // The rest of a half circle is an arc without a length.
                points.retain(|(_, along)| along.0.abs() + along.1.abs() > 1e-4);
            }
            let covers = |x: f64, y: f64| {
                let mut before = f64::NAN;
                points.iter().any(|((px, py), along)| {
                    let (dx, dy) = (x - px, y - py);
                    let ahead = dx * along.0 + dy * along.1;
                    let passes = ahead * before <= 0.0 && dx * dx + dy * dy <= half * half;
                    before = ahead;
                    passes
                })
            };
            let lines = stroke_of(&d, width, Butt, Miter);
            for i in 0..40 * 40 {
                let (x, y) = ((i % 40) as f64 + 0.13, (i / 40) as f64 + 0.17);
                let turns = turns_at(&lines, (x, y));
                assert!(turns >= 0, "{d} {width}: {turns} at {x}, {y}");
                // Only where an edge is next to it may it differ.
                let want = covers(x, y);
                assert!((turns > 0) == want || [(0.12, 0.0), (-0.12, 0.0), (0.0, 0.12), (0.0, -0.12)].iter().any(|(a, b)| covers(x + a, y + b) != want),
                    "{d} {width}: {turns} at {x}, {y}");
            }
        }
    }

    #[test]
    fn the_ends_of_a_wide_curve_go_by_its_direction() {
        // It starts or ends upright, but the line next to there does not.
        for d in ["M20 20C20 24 24 30 30 30", "M30 30C24 30 20 24 20 20"] {
            let lines = stroke_of(d, 30.0, Butt, Miter);
            assert_eq!([19.99, 20.01].map(|y| turns_at(&lines, (6.0, y)) > 0), [false, true], "{d}");
        }
    }

    /// All as in Chrome.
    #[test]
    fn lines_without_a_length() {
        let bounds = |d: &str, cap: LineCap| {
            let lines = whole(&stroke_of(d, 8.0, cap, Miter));
            let of = |at: usize, more: fn(f32, f32) -> f32| lines.iter().map(|l| more(l[at], l[at + 2])).reduce(more);
            Some([of(0, f32::min)?, of(1, f32::min)?, of(0, f32::max)?, of(1, f32::max)?])
        };
        let dot = Some([6.0, 6.0, 14.0, 14.0]);
        for d in ["M10 10Z", "M10 10h0", "M10 10h0v0", "M10 10c0 0 0 0 0 0", "M10 10a5 5 0 0 1 0 0", "M10 10L10 10Z"] {
            assert_eq!([bounds(d, Square), bounds(d, Butt)], [dot, None], "{d}");
            let [left, top, right, bottom] = bounds(d, LineCap::Round).unwrap();
            assert!(left < 6.1 && right > 13.9 && top < 6.1 && bottom > 13.9, "{d}: {left} {top} {right} {bottom}");
        }
        for d in ["M10 10", "M10 10M20 20", ""] {
            assert_eq!(bounds(d, Square), None, "{d}");
        }
        // They do not turn the cap or the corner of what they are in.
        assert_eq!([bounds("M10 20h10v0", Square), bounds("M10 20v0h10", Square)], [Some([6.0, 16.0, 24.0, 24.0]); 2]);
        assert_eq!(bounds("M10 10ZM30 30h0", Square), Some([6.0, 6.0, 34.0, 34.0]));
        // After it closes, it goes on from its start.
        assert_eq!(bounds("M10 10h10zv15", Butt), Some([6.0, 6.0, 20.0, 25.0]));
        assert_eq!(bounds("M10 10h10zc0 5 0 10 0 15", Butt), Some([6.0, 6.0, 20.0, 25.0]));
    }

    #[test]
    fn a_path_that_closes_by_a_hair_has_its_corner() {
        // These come back to 2.9999998, and a line of that length goes anywhere.
        for (d, corners) in [("M3 2.87h5.73v9.5h-5.73z", [(2.0, 1.87), (9.73, 13.37)]), ("M3 3h9.5v5.73h-9.5v-5.73z", [(2.0, 2.0), (13.5, 9.73)])] {
            let lines = whole(&stroke_of(d, 2.0, Butt, Miter));
            let [(left, top), (right, bottom)] = corners;
            let least = |at: usize| lines.iter().map(|l| l[at].min(l[at + 2])).fold(f32::MAX, f32::min);
            let most = |at: usize| lines.iter().map(|l| l[at].max(l[at + 2])).fold(f32::MIN, f32::max);
            for (got, want) in [(least(0), left), (least(1), top), (most(0), right), (most(1), bottom)] {
                assert!((got - want).abs() < 1e-3, "{d}: {got}, not {want}");
            }
            let want = polygon(&[(left as f64, top as f64), (right as f64, top as f64), (right as f64, bottom as f64), (left as f64, bottom as f64)]);
            let corner = |lines: &[[f32; 4]]| page(lines)[top as usize * SIDE + left as usize];
            assert!(corner(&lines).abs_diff(corner(&whole(&want))) <= 1, "{d}");
        }
    }

    #[test]
    fn what_covers_a_pixel_twice_counts_once() {
        let rect = |x0: f64, y0: f64, x1: f64, y1: f64| polygon(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]);
        for (pieces, what) in [
            ([rect(4.0, 4.0, 10.5, 20.0), rect(7.0, 4.0, 10.5, 20.0)], "a side in common"),
            ([rect(4.0, 4.0, 10.5, 20.0), rect(10.5, 4.0, 20.0, 20.0)], "side by side"),
            ([rect(4.0, 4.0, 10.5, 20.0), rect(4.0, 4.0, 10.5, 20.0)], "the same twice"),
            ([rect(4.0, 4.3, 20.0, 7.6), rect(8.2, 1.0, 12.7, 30.0)], "a cross"),
            ([rect(4.25, 4.25, 20.25, 20.25), rect(4.75, 4.75, 19.75, 19.75)], "a frame"),
            ([polygon(&[(4.0, 4.0), (30.0, 29.0), (4.0, 29.0)]), polygon(&[(30.0, 4.3), (30.0, 29.0), (4.0, 29.0)])], "slanted"),
            ([rect(4.0, 4.0, 10.5, 20.0), rect(10.5, 20.0, 20.0, 4.0)], "side by side, the other way around"),
        ] {
            assert_near(&pieces.concat(), 2.0, what);
        }
        // What is all around stays as it is.
        let lines = polygon(&[(4.0, 4.0), (30.0, 9.0), (12.0, 31.0)]);
        assert_eq!(page(&whole(&lines)), page(&summed(&lines)));
        assert_eq!((whole(&lines).len(), whole(&[lines.clone(), lines].concat()).len()), (3, 3));
    }

    #[test]
    fn random_contours_are_covered_by_their_area() {
        let mut random = Random(1);
        for round in 0..150 {
            let step = [1.0, 0.25, 1e-3][round % 3];
            let mut lines = Vec::new();
            for _ in 0..1 + round % 3 {
                let points: Vec<Point> = (0..3 + round % 7).map(|_| (random.next(50.0) - 5.0, random.next(50.0) - 5.0)).collect();
                lines.extend(polygon(&points.iter().map(|(x, y)| ((x / step).round() * step, (y / step).round() * step)).collect::<Vec<_>>()));
            }
            // Each line in a pixel is off by the half of a sampled row at most.
            assert_near(&lines, 8.0, &format!("{round}"));
            // Needles that lie on each other.
            let ends = [(random.next(40.0), random.next(40.0)), (random.next(40.0), random.next(40.0))];
            let points: Vec<Point> = (0..9).map(|i| (ends[i % 2].0 + random.next(step), ends[i % 2].1 + random.next(step))).collect();
            assert_near(&polygon(&points), 8.0, &format!("{round}, needles"));
        }
    }

    #[test]
    fn icons_are_covered_by_their_area() {
        for d in ["M4 12h16M13 5l7 7-7 7", "M18 6L6 18M6 6l12 12", "M20 6.5L9.5 17l-5.5-5", "M12 20.5C5 15 2.5 11.5 2.5 8a5 5 0 0 1 9.5-2 5 5 0 0 1 9.5 2c0 3.5-2.5 7-9.5 12.5z"] {
            for (scale, width) in [(1.0, 2.0), (0.6667, 2.0), (1.55, 1.5), (0.3, 1.0), (1.0, 9.0)] {
                let mut lines = outline(&parse_path(d), &Stroke { width, cap: LineCap::Round, join: LineJoin::Round, miter_limit: 4.0 }, scale, &mut Budget::new());
                lines.iter_mut().flatten().for_each(|v| *v *= scale);
                assert_near(&lines, 4.0, &format!("{d} {scale} {width}"));
            }
        }
    }

    #[test]
    fn only_the_rows_that_show_are_there() {
        let lines = stroke_of("M10-1e9V1e9M20 5V9", 4.0, Butt, Miter);
        let got = whole(&lines);
        assert_eq!(got.len(), 4);
        assert!(got.iter().all(|l| l[1].min(l[3]) >= 0.0 && l[1].max(l[3]) <= 40.0), "{got:?}");
        assert_eq!(merged(&lines, false, (50.0, 60.0), &mut Budget::new()).len(), 2);
    }

    #[test]
    fn a_page_has_only_so_many_steps() {
        let lines = polygon(&[(4.0, 4.0), (30.0, 9.0), (12.0, 31.0)]);
        let twice = [lines.clone(), lines].concat();
        let mut left = Budget::new();
        assert_eq!(merged(&twice, false, ROWS, &mut left).len(), 3);
        assert!(!left.take_steps(MAX_STEPS));
        // Then the pieces are as they came, for all that follows.
        assert_eq!(merged(&twice, false, ROWS, &mut left), summed(&twice));
        assert_eq!(merged(&twice, false, ROWS, &mut left).len(), 6);
        // How many it takes, by those with which it is not as it came. What is there twice makes the difference.
        let steps_of = |lines: Vec<[f64; 4]>| {
            let twice = [lines.clone(), lines].concat();
            let summed = summed(&twice);
            let (mut less, mut enough) = (0, MAX_STEPS);
            while enough - less > 1 {
                let middle = (less + enough) / 2;
                if merged(&twice, false, ROWS, &mut with_steps(middle)) == summed { less = middle } else { enough = middle }
            }
            assert_eq!(merged(&twice, false, ROWS, &mut with_steps(enough)), whole(&twice));
            enough
        };
        let needle = |from: Point, to: Point| polygon(&[from, (from.0 + 1e-4, from.1), (to.0 + 1e-4, to.1), to]);
        // 50 that start one after the other: the 200 lines are looked at and sorted from each of 50 rows on.
        let side_by_side = steps_of((0..50).flat_map(|i| needle((i as f64 / 2.0, i as f64 / 5.0), (i as f64 / 2.0, 30.0))).collect());
        assert!((36_000..40_000).contains(&side_by_side), "{side_by_side}");
        // 50 through one point: half of 200 by 200 crossings.
        let through_a_point = steps_of((0..50).flat_map(|i| needle((i as f64 / 2.0, 0.0), (25.0 - i as f64 / 2.0, 30.0))).collect());
        assert!((20_000..40_000).contains(&through_a_point), "{through_a_point}");
        // 20 that cross at places of their own, after each of which the 80 are sorted again.
        let apart = steps_of((0..20).flat_map(|i| needle((i as f64, 0.0), (39.0 - (i * i) as f64 / 10.0, 30.0))).collect());
        assert!(apart > 20_000, "{apart}");
    }

    fn with_steps(steps: usize) -> Budget<'static> {
        let mut left = Budget::new();
        assert!(left.take_steps(MAX_STEPS - steps));
        left
    }

    #[test]
    fn a_page_has_only_so_many_lines() {
        let of = |d: &str| outline(&parse_path(d), &Stroke { width: 1.0, cap: Butt, join: Miter, miter_limit: 4.0 }, 1.0, &mut Budget::new()).len();
        assert_eq!(of("M0 0H9"), 4);
        assert!((400_000..1 << 20).contains(&of(&format!("M0 0{}", "l1 1 1-1".repeat(50_000)))));
        assert_eq!(of(&format!("M0 0{}", "l1 1 1-1".repeat(150_000))), 0);
        // Half a circle has 64 lines at the most.
        let dot = |width: f32| stroke_of("M0 0h0", width, LineCap::Round, Miter).len();
        assert_eq!([1e4, 1e38].map(dot), [128; 2]);
        assert!((8..24).contains(&dot(2.0)), "{}", dot(2.0));
    }

    #[test]
    fn crossings_that_do_not_fit_leave_lines_for_the_next_shape() {
        let star = polygon(&[(20.0, 2.0), (31.0, 36.0), (2.0, 15.0), (38.0, 15.0), (9.0, 36.0)]);
        let mut left = Budget::new();
        let more = merged(&star, true, ROWS, &mut left).len() - star.len();
        assert_eq!(left.lines, MAX_LINES - more);
        left.lines = more - 1;
        assert_eq!(merged(&star, true, ROWS, &mut left), summed(&star));
        assert_eq!(left.lines, more - 1);
        left.lines = more;
        assert_eq!(merged(&star, true, ROWS, &mut left).len(), star.len() + more);
    }

    #[test]
    fn numbers_of_any_size() {
        for width in [1e-45, 1e-3, 1.0, 1e9, 1e38, 3e38] {
            for d in ["M10 10H30", "M10 10L30 30 10 10.0001 30 30", "M1e38-1e38L3e38 3e38", "M10 10C1e38 0 0-1e38 30 30Z", "M1e-45 0h1e-45Z", "M10 10a3e38 1e-45 0 0 1 9 9"] {
                for (cap, join) in [(LineCap::Round, LineJoin::Round), (Square, Miter)] {
                    for (scale, miter_limit) in [(1.0, 4.0), (0.0, 1e38), (1e30, 0.0), (1e-30, 1e38)] {
                        let mut left = Budget::new();
                        let lines = outline(&parse_path(d), &Stroke { width, cap, join, miter_limit }, scale, &mut left);
                        // Who calls it leaves out what is too large, as an arc can be.
                        if lines.iter().flatten().all(|v| (*v as f32).is_finite()) {
                            merged(&lines, false, ROWS, &mut left);
                            merged(&lines, false, (-1e9, 1e9), &mut left);
                        }
                    }
                }
            }
        }
        // As wide as everything.
        assert_eq!(page(&whole(&stroke_of("M10 10H30", 1e38, Butt, Miter)))[5 * SIDE..][8..12], [0, 0, 255, 255]);
    }
}
