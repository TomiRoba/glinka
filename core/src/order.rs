//! Customers, what they want and what they think of the result.

use crate::paint::{Coat, Hue, Layer};
use crate::rng::Rng;
use crate::save::Save;
use crate::vase::{Vase, RINGS};

pub const PEOPLE: usize = 10;
pub const STORIES: usize = 20;
pub const MAX_ORDERS: usize = 3;
/// Seconds between customers.
pub const PAUSE: f32 = 150.0;

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Stage { Shape, Bake, Paint }

impl From<u8> for Stage {
    fn from(v: u8) -> Stage {
        match v { 0 => Stage::Shape, 1 => Stage::Bake, _ => Stage::Paint }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Order { pub who: u8, pub story: u8, pub pay: u32, pub vase: Vase }

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Score {
    /// 0 to 1 each.
    pub shape: f32,
    pub parts: f32,
    pub color: f32,
    pub pattern: f32,
    pub baking: f32,
    pub total: f32,
}

impl Score {
    pub fn stars(&self) -> u32 {
        match self.total { t if t >= 0.88 => 5, t if t >= 0.76 => 4, t if t >= 0.62 => 3, t if t >= 0.45 => 2, _ => 1 }
    }
}

impl Order {
    /// How hard the wishes are grows with the number of finished orders.
    pub fn random(rng: &mut Rng, s: &Save) -> Order {
        let level = match s.done { 0 => 0, 1..=2 => 1, 3..=5 => 2, 6..=11 => 3, _ => 4 };
        let mut vase = Vase::random(rng, &s.parts, level);
        vase.coat = Coat::random(rng, &s.pigments, &s.patterns, &s.finishes, level);
        // Nobody asks twice in a row for the same reason.
        let mut story = rng.below(STORIES) as u8;
        while s.orders.iter().any(|o| o.who == story % PEOPLE as u8) { story = (story + 1) % STORIES as u8; }
        // Every story belongs to one person.
        let who = story % PEOPLE as u8;
        let pay = (45.0 + vase.effort() * 42.0 + level as f32 * 8.0) as u32 / 5 * 5;
        Order { who, story, pay, vase }
    }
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
    s.clamp(0.0, 1.0)
}

pub fn bake_quality(toast: f32) -> f32 {
    let d = (toast - 1.0).abs();
    (1.0 - (d - 0.12).max(0.0) * 1.7).clamp(0.0, 1.0)
}

pub fn judge(made: &Vase, want: &Vase, toast: f32) -> Score {
    let shape = shape_match(made, want);
    let hue = |a: Option<Hue>, b: Option<Hue>| match (a, b) {
        (Some(a), Some(b)) => (1.0 - (a.distance(b) - 0.03).max(0.0) * 2.4).clamp(0.0, 1.0),
        (None, None) => 1.0,
        _ => 0.0,
    };
    let (mut parts, mut wishes) = (0.0, 0.0);
    for k in 0..4 {
        let (a, b) = (made.parts[k], want.parts[k]);
        if a != 0 || b != 0 {
            wishes += 1.0;
            parts += if a == b { if k == 1 { 1.0 - (made.band_at - want.band_at).abs().min(0.5) } else { 1.0 } } else if a != 0 && b != 0 { 0.4 } else { 0.0 };
        }
    }
    let parts = if wishes == 0.0 { 1.0 } else { parts / wishes };
    let (a, b) = (&made.coat, &want.coat);
    let mut color = hue(a.base, b.base) * 0.7 + if a.finish == b.finish { 0.15 } else { 0.0 };
    color += 0.15 * if want.parts.iter().any(|p| *p > 0) { hue(a.accent.or(a.base), b.accent.or(b.base)) } else { 1.0 };
    if a.fade.is_some() || b.fade.is_some() { color = color * 0.75 + 0.25 * hue(a.fade, b.fade); }
    // Each wished pattern looks for its best match.
    let mut free: Vec<&Layer> = a.layers.iter().filter(|l| matches!(l, Layer::Band { .. })).collect();
    let (mut pattern, mut n) = (0.0, 0.0);
    for l in &b.layers {
        let Layer::Band { pattern: p, hue: h, at, width, count } = l else { continue };
        n += 1.0;
        let like = |m: &Layer| {
            let Layer::Band { pattern: q, hue: i, at: t, width: w, count: c } = m else { return 0.0 };
            let place = (1.0 - ((at - t).abs() - 0.03).max(0.0) * 3.5).max(0.0);
            let size = (1.0 - ((width - w).abs() - 0.02).max(0.0) * 5.0).max(0.0) * (1.0 - ((*count as f32 - *c as f32).abs() / 24.0).min(1.0));
            (if p == q { 0.4 } else { 0.0 }) + 0.25 * hue(Some(*h), Some(*i)) + 0.25 * place + 0.1 * size
        };
        if let Some((k, s)) = free.iter().enumerate().map(|(k, m)| (k, like(m))).max_by(|a, b| a.1.total_cmp(&b.1)) {
            pattern += s;
            free.remove(k);
        }
    }
    let pattern = if n == 0.0 { 1.0 } else { (pattern / n - free.len() as f32 * 0.08).max(0.0) };
    let baking = bake_quality(toast);
    let total = shape * 0.36 + parts * 0.12 + color * 0.22 + pattern * 0.18 + baking * 0.12;
    Score { shape, parts, color, pattern, baking, total }
}

/// The sale of a vase nobody ordered.
pub struct Auction {
    pub price: u32,
    /// Who offered last.
    pub who: usize,
    pub bids: u32,
    pub worth: f32,
    /// Seconds without an offer.
    pub quiet: f32,
    next: f32,
    pub over: bool,
    rng: Rng,
}

impl Auction {
    pub fn new(v: &Vase, toast: f32, rng: &mut Rng) -> Auction {
        let worth = (18.0 + v.effort() * 44.0) * (0.45 + 0.55 * bake_quality(toast)) * rng.range(0.85, 1.3);
        Auction { price: (worth * 0.3) as u32 / 5 * 5 + 5, who: 0, bids: 0, worth, quiet: 0.0, next: 1.6, over: false, rng: Rng::new(rng.roll() as u64) }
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
        self.quiet = 0.0;
        true
    }
}

/// What things cost.
pub mod price {
    pub fn pigment(i: u8) -> u32 { 30 + (i as u32).saturating_sub(4) * 6 }
    pub fn pattern(i: u8) -> u32 { 40 + (i as u32).saturating_sub(2) * 9 }
    pub fn finish(i: u8) -> u32 { [0, 0, 60, 90, 110, 160, 240][i as usize % 7] }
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
            if n % 3 == 0 { s.pigments = vec![1, 7, 20]; s.patterns = vec![4]; s.finishes = vec![5]; s.parts = [vec![0, 3], vec![0, 2], vec![0], vec![0, 1]]; }
            let v = Order::random(&mut rng, &s).vase;
            let c = &v.coat;
            for h in [c.base, c.fade, c.accent].into_iter().flatten() { assert!(s.pigments.contains(&h.id)); }
            for l in &c.layers { if let Layer::Band { pattern, hue, .. } = l { assert!(s.patterns.contains(pattern) && s.pigments.contains(&hue.id)); } }
            assert!(s.finishes.contains(&c.finish));
            for k in 0..4 { assert!(s.parts[k].contains(&v.parts[k])); }
        }
    }

    #[test]
    fn a_copy_is_worth_five_stars_and_a_lump_is_not() {
        let mut rng = Rng::new(4);
        for _ in 0..100 {
            let o = Order::random(&mut rng, &Save { done: 9, ..Save::default() });
            assert_eq!(judge(&o.vase, &o.vase, 1.0).stars(), 5);
            assert!(judge(&Vase::lump(), &o.vase, 0.2).stars() <= 3);
        }
    }

    #[test]
    fn every_auction_ends_with_a_price() {
        let mut rng = Rng::new(5);
        for _ in 0..100 {
            let v = Vase::random(&mut rng, &Save::default().parts, 3);
            let mut a = Auction::new(&v, 1.0, &mut rng);
            let mut t = 0.0;
            while !a.over { a.tick(0.05); t += 0.05; assert!(t < 120.0); }
            assert!(a.price >= 5 && a.price <= a.worth as u32 + 5 && t > 5.0);
        }
    }
}
