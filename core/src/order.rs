//! Customers, what they want and what they think of the result.

use crate::paint::{difference, Coat, Hue, Layer};
use crate::rng::Rng;
use crate::save::Save;
use crate::vase::{Vase, RINGS};

pub const PEOPLE: usize = 10;
pub const STORIES: usize = 20;
/// Stories which belong to one time of the year.
pub const SEASONAL: usize = 2;
pub const MAX_ORDERS: usize = 3;
/// Seconds between customers.
pub const PAUSE: f32 = 150.0;

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Stage { Shape, Bake, Paint, /// Gold goes into the cracks.
    Mend }

impl From<u8> for Stage {
    fn from(v: u8) -> Stage {
        match v { 0 => Stage::Shape, 1 => Stage::Bake, 3 => Stage::Mend, _ => Stage::Paint }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Order { pub who: u8, pub story: u8, pub pay: u32, pub vase: Vase, /// The day whose vase it is, for all players the same, or 0.
    pub day: u32 }

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Score {
    /// 0 to 1 each.
    pub shape: f32,
    pub parts: f32,
    pub color: f32,
    pub pattern: f32,
    pub total: f32,
}

impl Score {
    pub fn stars(&self) -> u32 {
        let n = match self.total { t if t >= 0.88 => 5, t if t >= 0.76 => 4, t if t >= 0.62 => 3, t if t >= 0.45 => 2, _ => 1 };
        // A masterpiece lacks nothing the customer asked for.
        let least = self.shape.min(self.parts).min(self.color).min(self.pattern);
        if least < 0.5 { n.min(4) } else { n }
    }
}

impl Order {
    /// How hard the wishes are grows with the number of finished orders.
    pub fn random(rng: &mut Rng, s: &Save) -> Order {
        let level = match s.done { 0 => 0, 1..=2 => 1, 3..=5 => 2, 6..=11 => 3, _ => 4 };
        let mut vase = Vase::random(rng, &s.parts, &s.carves, level);
        // Often in the colours of the time of the year.
        let fitting: Vec<u8> = s.pigments.iter().copied().filter(|p| SEASON_HUES[s.today as usize % 4].contains(p)).collect();
        let pigments = if fitting.len() > 1 && rng.chance(0.5) { &fitting } else { &s.pigments };
        vase.coat = Coat::random(rng, pigments, &s.patterns, &s.finishes, &s.tattoos, level);
        if level > 0 && s.clays.len() > 1 && rng.chance(0.4) { let clay = rng.pick(&s.clays); bare(&mut vase, clay, &s.pigments); }
        // Nobody asks twice in a row for the same reason.
        let mut story = rng.below(STORIES) as u8;
        while s.orders.iter().any(|o| o.who == story % PEOPLE as u8) { story = (story + 1) % STORIES as u8; }
        // Some come only because of the snow, the harvest or the first flowers.
        if rng.chance(0.35) {
            let k = (STORIES + s.today as usize % 4 * SEASONAL + rng.below(SEASONAL)) as u8;
            if !s.orders.iter().any(|o| o.who == k % PEOPLE as u8) { story = k; }
        }
        // Every story belongs to one person.
        let who = story % PEOPLE as u8;
        let pay = (45.0 + vase.effort() * 42.0 + level as f32 * 8.0) as u32 / 5 * 5;
        Order { who, story, pay, vase, day: 0 }
    }

    /// The vase which all players make on one day. Whatever it needs is lent.
    pub fn daily(day: u32) -> Order {
        let all = |n: usize| (0..n as u8).collect::<Vec<u8>>();
        let s = Save {
            done: 9, pigments: all(crate::paint::PIGMENTS.len()), patterns: all(crate::paint::PATTERNS), finishes: all(crate::paint::FINISHES), tattoos: all(crate::tattoo::COUNT),
            carves: all(crate::paint::RELIEFS), parts: crate::vase::PARTS.map(all), clays: all(crate::paint::CLAYS), today: crate::nature::season(u64::from(day) * 86_400), ..Save::default()
        };
        let mut rng = Rng::new(u64::from(day) * 7919 + 13);
        let mut o = Order::random(&mut rng, &s);
        o.pay = o.pay * 3 / 2;
        o.day = day;
        o
    }

    /// Whether a paw in the clay delights this customer.
    pub fn loves_cats(&self) -> bool {
        matches!(self.who, 0 | 2 | 5 | 6 | 9)
    }
}

/// Leaves the clay to be seen between the patterns.
fn bare(v: &mut Vase, clay: u8, pigments: &[u8]) {
    v.clay = clay;
    (v.coat.base, v.coat.fade, v.coat.finish) = (None, None, 1);
    let wall = crate::paint::clay_rgb(clay);
    let far = |h: Hue| difference(h.rgb(), wall);
    // What could hardly be seen on this clay gets the colour which can be seen best.
    let best = Hue::new(pigments.iter().copied().max_by(|a, b| far(Hue::new(*a)).total_cmp(&far(Hue::new(*b)))).unwrap_or(0));
    for l in &mut v.coat.layers {
        let (Layer::Band { hue, .. } | Layer::Stroke { hue, .. } | Layer::Zone { hue, .. } | Layer::Tattoo { hue, .. }) = l;
        if far(*hue) < 0.22 { *hue = best; }
    }
}

/// Pigments people like in spring, summer, autumn and winter.
const SEASON_HUES: [&[u8]; 4] = [&[7, 8, 12, 14, 18, 26, 0], &[2, 3, 10, 16, 17, 20, 21], &[2, 3, 9, 10, 13, 22, 24], &[0, 1, 5, 6, 16, 19, 23, 27]];

/// Judges like a friend: what is nearly right is right, and the rest falls off gently.
pub fn kind(raw: f32) -> f32 {
    (raw.clamp(0.0, 1.0) / 0.9).min(1.0).powf(0.85)
}

/// How alike two shapes are, 0 to 1.
pub fn shape_match(a: &Vase, b: &Vase) -> f32 {
    let mean = b.r.iter().sum::<f32>() / RINGS as f32;
    let off = (0..RINGS).map(|i| (a.r[i] - b.r[i]).abs()).sum::<f32>() / RINGS as f32 / mean;
    let tall = (a.height - b.height).abs() / b.height;
    let mut s = 1.0 - (off - 0.02).max(0.0) * 2.1 - (tall - 0.02).max(0.0) * 1.1;
    let facet = |v: &Vase| if v.sides < 3 { 0.0 } else { v.facet };
    let (fa, fb) = (facet(a), facet(b));
    if fa != 0.0 || fb != 0.0 {
        s -= (fa - fb).abs().min(1.0) * 0.14;
        if fa * fb > 0.0 { s -= (a.sides as f32 - b.sides as f32).abs().min(4.0) * 0.02 + (a.twist - b.twist).abs().min(0.5) * 0.2; }
    }
    // Dents count against a smooth wish.
    if b.dents.is_empty() && !a.dents.is_empty() {
        s -= (a.dents.iter().map(|d| d.abs()).sum::<f32>() / a.dents.len() as f32 / mean * 1.5).min(0.2);
    }
    // Far away it never ends at nothing, so that every step in the right direction can be seen.
    if s < 0.4 { s = 0.4 * ((s - 0.4) / 0.4).exp(); }
    s.min(1.0)
}

/// One thing a customer asks for besides the shape and the plain colours.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Need { /// Which of handles, band, foot and rim, and its kind.
    Part(usize, u8), Carve(u8), Band(u8), Tattoo(u8), Clay(u8) }

/// From here on a wish counts as fulfilled.
pub const DONE: f32 = 0.82;

fn hue(a: Option<Hue>, b: Option<Hue>) -> f32 {
    match (a, b) {
        (Some(a), Some(b)) => (1.0 - (a.distance(b) - 0.03).max(0.0) * 2.4).clamp(0.0, 1.0),
        (None, None) => 1.0,
        _ => 0.0,
    }
}

/// Added parts and reliefs, how well each wish is met, 0 to 1.
pub fn part_needs(made: &Vase, want: &Vase) -> Vec<(Need, f32)> {
    let parts = (0..4).filter(|k| want.parts[*k] != 0).map(|k| {
        let (a, b) = (made.parts[k], want.parts[k]);
        (Need::Part(k, b), if a == b { if k == 1 { 1.0 - ((made.band_at - want.band_at).abs() - 0.04).clamp(0.0, 0.5) } else { 1.0 } } else if a != 0 { 0.4 } else { 0.0 })
    });
    let carves = want.carve.iter().map(|c| (Need::Carve(c.kind), made.carve.iter().map(|m| {
        (if m.kind == c.kind { 0.55 } else { 0.2 }) + 0.25 * (1.0 - ((m.at - c.at).abs() - 0.04).max(0.0) * 3.5).max(0.0) + 0.1 * (1.0 - ((m.width - c.width).abs() - 0.04).max(0.0) * 4.0).max(0.0) + if m.depth * c.depth > 0.0 { 0.1 } else { 0.0 }
    }).fold(0.0, f32::max)));
    // Red clay is what everybody begins with, only another one is asked for.
    let clay = (want.clay != 0).then(|| (Need::Clay(want.clay), if made.clay == want.clay { 1.0 } else { 0.0 }));
    clay.into_iter().chain(parts).chain(carves).collect()
}

/// How well one pattern or tattoo stands for a wished one.
fn alike(l: &Layer, m: &Layer) -> f32 {
    // Kind, place, size and number.
    let (same, off, size, more) = match (l, m) {
        (Layer::Band { pattern: p, at, width, count, .. }, Layer::Band { pattern: q, at: t, width: w, count: c, .. }) => (p == q, (at - t).abs(), (width - w).abs(), (*count as f32 - *c as f32).abs() / 24.0),
        // Where around the vase it is does not matter, it can be turned.
        (Layer::Tattoo { kind: p, at, size, times, .. }, Layer::Tattoo { kind: q, at: t, size: w, times: c, .. }) => (p == q, (at[1] - t[1]).abs(), (size - w).abs() * 0.5, (*times as f32 - *c as f32).abs() / 4.0),
        _ => return 0.0,
    };
    let place = (1.0 - (off - 0.03).max(0.0) * 3.5).max(0.0);
    let size = (1.0 - (size - 0.02).max(0.0) * 5.0).max(0.0) * (1.0 - more.min(1.0));
    let rest = 0.25 * hue(Some(l.hue()), Some(m.hue())) + 0.25 * place + 0.1 * size;
    if same { 0.4 + rest } else { rest * 0.6 }
}

/// Patterns and tattoos, how well each wish is met, and how many nobody asked for.
/// Of all ways to pair them the best one counts, or a pattern in its right place
/// could be taken for another wish and cost points.
pub fn pattern_needs(made: &Coat, want: &Coat) -> (Vec<(Need, f32)>, usize) {
    let is = |l: &&Layer| matches!(l, Layer::Band { .. } | Layer::Tattoo { .. });
    let wish: Vec<&Layer> = want.layers.iter().filter(is).take(8).collect();
    let mine: Vec<&Layer> = made.layers.iter().filter(is).collect();
    let n = wish.len();
    // For every set of wishes already served: the points, and what each got.
    let mut best: Vec<Option<(f32, [f32; 8])>> = vec![None; 1 << n];
    best[0] = Some((0.0, [0.0; 8]));
    for m in &mine {
        let like: Vec<f32> = wish.iter().map(|l| alike(l, m)).collect();
        for set in (0..1usize << n).rev() {
            let Some((sum, got)) = best[set] else { continue };
            for (k, s) in like.iter().enumerate().filter(|(k, _)| set >> k & 1 == 0) {
                let to = set | 1 << k;
                if best[to].is_none_or(|b| sum + s > b.0) {
                    let mut got = got;
                    got[k] = *s;
                    best[to] = Some((sum + s, got));
                }
            }
        }
    }
    let got = best.iter().flatten().max_by(|a, b| a.0.total_cmp(&b.0)).map_or([0.0; 8], |b| b.1);
    let name = |l: &Layer| match l { Layer::Tattoo { kind, .. } => Need::Tattoo(*kind), Layer::Band { pattern, .. } => Need::Band(*pattern), _ => Need::Band(0) };
    (wish.iter().zip(got).map(|(l, s)| (name(l), s)).collect(), mine.len().saturating_sub(n))
}

pub fn judge(made: &Vase, want: &Vase) -> Score {
    let shape = shape_match(made, want);
    let mean = |n: &[(Need, f32)], more: usize| if n.is_empty() && more == 0 { 1.0 } else { n.iter().map(|n| n.1).sum::<f32>() / (n.len() + more) as f32 };
    // Handles and the like which nobody wanted count as a wish not met.
    let parts = mean(&part_needs(made, want), (0..4).filter(|k| made.parts[*k] != 0 && want.parts[*k] == 0).count());
    let (a, b) = (&made.coat, &want.coat);
    // Compares the plain colours from the foot to the rim.
    let same = (0..24).map(|i| {
        let v = (i as f32 + 0.5) / 24.0;
        match (a.tone(v), b.tone(v)) { (Some(p), Some(q)) => (1.0 - (difference(p, q) - 0.04).max(0.0) * 2.4).clamp(0.0, 1.0), (None, None) => if made.clay == want.clay { 1.0 } else { 0.45 }, _ => 0.0 }
    }).sum::<f32>() / 24.0;
    let mut color = same * 0.7 + if a.finish == b.finish { 0.15 } else { 0.0 };
    color += 0.15 * if want.parts.iter().any(|p| *p > 0) { hue(a.accent.or(a.base), b.accent.or(b.base)) } else { 1.0 };
    let (needs, more) = pattern_needs(a, b);
    let pattern = if needs.is_empty() { 1.0 } else { (mean(&needs, 0) - more as f32 * 0.08).max(0.0) };
    // Another clay than the wished one cannot be hidden by the rest.
    let clay = if want.clay != 0 && made.clay != want.clay { 0.2 } else { 0.0 };
    let total = kind(shape * 0.40 + parts * 0.15 + color * 0.25 + pattern * 0.20 - clay);
    Score { shape: kind(shape), parts: kind(parts), color: kind(color), pattern: kind(pattern), total }
}

/// The sale of a vase nobody ordered.
pub struct Auction {
    pub price: u32,
    /// Who offered last.
    pub who: usize,
    pub bids: u32,
    /// Everything offered so far.
    pub log: Vec<(usize, u32)>,
    pub worth: f32,
    /// Seconds without an offer.
    pub quiet: f32,
    next: f32,
    pub over: bool,
    rng: Rng,
}

impl Auction {
    pub fn new(v: &Vase, rng: &mut Rng) -> Auction {
        let worth = (18.0 + v.effort() * 44.0) * rng.range(0.85, 1.3);
        Auction { price: (worth * 0.3) as u32 / 5 * 5 + 5, who: 0, bids: 0, log: Vec::new(), worth, quiet: 0.0, next: 2.6, over: false, rng: Rng::new(rng.roll() as u64) }
    }
    /// True when somebody offered more.
    pub fn tick(&mut self, dt: f32) -> bool {
        if self.over { return false }
        self.quiet += dt;
        self.next -= dt;
        if self.next > 0.0 {
            self.over = self.quiet > 5.5;
            return false;
        }
        let step = [5, 5, 10, 15][self.rng.below(4)] * if self.worth > 120.0 { 2 } else { 1 };
        // The closer to what it is worth, the longer they think.
        let k = self.price as f32 / self.worth;
        if (self.price + step) as f32 > self.worth {
            self.next = 99.0;
            return false;
        }
        self.next = self.rng.range(0.5, 1.2) + k * k * self.rng.range(0.4, 2.2);
        self.price += step;
        self.who = (self.who + 1 + self.rng.below(PEOPLE - 1)) % PEOPLE;
        self.bids += 1;
        self.log.push((self.who, self.price));
        self.quiet = 0.0;
        true
    }
}

/// What things cost.
pub mod price {
    pub fn pigment(i: u8) -> u32 { 30 + (i as u32).saturating_sub(4) * 6 }
    pub fn pattern(i: u8) -> u32 { 40 + (i as u32).saturating_sub(2) * 9 }
    pub fn tattoo(i: u8) -> u32 { 35 + (i as u32).saturating_sub(5) * 8 }
    pub fn relief(i: u8) -> u32 { 50 + (i as u32).saturating_sub(3) * 12 }
    pub fn finish(i: u8) -> u32 { [0, 0, 60, 90, 110, 160, 240][i as usize % 7] }
    pub fn clay(i: u8) -> u32 { [0, 120, 150, 220][i as usize % 4] }
    pub fn part(kind: usize, i: u8) -> u32 { 45 + kind as u32 * 5 + i as u32 * 16 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn customers_ask_only_for_what_is_owned() {
        let mut rng = Rng::new(3);
        for n in 0..600 {
            let mut s = Save { done: n / 20, ..Save::default() };
            if n % 3 == 0 { s.pigments = vec![1, 7, 20]; s.patterns = vec![4]; s.finishes = vec![5]; s.tattoos = vec![9]; s.carves = vec![11]; s.parts = [vec![0, 3], vec![0, 2], vec![0], vec![0, 1]]; }
            let v = Order::random(&mut rng, &s).vase;
            let c = &v.coat;
            for h in [c.base, c.fade, c.accent].into_iter().flatten() { assert!(s.pigments.contains(&h.id)); }
            for l in &c.layers {
                assert!(s.pigments.contains(&l.hue().id));
                match l { Layer::Band { pattern, .. } => assert!(s.patterns.contains(pattern)), Layer::Tattoo { kind, .. } => assert!(s.tattoos.contains(kind)), _ => {} }
            }
            for c in &v.carve { assert!(s.carves.contains(&c.kind)); }
            assert!(s.finishes.contains(&c.finish));
            for k in 0..4 { assert!(s.parts[k].contains(&v.parts[k])); }
            assert!(s.clays.contains(&v.clay));
        }
    }

    #[test]
    fn everybody_gets_the_same_vase_of_the_day() {
        for day in 20_000..20_200 {
            let o = Order::daily(day);
            assert!(o == Order::daily(day) && o.vase != Order::daily(day + 1).vase && o.day == day);
            assert_eq!(judge(&o.vase, &o.vase).stars(), 5);
        }
    }

    #[test]
    fn other_clay_is_asked_for_and_judged() {
        let mut rng = Rng::new(11);
        let s = Save { done: 9, clays: vec![0, 1, 2, 3], ..Save::default() };
        let mut seen = [0; 4];
        for _ in 0..400 {
            let v = Order::random(&mut rng, &s).vase;
            seen[v.clay as usize] += 1;
            if v.clay == 0 { continue }
            assert!(v.coat.base.is_none());
            let mut wrong = v.clone();
            wrong.clay = 0;
            assert!(judge(&v, &v).total == 1.0 && judge(&wrong, &v).total < 0.93 && judge(&wrong, &v).stars() < 5);
        }
        assert!(seen.iter().all(|n| *n > 15), "{seen:?}");
    }

    #[test]
    fn a_copy_is_worth_five_stars_and_a_lump_is_not() {
        let mut rng = Rng::new(4);
        for _ in 0..100 {
            let o = Order::random(&mut rng, &Save { done: 9, ..Save::default() });
            assert_eq!(judge(&o.vase, &o.vase).stars(), 5);
            assert!(judge(&Vase::lump(), &o.vase).stars() <= 3);
        }
    }

    /// A customer wants stripes on the stem and dots on the belly. Dots alone are worth
    /// the more the closer they are to their own place, not to that of the stripes.
    #[test]
    fn a_pattern_in_its_place_is_worth_the_most() {
        let band = |pattern, at| Layer::Band { pattern, hue: Hue::new(1), at, width: 0.1, count: 12 };
        let mut want = Vase::lump();
        for layers in [vec![band(1, 0.42), band(2, 0.62)], vec![band(2, 0.62), band(1, 0.42)]] {
            want.coat.layers = layers;
            let score = |l: Vec<Layer>| { let mut v = want.clone(); v.coat.layers = l; judge(&v, &want) };
            let mut last = 1.0;
            for i in 0..20 {
                let s = score(vec![band(2, 0.62 - 0.01 * i as f32)]).total;
                assert!(s <= last, "{i} {s} {last}");
                last = s;
            }
            assert!(score(vec![band(2, 0.62)]).total > score(vec![band(2, 0.42)]).total + 0.01);
            assert_eq!(score(vec![band(1, 0.42), band(2, 0.62)]).pattern, 1.0);
            assert!(pattern_needs(&{ let mut c = want.coat.clone(); c.layers = vec![band(2, 0.62)]; c }, &want.coat).0.iter().all(|n| (n.1 > DONE) == (n.0 == Need::Band(2))));
        }
    }

    #[test]
    fn a_masterpiece_lacks_nothing() {
        let mut want = Vase::lump();
        want.carve.push(crate::paint::Carve { kind: 2, at: 0.3, width: 0.3, count: 16, depth: 0.7 });
        assert_eq!(judge(&want, &want).stars(), 5);
        let s = judge(&Vase::lump(), &want);
        assert!(s.parts == 0.0 && s.stars() == 4);
    }

    #[test]
    fn small_slips_are_forgiven() {
        let mut rng = Rng::new(6);
        for _ in 0..200 {
            let o = Order::random(&mut rng, &Save { done: 9, ..Save::default() });
            let mut v = o.vase.clone();
            v.height *= rng.range(0.96, 1.04);
            for r in v.r.iter_mut() { *r *= rng.range(0.94, 1.06); }
            assert_eq!(judge(&v, &o.vase).total, 1.0);
        }
        // A larger mistake costs a little, never everything.
        assert!(kind(0.8) > 0.88 && kind(0.6) > 0.68 && kind(0.0) == 0.0);
        assert!((1..100).all(|i| kind(i as f32 / 100.0) >= kind((i - 1) as f32 / 100.0)));
    }

    #[test]
    fn every_step_closer_is_seen() {
        let mut rng = Rng::new(8);
        for _ in 0..200 {
            let o = Order::random(&mut rng, &Save { done: 9, ..Save::default() });
            let lump = Vase::lump();
            let mut last = 0.0;
            for i in 0..=8 {
                let t = i as f32 / 8.0;
                let mut v = lump.clone();
                v.height += (o.vase.height - v.height) * t;
                for (r, to) in v.r.iter_mut().zip(o.vase.r) { *r += (to - *r) * t; }
                let s = kind(shape_match(&v, &o.vase));
                assert!(s > last + 0.004 || s > 0.8, "{last} {s}");
                last = s;
            }
        }
    }

    #[test]
    fn every_auction_ends_with_a_price() {
        let mut rng = Rng::new(5);
        for _ in 0..100 {
            let v = Vase::random(&mut rng, &Save::default().parts, &[0, 1], 3);
            let mut a = Auction::new(&v, &mut rng);
            let mut t = 0.0;
            while !a.over { a.tick(0.05); t += 0.05; assert!(t < 120.0); }
            assert!(a.price >= 5 && a.price <= a.worth as u32 + 5 && t > 5.0);
        }
    }
}
