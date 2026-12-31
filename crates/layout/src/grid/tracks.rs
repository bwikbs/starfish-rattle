// Ported from starfish-rs crates/layout/src/tracks.rs @ 8866dd1 (MIT, Copyright (c) 2026 bwikbs).
//! The sizes of the tracks of a grid (CSS Grid 1 §12), the same for columns and rows. All are whole 1/64 px, and
//! what is shared is cut to these as in Chrome: by the way the tracks are gone through, and by taking those as one
//! that are alike and between the same edges of items.

use starfish_style::{Breadth, TrackSize};

use crate::sizes::resolve_if_known;

/// `v` px in 1/64 px, no larger than what the sums of a grid can hold.
pub(super) fn units(v: f32) -> i64 {
    const MOST: f32 = 64e9;
    (v * 64.0 + 0.5).floor().clamp(-MOST, MOST) as i64
}

/// The space that there is for the tracks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Room {
    Definite(i64),
    /// As much as the items want, or as little as they can do with.
    MaxContent,
    MinContent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Fixed,
    Auto,
    MinContent,
    MaxContent,
    Flex,
}

const INFINITE: i64 = i64::MAX;

/// One or more tracks that are alike, with the sum of what they have.
#[derive(Debug, Clone)]
pub(super) struct Track {
    /// How many they are.
    pub count: i64,
    min: Kind,
    max: Kind,
    /// Its `fr`.
    flex: f32,
    /// The size.
    pub base: i64,
    limit: i64,
    /// The limit that it began with.
    fixed: i64,
    /// How far its items can raise the limit, for `fit-content()`.
    cap: i64,
    /// Its limit is from its items, and can still grow.
    growable: bool,
    /// One more than what items of the same span add to it, or 0 if none of them has to do with it.
    added: i64,
}

impl Track {
    /// A percentage of a `basis` that is not known is `auto`.
    pub(super) fn new(size: &TrackSize, count: u32, basis: Option<f32>) -> Track {
        let count = i64::from(count);
        let of = |b: Breadth| match b {
            Breadth::Length(l) => match resolve_if_known(l, basis) {
                Some(v) => (Kind::Fixed, units(v.max(0.0)) * count),
                None => (Kind::Auto, 0),
            },
            Breadth::Auto => (Kind::Auto, 0),
            Breadth::MinContent => (Kind::MinContent, 0),
            Breadth::MaxContent | Breadth::FitContent(_) => (Kind::MaxContent, 0),
            Breadth::Fr(_) => (Kind::Flex, 0),
        };
        let ((min, base), (max, limit)) = (of(size.min), of(size.max));
        let limit = if max == Kind::Fixed { limit.max(base) } else { INFINITE };
        let cap = if let Breadth::FitContent(l) = size.max { resolve_if_known(l, basis) } else { None };
        Track {
            count,
            min,
            max,
            flex: if let Breadth::Fr(fr) = size.max { fr * count as f32 } else { 0.0 },
            base,
            limit,
            fixed: limit,
            cap: cap.map_or(INFINITE, |v| units(v.max(0.0)) * count),
            growable: false,
            added: 0,
        }
    }

    /// What it has at most, as far as that is known.
    fn most(&self) -> i64 {
        if self.limit == INFINITE { self.base } else { self.limit }
    }

    /// How far its limit can still grow.
    fn growth(&self) -> i64 {
        if self.cap == INFINITE { INFINITE } else { (self.cap - self.most()).max(0) }
    }
}

/// `auto`, for what is not in a template.
pub(super) const AUTO: TrackSize = TrackSize { min: Breadth::Auto, max: Breadth::Auto };

/// What an item wants of its tracks. The sizes are those of its margin box.
#[derive(Debug, Clone, Copy)]
pub(super) struct Need {
    /// In the list of tracks, and how many they are.
    pub range: [usize; 2],
    pub span: u32,
    /// Its minimum. `None` is the automatic one, which depends on the tracks.
    pub least: Option<i64>,
    /// Its margins, borders and padding.
    pub outside: i64,
    /// How much of that is to share a baseline.
    pub shift: i64,
    /// The min-content and max-content sizes.
    pub min: i64,
    pub max: i64,
}

impl Need {
    fn range(&self) -> std::ops::Range<usize> {
        self.range[0]..self.range[1]
    }

    fn gaps(&self, gap: i64) -> i64 {
        gap * (i64::from(self.span) - 1)
    }

    /// The minimum over these `tracks` (§6.6).
    fn minimum(&self, tracks: &[Track], gap: i64) -> i64 {
        if let Some(least) = self.least {
            return least;
        }
        let flexes = self.span > 1 && tracks.iter().any(|t| t.max == Kind::Flex);
        if flexes {
            // As in Chrome.
            return self.outside - self.shift;
        }
        if tracks.iter().all(|t| t.min != Kind::Auto) {
            return self.outside;
        }
        if tracks.iter().any(|t| t.max != Kind::Fixed) {
            return self.min;
        }
        let room = tracks.iter().map(|t| t.fixed).sum::<i64>() + self.gaps(gap);
        self.min.min(room.max(self.outside))
    }
}

/// A track among those that share something.
struct Part {
    track: usize,
    count: i64,
    /// What it takes at most, and what it got.
    can: i64,
    got: i64,
}

impl Part {
    fn new(track: usize, t: &Track, can: i64) -> Part {
        Part { track, count: t.count, can, got: 0 }
    }
}

/// Give each of `parts` as much of `space` for a track, but no more than it can take. For that, those that take less
/// are before the others: in all, as in Chrome, and not for a track. What cannot be shared in whole units goes to the
/// last ones.
fn share(space: &mut i64, parts: &mut [Part]) {
    let mut count: i64 = parts.iter().map(|p| p.count).sum();
    for part in parts {
        // The most is 64e9 for each of a few items, times 10,000 tracks.
        let got = (space.saturating_mul(part.count) / count).min(part.can);
        part.got += got;
        *space -= got;
        count -= part.count;
    }
}

/// Find the `base` of the `tracks`, which hold the `items`. If it `stretches`, `auto` ones take what is left.
pub(super) fn size_tracks(tracks: &mut [Track], room: Room, gap: i64, items: &[Need], stretches: bool) {
    // Those over a flexible track are last, and the others go by their span (§12.5).
    let key = |i: &usize| {
        let flexes = tracks[items[*i].range()].iter().any(|t| t.max == Kind::Flex);
        if flexes { u32::MAX } else { items[*i].span }
    };
    let mut order: Vec<(u32, usize)> = (0..items.len()).map(|i| (key(&i), i)).collect();
    order.sort_unstable();
    for group in order.chunk_by(|a, b| a.0 == b.0) {
        let is_flexible = group[0].0 == u32::MAX;
        fit_bases(tracks, gap, items, group, is_flexible);
        if !is_flexible {
            fit_limits(tracks, gap, items, group);
        }
    }

    let gaps = gaps(tracks, gap);
    let left = |tracks: &[Track], room: i64| room - gaps - tracks.iter().map(|t| t.base).sum::<i64>();
    // §12.6
    tracks.iter_mut().for_each(|t| t.limit = t.most());
    match room {
        Room::Definite(room) => share_out(tracks, left(tracks, room), false, |t| t.limit > t.base),
        Room::MaxContent => tracks.iter_mut().for_each(|t| t.base = t.limit),
        Room::MinContent => {}
    }
    expand_flexible(tracks, room, gap, items);
    // §12.8
    if let Room::Definite(room) = room
        && stretches
    {
        share_out(tracks, left(tracks, room), true, |t| t.max == Kind::Auto);
    }
}

fn gaps(tracks: &[Track], gap: i64) -> i64 {
    gap * (tracks.iter().map(|t| t.count).sum::<i64>() - 1).max(0)
}

/// Add `space`, if there is some, to the tracks that take it, up to their limits or `past` them.
fn share_out(tracks: &mut [Track], mut space: i64, past: bool, takes: impl Fn(&Track) -> bool) {
    if space <= 0 {
        return;
    }
    let takes = tracks.iter().enumerate().filter(|(_, t)| takes(t));
    let mut parts: Vec<Part> = takes.map(|(track, t)| Part::new(track, t, t.limit - t.base)).collect();
    parts.sort_by_key(|p| p.can);
    share(&mut space, &mut parts);
    if past {
        parts.iter_mut().for_each(|p| p.can = INFINITE);
        share(&mut space, &mut parts);
    }
    for part in parts {
        tracks[part.track].base += part.got;
    }
}

/// Grow the bases for the items of a `group`, which have the same span, or go all over a flexible track (§12.5).
fn fit_bases(tracks: &mut [Track], gap: i64, items: &[Need], group: &[(u32, usize)], is_flexible: bool) {
    let kinds = [Kind::MaxContent, Kind::MinContent, Kind::Auto];
    let mut parts: Vec<Part> = Vec::new();
    // For the minimum, the min-content and the max-content size.
    for round in 0..3 {
        let mins = &kinds[..3 - round];
        for (_, i) in group {
            let item = &items[*i];
            let over = &mut tracks[item.range()];
            let takes = |t: &Track| mins.contains(&t.min) && (!is_flexible || t.max == Kind::Flex);
            let can = |t: &Track| if t.limit == INFINITE { INFINITE } else { t.limit - t.base };
            parts.clear();
            let taking = over.iter().enumerate().filter(|(_, t)| takes(t));
            parts.extend(taking.map(|(track, t)| Part::new(track, t, can(t))));
            if parts.is_empty() {
                continue;
            }
            let need = match round {
                0 => item.minimum(over, gap),
                1 => item.min,
                _ => item.max,
            };
            let mut space = need - item.gaps(gap) - over.iter().map(|t| t.base).sum::<i64>();
            if space <= 0 {
                continue;
            }
            if is_flexible {
                share_by_flex(space, &mut parts, over);
            } else {
                parts.sort_by_key(|p| p.can);
                share(&mut space, &mut parts);
                // Past the limits, first those whose maximum is that of the content.
                let is_content = |t: &Track| match t.max {
                    Kind::Auto | Kind::MaxContent => true,
                    Kind::MinContent => round < 2,
                    Kind::Fixed | Kind::Flex => false,
                };
                grow(&mut space, &mut parts, |_| INFINITE, |p| is_content(&over[p.track]));
            }
            plan(over, &parts);
        }
        settle(tracks, items, group, |t| {
            t.base += t.added - 1;
            t.limit = t.limit.max(t.base);
        });
    }
}

/// Share the rest of `space` among those that are `first`, and what these cannot take among all: if they take nothing,
/// in the order they are in, as in Chrome. None takes more than its `most`.
fn grow(space: &mut i64, parts: &mut [Part], most: impl Fn(&Part) -> i64, first: impl Fn(&Part) -> bool) {
    if parts.iter().any(|p| first(p) && most(p) > 0) {
        parts.iter_mut().for_each(|p| p.can = if first(p) { most(p) } else { 0 });
        parts.sort_by_key(|p| (p.can, p.track));
        share(space, parts);
        parts.iter_mut().for_each(|p| p.can = if first(p) { 0 } else { most(p) });
    } else {
        parts.iter_mut().for_each(|p| p.can = most(p));
    }
    parts.sort_by_key(|p| p.can);
    share(space, parts);
}

/// Share `space` by the factors of the tracks.
fn share_by_flex(mut space: i64, parts: &mut [Part], tracks: &[Track]) {
    let factor = |p: &Part| f64::from(tracks[p.track].flex);
    let mut sum: f64 = parts.iter().map(factor).sum();
    if sum == 0.0 {
        return share(&mut space, parts);
    }
    let last = parts.len() - 1;
    for (i, part) in parts.iter_mut().enumerate() {
        let flex = factor(part);
        part.got = if i == last || flex >= sum { space } else { (space as f64 * flex / sum) as i64 };
        space -= part.got;
        sum -= flex;
    }
}

/// The largest that an item adds to a track counts.
fn plan(tracks: &mut [Track], parts: &[Part]) {
    for part in parts {
        let t = &mut tracks[part.track];
        t.added = t.added.max(part.got + 1);
    }
}

/// Call `add` for each track to which something is `added`, and take that away.
fn settle(tracks: &mut [Track], items: &[Need], group: &[(u32, usize)], add: impl Fn(&mut Track)) {
    for (_, i) in group {
        for t in tracks[items[*i].range()].iter_mut().filter(|t| t.added > 0) {
            add(t);
            t.added = 0;
        }
    }
}

/// Grow the limits for the items of a `group`, none of which is over a flexible track.
fn fit_limits(tracks: &mut [Track], gap: i64, items: &[Need], group: &[(u32, usize)]) {
    let kinds = [Kind::Auto, Kind::MaxContent, Kind::MinContent];
    let mut parts: Vec<Part> = Vec::new();
    for is_min in [true, false] {
        let maxes = if is_min { &kinds[..] } else { &kinds[..2] };
        for (_, i) in group {
            let item = &items[*i];
            let over = &mut tracks[item.range()];
            parts.clear();
            let taking = over.iter().enumerate().filter(|(_, t)| maxes.contains(&t.max));
            parts.extend(taking.map(|(track, t)| Part::new(track, t, 0)));
            if parts.is_empty() {
                continue;
            }
            let need = if is_min { item.min } else { item.max };
            let mut space = (need - item.gaps(gap) - over.iter().map(Track::most).sum::<i64>()).max(0);
            let is_open = |p: &Part| over[p.track].limit == INFINITE || over[p.track].growable;
            grow(&mut space, &mut parts, |p| over[p.track].growth(), is_open);
            plan(over, &parts);
        }
        settle(tracks, items, group, |t| {
            t.growable = is_min && t.limit == INFINITE;
            t.limit = t.most() + t.added - 1;
        });
    }
    for (_, i) in group {
        tracks[items[*i].range()].iter_mut().for_each(|t| t.growable = false);
    }
}

/// §12.7
fn expand_flexible(tracks: &mut [Track], room: Room, gap: i64, items: &[Need]) {
    let gaps = gaps(tracks, gap);
    let fr = match room {
        Room::MinContent => return,
        Room::Definite(room) => fraction(tracks, room - gaps),
        Room::MaxContent => {
            let flexible = tracks.iter().filter(|t| t.max == Kind::Flex);
            let own = flexible.map(|t| t.base as f32 / t.flex.max(t.count as f32));
            let of_items = items.iter().map(|n| fraction(&tracks[n.range()], n.max - n.gaps(gap)));
            own.chain(of_items).fold(0.0, f32::max)
        }
    };
    // What a track is cut by goes to the next one.
    let mut rest = 0.0;
    for t in tracks.iter_mut().filter(|t| t.max == Kind::Flex) {
        let size = fr * t.flex + rest;
        let cut = size.min(64e9).floor();
        if cut as i64 >= t.base {
            t.base = cut as i64;
            rest = size.min(64e9) - cut;
        }
    }
}

/// How large an `fr` is with which `tracks` fill `room` (§12.7.1), 0 if none is flexible. Those that need more than
/// their share keep their base: sorted, as a round for each of them would be tracks times tracks.
fn fraction(tracks: &[Track], room: i64) -> f32 {
    let ratio = |t: &Track| t.base as f32 / t.flex;
    let (mut by, fixed): (Vec<&Track>, Vec<&Track>) = tracks.iter().partition(|t| t.flex > 0.0);
    let mut left = room - fixed.iter().map(|t| t.base).sum::<i64>();
    // Before they are sorted: what `f32` cuts hangs on the order.
    let mut sum: f32 = by.iter().map(|t| t.flex).sum();
    by.sort_by(|a, b| ratio(b).total_cmp(&ratio(a)));
    for t in by {
        let fr = left.max(0) as f32 / sum.max(1.0);
        // What `f32` cuts does not count.
        if fr * 1.000_001 >= ratio(t) {
            return fr;
        }
        left -= t.base;
        sum -= t.flex;
    }
    0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use starfish_style::Length;

    const MIN: Breadth = Breadth::MinContent;
    const MAX: Breadth = Breadth::MaxContent;

    fn px(v: f32) -> Breadth {
        Breadth::Length(Length::Px(v))
    }

    fn fr(v: f32) -> TrackSize {
        TrackSize { min: Breadth::Auto, max: Breadth::Fr(v) }
    }

    fn both(b: Breadth) -> TrackSize {
        TrackSize { min: b, max: b }
    }

    /// `items`: the first track, how many, and the min-content and max-content size, whose minimum is automatic.
    fn sizes(list: &[TrackSize], room: Room, gap: f32, items: &[(u32, u32, f32, f32)]) -> Vec<f32> {
        let basis = if let Room::Definite(v) = room { Some(v as f32 / 64.0) } else { None };
        let mut tracks: Vec<Track> = list.iter().map(|t| Track::new(t, 1, basis)).collect();
        let need = |(first, span, min, max): (u32, u32, f32, f32)| {
            let range = [first as usize, (first + span) as usize];
            Need { range, span, least: None, outside: 0, shift: 0, min: units(min), max: units(max) }
        };
        let items: Vec<Need> = items.iter().map(|i| need(*i)).collect();
        size_tracks(&mut tracks, room, units(gap), &items, true);
        tracks.iter().map(|t| t.base as f32 / 64.0).collect()
    }

    fn definite(v: f32) -> Room {
        Room::Definite(units(v))
    }

    #[test]
    fn flexible_tracks_hold_their_items() {
        let two = [fr(1.0), fr(1.0)];
        assert_eq!(sizes(&two, definite(210.0), 10.0, &[]), [100.0, 100.0]);
        // `1fr` is `minmax(auto, 1fr)`.
        let wide = [(0, 1, 150.0, 400.0)];
        assert_eq!(sizes(&two, definite(210.0), 10.0, &wide), [150.0, 50.0]);
        let zero = [TrackSize { min: px(0.0), max: Breadth::Fr(1.0) }, fr(1.0)];
        assert_eq!(sizes(&zero, definite(210.0), 10.0, &wide), [100.0, 100.0]);
        // Of no given size: an `fr` is what the neediest track asks for.
        assert_eq!(sizes(&[fr(1.0), fr(2.0)], Room::MaxContent, 10.0, &wide), [400.0, 800.0]);
    }

    #[test]
    fn content_tracks_grow_to_their_limits() {
        let items = [(0, 1, 20.0, 100.0), (1, 1, 30.0, 40.0)];
        let autos = [AUTO, AUTO];
        // Not enough for both: each grows as much until it has all it wants.
        assert_eq!(sizes(&autos, definite(110.0), 10.0, &items), [60.0, 40.0]);
        assert_eq!(sizes(&autos, Room::MinContent, 10.0, &items), [20.0, 30.0]);
        // Leftover space stretches them.
        assert_eq!(sizes(&autos, definite(170.0), 10.0, &items), [110.0, 50.0]);
        // An item over two tracks widens both, past a fixed one only the other.
        let over = [(0, 2, 110.0, 110.0)];
        assert_eq!(sizes(&autos, Room::MaxContent, 10.0, &over), [50.0, 50.0]);
        assert_eq!(sizes(&[both(px(30.0)), AUTO], Room::MaxContent, 10.0, &over), [30.0, 70.0]);
    }

    /// The least and the most of 100 and 160 over two tracks, as measured in Chrome with room for all.
    #[test]
    fn items_over_more_than_one_track() {
        let over = [(0, 2, 100.0, 160.0)];
        let to = |min: Breadth, max: Breadth| TrackSize { min, max };
        for (list, want) in [
            ([AUTO, AUTO], [80.0, 80.0]),
            ([both(MIN), both(MAX)], [50.0, 110.0]),
            ([to(px(10.0), px(30.0)), AUTO], [30.0, 130.0]),
            ([to(px(10.0), MAX), AUTO], [40.0, 120.0]),
            ([to(px(10.0), MAX), both(MAX)], [10.0, 150.0]),
        ] {
            assert_eq!(sizes(&list, Room::MaxContent, 0.0, &over), want, "{list:?}");
        }
        // Over an `fr` the automatic minimum is 0, and another one is shared by the factors.
        assert_eq!(sizes(&[AUTO, fr(1.0)], definite(300.0), 0.0, &[(0, 2, 400.0, 400.0)]), [0.0, 300.0]);
        let least = Need { range: [0, 2], span: 2, least: Some(units(400.0)), outside: 0, shift: 0, min: 0, max: 0 };
        let mut tracks = [fr(1.0), fr(3.0)].map(|t| Track::new(&t, 1, None));
        size_tracks(&mut tracks, definite(300.0), 0, &[least], true);
        assert_eq!(tracks.map(|t| t.base), [100 * 64, 300 * 64]);
        // The larger spans come later, whatever the order of the items.
        let mixed = [(0, 2, 100.0, 100.0), (0, 1, 40.0, 40.0), (1, 1, 10.0, 10.0)];
        assert_eq!(sizes(&[AUTO, AUTO], Room::MaxContent, 0.0, &mixed), [65.0, 35.0]);
    }

    /// In 1/64 px, as measured in Chrome.
    #[test]
    fn what_is_shared_is_whole() {
        let of = |list: &[TrackSize], room: f32| {
            sizes(list, definite(room), 0.0, &[]).iter().map(|v| v * 64.0).collect::<Vec<_>>()
        };
        // Each `fr` hands on what it is cut by, in `f32`; the others leave it to the last ones.
        assert_eq!(of(&[fr(1.0), fr(1.0), fr(1.0)], 100.0), [2133.0, 2133.0, 2133.0]);
        assert_eq!(of(&[fr(1.0), fr(2.0), fr(4.0)], 100.0), [914.0, 1828.0, 3658.0]);
        assert_eq!(of(&[AUTO; 3], 100.0), [2133.0, 2133.0, 2134.0]);
        let capped = TrackSize { min: px(0.0), max: px(50.0) };
        assert_eq!(of(&[capped; 3], 100.0), [2133.0, 2133.0, 2134.0]);
        // Factors under 1 in all leave the rest.
        assert_eq!(of(&[fr(0.25), fr(0.5)], 100.0), [1600.0, 3200.0]);
    }

    /// Tracks that are alike and between the same edges get one share, as in Chrome.
    #[test]
    fn tracks_that_are_alike_are_one() {
        let of = |counts: &[u32], size: &TrackSize| {
            let mut tracks: Vec<Track> = counts.iter().map(|n| Track::new(size, *n, None)).collect();
            size_tracks(&mut tracks, Room::Definite(5306), 0, &[], true);
            tracks.iter().map(|t| t.base).collect::<Vec<_>>()
        };
        assert_eq!(of(&[2, 2, 1, 1], &AUTO), [1768, 1769, 884, 885]);
        assert_eq!(of(&[1; 6], &AUTO), [884, 884, 884, 884, 885, 885]);
        assert_eq!(of(&[4, 2], &both(px(2.0))), [512, 256]);
        assert_eq!(of(&[4, 2], &fr(1.0)), [3537, 1768]);
    }

    /// Of 100,000 tracks each wants more than its share but the last ones, and a span of many takes its time once.
    #[test]
    fn many_tracks_take_no_time() {
        let n = 100_000u32;
        let start = std::time::Instant::now();
        let items: Vec<_> = (0..n).map(|i| (i, 1, (i * 7919 % 100_003) as f32, 1e5)).collect();
        sizes(&vec![fr(1.0); n as usize], definite(4e9), 0.0, &items);
        let items: Vec<_> = (0..n).map(|i| (i * 7919 % 9000, 1 + i % 10, (i % 977) as f32, 1e3)).collect();
        sizes(&vec![AUTO; 10_000], definite(1e6), 1.0, &items);
        let items: Vec<_> = (0..1000).map(|i| (i, 1000 - i, 1e4, 2e4)).collect();
        sizes(&vec![AUTO; 1000], definite(1e6), 1.0, &items);
        assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
    }

    #[test]
    fn huge_and_strange_sizes_end() {
        let inf = both(px(f32::INFINITY));
        let items = [(0, 3, f32::INFINITY, f32::NAN), (1, 1, 1e30, 1e38)];
        for room in [definite(f32::INFINITY), definite(-1e30), Room::MaxContent, Room::MinContent] {
            for list in [[inf, fr(1e9), fr(1e-30)], [AUTO, both(px(f32::NAN)), fr(0.0)], [fr(0.0); 3]] {
                assert_eq!(sizes(&list, room, 1e30, &items).len(), 3);
            }
        }
    }
}
