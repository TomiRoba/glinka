//! The clay: what a vase is and the mesh made from it.

use crate::paint::{Carve, Coat};
use crate::rng::Rng;
use glam::{vec3, Vec3};
use std::f32::consts::{PI, TAU};

pub const RINGS: usize = 80;
pub const SIDES: usize = 96;
pub const MIN_R: f32 = 0.022;
pub const MAX_R: f32 = 0.255;
pub const MIN_H: f32 = 0.2;
pub const MAX_H: f32 = 0.68;
const WALL: f32 = 0.011;

/// Kinds of added parts. The first of each is "none".
pub const HANDLES: usize = 7;
pub const BANDS: usize = 6;
pub const FEET: usize = 5;
pub const RIMS: usize = 5;
pub const PARTS: [usize; 4] = [HANDLES, BANDS, FEET, RIMS];

#[derive(Clone, PartialEq, Debug)]
pub struct Vase {
    /// Radius from the bottom to the top.
    pub r: [f32; RINGS],
    pub height: f32,
    /// Number of sides, below 3 is round.
    pub sides: u8,
    /// Above zero flat sides, below zero petals.
    pub facet: f32,
    /// Turns from the bottom to the top.
    pub twist: f32,
    /// Handles, relief band, foot, rim.
    pub parts: [u8; 4],
    /// How far each of them has grown while the vase comes into being, 1 is all of it. Never saved.
    pub born: [f32; 4],
    /// Height of the relief band and size of the handles, 0 to 1.
    pub band_at: f32,
    pub handle_size: f32,
    /// Dents made by hand, RINGS x SIDES, or empty.
    pub dents: Vec<f32>,
    /// Bands of relief.
    pub carve: Vec<Carve>,
    pub coat: Coat,
    /// Red, porcelain, black, with mica.
    pub clay: u8,
    /// Where it burst in the kiln.
    pub cracks: Vec<crate::kiln::Crack>,
    /// Where a cat touched it: around and up.
    pub paw: Option<[f32; 2]>,
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Vertex {
    pub p: [f32; 3],
    /// Normal and how open the place is to the light.
    pub n: [i8; 4],
    pub uv: [f32; 2],
}

/// The body, and the parts which get the accent colour.
#[derive(Default)]
pub struct Mesh {
    pub v: Vec<Vertex>,
    pub i: Vec<u16>,
    /// Indices from here on belong to added parts.
    pub parts: usize,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smooth curve through points at even distances.
fn curve(k: &[f32], t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0) * (k.len() - 1) as f32;
    let i = (x as usize).min(k.len() - 2);
    let f = x - i as f32;
    let g = |j: isize| k[(i as isize + j).clamp(0, k.len() as isize - 1) as usize];
    let (a, b, c, d) = (g(-1), g(0), g(1), g(2));
    0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (3.0 * b - a - 3.0 * c + d) * f * f * f)
}

/// Outlines to begin with: radii at even heights, and the height.
pub const FORMS: [&[f32]; 16] = [
    &[0.09, 0.17, 0.21, 0.17, 0.10, 0.07, 0.10],
    &[0.10, 0.13, 0.17, 0.20, 0.18, 0.09, 0.08],
    &[0.08, 0.10, 0.12, 0.14, 0.15, 0.16, 0.17],
    &[0.13, 0.20, 0.22, 0.18, 0.07, 0.05, 0.07],
    &[0.11, 0.13, 0.12, 0.10, 0.11, 0.14, 0.19],
    &[0.07, 0.15, 0.23, 0.23, 0.17, 0.14, 0.15],
    &[0.12, 0.12, 0.12, 0.12, 0.12, 0.12, 0.12],
    &[0.14, 0.17, 0.11, 0.08, 0.13, 0.16, 0.10],
    &[0.10, 0.06, 0.09, 0.17, 0.20, 0.18, 0.13],
    &[0.17, 0.21, 0.16, 0.11, 0.08, 0.07, 0.11],
    &[0.06, 0.08, 0.13, 0.19, 0.225, 0.20, 0.09, 0.075, 0.075, 0.11],
    &[0.10, 0.20, 0.235, 0.235, 0.20, 0.12, 0.09],
    &[0.09, 0.05, 0.045, 0.06, 0.15, 0.20, 0.215, 0.22],
    &[0.13, 0.19, 0.20, 0.15, 0.06, 0.045, 0.042, 0.042, 0.045, 0.07],
    &[0.09, 0.14, 0.165, 0.14, 0.10, 0.135, 0.155, 0.12, 0.07, 0.09],
    &[0.08, 0.13, 0.16, 0.15, 0.12, 0.105, 0.115, 0.15, 0.20],
];
pub const TALL: [f32; 16] = [0.48, 0.52, 0.42, 0.52, 0.46, 0.40, 0.46, 0.50, 0.50, 0.50, 0.60, 0.42, 0.50, 0.62, 0.56, 0.50];

impl Default for Vase {
    fn default() -> Self {
        Vase::lump()
    }
}

impl Vase {
    /// What lies on the wheel at the beginning.
    pub fn lump() -> Vase {
        let mut r = [0.0; RINGS];
        for (i, r) in r.iter_mut().enumerate() {
            let v = i as f32 / (RINGS - 1) as f32;
            *r = 0.128 + 0.012 * (v * PI).sin() - 0.012 * v;
        }
        Vase { r, height: 0.32, sides: 0, facet: 0.0, twist: 0.0, parts: [0; 4], born: [1.0; 4], band_at: 0.6, handle_size: 0.5, dents: Vec::new(), carve: Vec::new(), coat: Coat::default(), clay: 0, cracks: Vec::new(), paw: None }
    }

    /// This vase while it comes into being: `k` from a lump to the whole form, then `d` for all which is added to it.
    pub fn thrown(&self, k: f32, d: f32) -> Vase {
        let s = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * t * (t * (6.0 * t - 15.0) + 10.0) };
        let lump = Vase::lump();
        let mut v = self.clone();
        // First the hands draw it up, then the form grows from below.
        let up = s(k / 0.50);
        for i in 0..RINGS {
            let h = i as f32 / (RINGS - 1) as f32;
            let form = s((k - 0.22 - 0.24 * h) / 0.54);
            let tube = 0.100 + 0.002 * (h * 21.0 + k * 16.0).sin() * (1.0 - form);
            let r = lump.r[i] + (tube - lump.r[i]) * up;
            v.r[i] = (r + (self.r[i] - r) * form).clamp(MIN_R, MAX_R);
        }
        v.height = lump.height + (self.height - lump.height) * s(k / 0.80);
        let end = s((k - 0.50) / 0.50);
        (v.facet, v.twist) = (self.facet * end, self.twist * end);
        v.dents.iter_mut().for_each(|d| *d *= end);
        v.born = [s((d - 0.25) / 0.60), s((d - 0.40) / 0.60), s(d / 0.45), s((d - 0.10) / 0.50)];
        v
    }

    /// Something a customer could want. Uses only parts which are owned.
    pub fn random(rng: &mut Rng, parts: &[Vec<u8>; 4], reliefs: &[u8], level: u32) -> Vase {
        let mut v = Vase::lump();
        let keys: Vec<f32> = rng.pick(&FORMS).iter().map(|k| (k * rng.range(0.86, 1.14)).clamp(0.05, 0.235)).collect();
        for i in 0..RINGS {
            v.r[i] = curve(&keys, i as f32 / (RINGS - 1) as f32).clamp(MIN_R, MAX_R);
        }
        v.height = rng.range(0.34, 0.62);
        if level > 1 && rng.chance(0.35) {
            v.sides = rng.pick(&[4, 5, 6, 8, 10, 12]);
            v.facet = if rng.chance(0.5) { rng.range(0.6, 1.0) } else { rng.range(-1.0, -0.5) };
            if level > 2 && rng.chance(0.5) { v.twist = rng.pick(&[-0.25, -0.15, 0.15, 0.25]); }
        }
        for k in 0..4 {
            if parts[k].len() > 1 && level > 0 && rng.chance([0.45, 0.4, 0.35, 0.3][k]) {
                v.parts[k] = rng.pick(&parts[k][1..]);
            }
        }
        v.band_at = rng.range(0.3, 0.8);
        if level > 0 && !reliefs.is_empty() && rng.chance(0.45) {
            let kind = rng.pick(reliefs);
            // On a thin stem nobody would notice it.
            let width = rng.range(0.24, 0.36);
            let thin = |at: f32| (0..5).map(|i| v.wide(at + (i as f32 / 4.0 - 0.5) * width)).fold(1.0, f32::min);
            let spots = [0.2, 0.3, 0.5, 0.75];
            let wide: Vec<f32> = spots.iter().copied().filter(|at| thin(*at) > 0.095).collect();
            let at = if wide.is_empty() { spots.into_iter().max_by(|a, b| thin(*a).total_cmp(&thin(*b))).unwrap() } else { rng.pick(&wide) };
            v.carve.push(Carve { kind, at, width, count: rng.pick(&[10, 12, 14, 16]), depth: rng.pick(&[-1.0, 1.0]) });
        }
        v
    }

    /// Radius at a height from 0 to 1.
    pub fn wide(&self, v: f32) -> f32 {
        let x = v.clamp(0.0, 1.0) * (RINGS - 1) as f32;
        let i = (x as usize).min(RINGS - 2);
        self.r[i] + (self.r[i + 1] - self.r[i]) * (x - i as f32)
    }
    /// Takes one of the ready outlines.
    pub fn form(&mut self, k: usize) {
        for i in 0..RINGS { self.r[i] = curve(FORMS[k % FORMS.len()], i as f32 / (RINGS - 1) as f32).clamp(MIN_R, MAX_R); }
        self.height = TALL[k % TALL.len()];
        self.dents.clear();
    }

    fn outline(&self, a: f32, v: f32) -> f32 {
        if self.sides < 3 || self.facet == 0.0 { return 1.0 }
        let n = self.sides as f32;
        let a = a + self.twist * TAU * v;
        if self.facet > 0.0 {
            let w = TAU / n;
            let b = a.rem_euclid(w) - w * 0.5;
            // The middle between a circle outside and inside of the polygon.
            1.0 + self.facet * ((PI / n).cos() / b.cos() * (1.0 + 0.5 * (1.0 - (PI / n).cos())) - 1.0)
        } else {
            let c = (a * n * 0.5).sin().abs();
            1.0 + self.facet * 0.17 * (1.0 - c)
        }
    }

    pub fn radius(&self, ring: usize, a: f32) -> f32 {
        let v = ring as f32 / (RINGS - 1) as f32;
        let mut r = self.r[ring] * self.outline(a, v);
        if !self.dents.is_empty() {
            let x = (a / TAU).rem_euclid(1.0) * SIDES as f32;
            let (i, f) = (x as usize % SIDES, x.fract());
            r += self.dents[ring * SIDES + i] * (1.0 - f) + self.dents[ring * SIDES + (i + 1) % SIDES] * f;
        }
        if self.parts[3] == 3 {
            // A spout to pour from.
            let d = (a - PI * 0.5).rem_euclid(TAU);
            let d = d.min(TAU - d);
            r += 0.05 * self.born[3] * (-d * d * 9.0).exp() * smooth(0.8, 1.0, v);
        }
        r.clamp(MIN_R * 0.8, MAX_R * 1.12)
    }

    pub fn radius_at(&self, v: f32, a: f32) -> f32 {
        let x = v.clamp(0.0, 1.0) * (RINGS - 1) as f32;
        let i = (x as usize).min(RINGS - 2);
        self.radius(i, a) + (self.radius(i + 1, a) - self.radius(i, a)) * (x - i as f32)
    }

    pub fn foot(&self) -> f32 {
        [0.0, 0.02, 0.045, 0.085, 0.05][self.parts[2] as usize % FEET] * self.born[2]
    }

    fn lift(&self, a: f32, v: f32) -> f32 {
        let k = smooth(0.82, 1.0, v) * self.born[3];
        match self.parts[3] {
            1 => 0.014 * (a * 6.0).sin() * k,
            2 => 0.026 * (1.0 - (a * 5.0).sin().abs()) * k,
            3 => { let d = (a - PI * 0.5).rem_euclid(TAU); let d = d.min(TAU - d); 0.018 * (-d * d * 8.0).exp() * k }
            4 => 0.02 * if (a * 8.0).sin() > 0.0 { 1.0 } else { 0.0 } * smooth(0.95, 0.97, v) * self.born[3],
            _ => 0.0,
        }
    }

    pub fn point(&self, v: f32, a: f32, out: f32) -> Vec3 {
        let r = self.radius_at(v, a) + out;
        vec3(r * a.sin(), self.foot() + v * self.height + self.lift(a, v), r * a.cos())
    }

    pub fn mesh(&self, m: &mut Mesh) {
        m.v.clear();
        m.i.clear();
        let mut g = Grid { cols: SIDES + 1, p: Vec::new(), uv: Vec::new(), ao: Vec::new() };
        let y0 = self.foot();
        let push = |g: &mut Grid, r: f32, y: f32, v: f32, a: f32, j: usize, ao: f32| {
            g.p.push(vec3(r * a.sin(), y, r * a.cos()));
            g.uv.push([j as f32 / SIDES as f32, v]);
            g.ao.push(ao);
        };
        let angle = |j: usize| TAU * (j % SIDES) as f32 / SIDES as f32;
        // Under the bottom, up the outside, over the rim, down the inside.
        for (k, d) in [(0.0, 0.0), (0.93, 0.0), (0.985, 0.0025)] {
            for j in 0..=SIDES { let a = angle(j); push(&mut g, self.radius(0, a) * k, y0 + d, 0.014, a, j, 0.35 + 0.3 * k); }
        }
        for i in 0..RINGS {
            let v = i as f32 / (RINGS - 1) as f32;
            let ao = 0.62 + 0.38 * smooth(0.0, 0.16, v + y0 * 2.0);
            for j in 0..=SIDES { let a = angle(j); push(&mut g, self.radius(i, a), y0 + if i == 0 { 0.008 } else { 0.0 } + v * self.height + self.lift(a, v), 0.014 + v * 0.986, a, j, ao); }
        }
        for (k, h, ao) in [(0.25, 0.0045, 1.0), (0.75, 0.0045, 1.0)] {
            for j in 0..=SIDES { let a = angle(j); push(&mut g, self.radius(RINGS - 1, a) - WALL * k, y0 + self.height + h + self.lift(a, 1.0), 0.998, a, j, ao); }
        }
        let neck = self.r.iter().skip(RINGS / 2).fold(1.0f32, |a, b| a.min(*b));
        const INNER: usize = 32;
        let level = |i: usize| 1.0 - (i.min(INNER - 1) as f32 / (INNER - 1) as f32).powf(1.3) * 0.96;
        for i in 0..INNER {
            let v = level(i);
            // The narrowest place between the neighbours, or the inside would show through steep shoulders.
            let ring = |v: f32| v * (RINGS - 1) as f32;
            let (lo, hi) = (ring(level(i + 1)) as usize, (ring(level(i.saturating_sub(1))).ceil() as usize).min(RINGS - 1));
            let deep = (1.0 - v) * self.height / (neck * 2.0);
            let ao = 0.9 / (1.0 + deep * deep * 3.0 + deep * 1.2);
            for j in 0..=SIDES { let a = angle(j); let r = (lo..=hi).map(|k| self.radius(k, a)).fold(1.0, f32::min); push(&mut g, (r - WALL).max(0.008), y0 + v * self.height + self.lift(a, v), 0.004, a, j, ao); }
        }
        for j in 0..=SIDES { push(&mut g, 0.0, y0 + 0.04 * self.height, 0.004, angle(j), j, 0.05); }
        g.finish(m);
        m.parts = m.i.len();
        self.handles(m);
        let from = m.v.len();
        self.band(m);
        let b = self.born[1];
        if b < 1.0 {
            // Comes out of the wall, one piece after the other all around.
            for q in &mut m.v[from..] {
                let a = q.p[0].atan2(q.p[2]);
                let g = smooth(0.0, 1.0, b * 1.8 - 0.8 * a.rem_euclid(TAU) / TAU);
                let deep = 1.0 - 0.028 * (1.0 - g) / q.p[0].hypot(q.p[2]).max(0.03);
                (q.p[0], q.p[2]) = (q.p[0] * deep, q.p[2] * deep);
            }
        }
        let from = m.v.len();
        self.feet(m);
        for q in &mut m.v[from..] { q.p[1] *= self.born[2]; }
    }

    fn handles(&self, m: &mut Mesh) {
        let kind = self.parts[0];
        let born = self.born[0];
        if kind == 0 || born <= 0.0 { return }
        let size = 0.55 + self.handle_size * 0.9;
        let count = match kind { 3 => 1, 6 => 3, 5 => 4, _ => 2 };
        let (v0, v1, reach, thick) = match kind {
            1 => (0.30, 0.72, 0.075, 0.0125),
            2 => (0.70, 0.96, 0.055, 0.0105),
            3 => (0.22, 0.90, 0.095, 0.0135),
            4 => (0.42, 0.92, 0.075, 0.0115),
            5 => (0.60, 0.72, 0.030, 0.0110),
            _ => (0.45, 0.82, 0.065, 0.0110),
        };
        for c in 0..count {
            let a = if kind == 3 { -PI * 0.5 } else { PI * 0.5 + TAU * c as f32 / count as f32 };
            let (dir, side) = (vec3(a.sin(), 0.0, a.cos()), vec3(a.cos(), 0.0, -a.sin()));
            let (lo, hi) = (self.point(v0, a, -0.006), self.point(v1, a, -0.006));
            let n = 26;
            // Leaves the wall straight outwards and bows back to it.
            let far = reach * size * 1.33;
            let up = hi.y - lo.y;
            let (p, q) = match kind {
                // Curls outward at the top like the neck of a swan.
                4 => (lo + dir * far * 0.55 + Vec3::Y * up * 0.10, hi + dir * far * 1.55 + Vec3::Y * 0.075 * size),
                1 => (lo + dir * far + Vec3::Y * up * 0.05, hi + dir * far + Vec3::Y * 0.030 * size),
                _ => (lo + dir * far - Vec3::Y * up * 0.05, hi + dir * far + Vec3::Y * up * 0.08),
            };
            let way: Vec<Vec3> = (0..=n).map(|i| {
                // A growing one climbs like a sprout from the lower place to the upper one.
                let t = i as f32 / n as f32 * born;
                let u = 1.0 - t;
                lo * u * u * u + p * 3.0 * u * u * t + q * 3.0 * u * t * t + hi * t * t * t
            }).collect();
            let thick = thick * smooth(0.0, 0.45, born);
            tube(m, &way, side, |t| thick * (0.8 + 0.2 * size) * (1.0 + 0.5 * (2.0 * t - 1.0).powi(4)), 14);
            // Where it was pressed onto the wall.
            for (q, k) in [(way[0], 1.5), (way[n], 1.4)] { ball(m, q + dir * 0.002, thick * k * (0.8 + 0.2 * size), 1.0); }
            if kind == 4 { let k = smooth(0.6, 1.0, born); if k > 0.0 { ball(m, way[n * 4 / 5] + dir * 0.012 + Vec3::Y * 0.012, 0.014 * size * k, 1.0); } }
        }
    }

    fn band(&self, m: &mut Mesh) {
        let v = 0.06 + self.band_at * 0.88;
        let r = self.radius_at(v, 0.0);
        match self.parts[1] {
            1 => {
                let n = ((TAU * r / 0.026) as usize).clamp(10, 60);
                for i in 0..n { let a = TAU * i as f32 / n as f32; ball(m, self.point(v, a, 0.002), 0.0115, 1.0); }
            }
            2 => {
                for s in 0..2 {
                    let turns = ((TAU * r / 0.06) as usize).max(6) as f32;
                    let way: Vec<Vec3> = (0..=144).map(|i| {
                        let a = TAU * i as f32 / 144.0;
                        let k = a * turns + PI * s as f32;
                        let q = self.point(v, a, 0.004 + 0.006 * k.cos());
                        q + Vec3::Y * 0.007 * k.sin()
                    }).collect();
                    tube(m, &way, Vec3::Y, |_| 0.0075, 6);
                }
            }
            3 => {
                // Glaze or clay running down in drops.
                let n = ((TAU * r / 0.075) as usize).clamp(5, 18);
                let way: Vec<Vec3> = (0..=SIDES).map(|i| self.point(v, TAU * i as f32 / SIDES as f32, 0.001)).collect();
                tube(m, &way, Vec3::Y, |_| 0.0095, 8);
                for i in 0..n {
                    let a = TAU * i as f32 / n as f32;
                    let l = (0.05 + 0.04 * ((i * 7 % 5) as f32 / 4.0)) / self.height;
                    let way: Vec<Vec3> = (0..=6).map(|k| self.point((v - l * k as f32 / 6.0).max(0.01), a, 0.0)).collect();
                    tube(m, &way, vec3(a.cos(), 0.0, -a.sin()), |t| 0.0065 + 0.004 * t, 7);
                    ball(m, way[6], 0.011, 1.0);
                }
            }
            4 => {
                // Little flowers.
                let n = ((TAU * r / 0.085) as usize).clamp(4, 16);
                for i in 0..n {
                    let a = TAU * i as f32 / n as f32;
                    for k in 0..5 {
                        let b = TAU * k as f32 / 5.0;
                        let q = self.point((v + b.cos() * 0.017 / self.height).clamp(0.0, 1.0), a + b.sin() * 0.017 / r, 0.002);
                        ball(m, q, 0.0105, 1.0);
                    }
                    ball(m, self.point(v, a, 0.008), 0.0085, 1.0);
                }
            }
            5 => {
                for row in 0..3 {
                    let n = ((TAU * r / 0.045) as usize).clamp(8, 36);
                    let w = (v + (row as f32 - 1.0) * 0.034 / self.height).clamp(0.0, 1.0);
                    for i in 0..n { let a = TAU * (i as f32 + 0.5 * (row % 2) as f32) / n as f32; ball(m, self.point(w, a, 0.0), 0.0105, 1.25); }
                }
            }
            _ => {}
        }
    }

    fn feet(&self, m: &mut Mesh) {
        if self.born[2] <= 0.0 { return }
        let (f, r) = (self.foot() / self.born[2], self.r[0]);
        match self.parts[2] {
            1 => turned(m, &[(r * 0.9, 0.0), (r + 0.012, 0.001), (r + 0.016, 0.008), (r + 0.01, 0.018), (r * 0.98, f + 0.004)]),
            2 => for i in 0..3 { let a = TAU * i as f32 / 3.0 + 0.5; ball(m, vec3(a.sin() * r * 0.72, 0.025, a.cos() * r * 0.72), 0.026, 1.0); },
            3 => {
                let w = (r * 1.05).max(0.075);
                turned(m, &[(w * 0.9, 0.0), (w, 0.002), (w, 0.01), (w * 0.72, 0.024), (r * 0.42, 0.05), (r * 0.5, 0.07), (r * 0.97, f + 0.004)]);
            }
            4 => for i in 0..4 {
                let a = TAU * i as f32 / 4.0 + PI * 0.25;
                let d = vec3(a.sin(), 0.0, a.cos());
                let way: Vec<Vec3> = (0..=10).map(|k| { let t = k as f32 / 10.0; d * (r * 0.8 + 0.028 * (t * 4.0).sin() * (1.0 - t * 0.3)) + Vec3::Y * (0.012 + 0.052 * (1.0 - t)) }).collect();
                tube(m, &way, vec3(a.cos(), 0.0, -a.sin()), |t| 0.014 - 0.004 * t, 8);
                ball(m, way[10], 0.0125, 1.0);
            },
            _ => {}
        }
    }

    // Shaping --------------------------------------------------------------

    /// Moves the wall on the turning wheel at height `v`.
    pub fn pull(&mut self, v: f32, dr: f32, width: f32) {
        for i in 0..RINGS {
            let d = (i as f32 / (RINGS - 1) as f32 - v) / width;
            self.r[i] = (self.r[i] + dr * (-d * d).exp()).clamp(MIN_R, MAX_R);
        }
    }

    /// Presses the wall in or out at one place.
    pub fn dent(&mut self, v: f32, a: f32, dr: f32, width: f32) {
        if self.dents.is_empty() { self.dents = vec![0.0; RINGS * SIDES]; }
        let r = self.radius_at(v, a).max(0.04);
        for i in 0..RINGS {
            let dy = (i as f32 / (RINGS - 1) as f32 - v) * self.height / width;
            if dy.abs() > 2.5 { continue }
            for j in 0..SIDES {
                let mut d = (TAU * j as f32 / SIDES as f32 - a).rem_euclid(TAU);
                if d > PI { d -= TAU }
                let dx = d * r / width;
                let k = (-dy * dy - dx * dx).exp();
                let q = &mut self.dents[i * SIDES + j];
                *q = (*q + dr * k).clamp(-0.07, 0.07);
            }
        }
    }

    pub fn soothe(&mut self, v: f32, amount: f32, width: f32) {
        let old = self.r;
        let near = |i: usize| { let d = (i as f32 / (RINGS - 1) as f32 - v) / width; amount * (-d * d).exp() };
        for i in 0..RINGS {
            let (a, b) = (old[i.saturating_sub(2)], old[(i + 2).min(RINGS - 1)]);
            self.r[i] += ((a + b + old[i]) / 3.0 - old[i]) * near(i);
        }
        if !self.dents.is_empty() {
            let old = self.dents.clone();
            for i in 0..RINGS {
                let k = near(i);
                for j in 0..SIDES {
                    let at = |i: usize, j: usize| old[i * SIDES + j % SIDES];
                    let mean = (at(i.saturating_sub(1), j) + at((i + 1).min(RINGS - 1), j) + at(i, j + 1) + at(i, j + SIDES - 1)) * 0.25;
                    self.dents[i * SIDES + j] += (mean * 0.97 - at(i, j)) * k;
                }
            }
        }
    }

    /// How unusual the work is, for the auction.
    pub fn effort(&self) -> f32 {
        let mean = self.r.iter().sum::<f32>() / RINGS as f32;
        let bend = (self.r.iter().map(|r| (r - mean).powi(2)).sum::<f32>() / RINGS as f32).sqrt() / mean;
        let mut e = (bend * 2.2).min(1.0) + (self.height - 0.3).max(0.0);
        if self.sides > 2 { e += 0.25 * self.facet.abs() + 0.4 * self.twist.abs(); }
        e += self.parts.iter().filter(|p| **p > 0).count() as f32 * 0.22;
        if !self.dents.is_empty() { e += 0.15; }
        e += (self.carve.len() as f32 * 0.25).min(0.9);
        // Gold in the cracks makes it dearer than it was, and other clay has its price.
        e += if self.cracks.is_empty() { 0.0 } else { 0.55 } + if self.paw.is_some() { 0.15 } else { 0.0 } + [0.0, 0.15, 0.2, 0.3][self.clay as usize % 4];
        e + self.coat.effort()
    }
}

struct Grid { cols: usize, p: Vec<Vec3>, uv: Vec<[f32; 2]>, ao: Vec<f32> }

impl Grid {
    fn finish(self, m: &mut Mesh) {
        let w = self.cols;
        let rows = self.p.len() / w;
        let mut n = vec![Vec3::ZERO; self.p.len()];
        for j in 0..rows - 1 {
            for i in 0..w - 1 {
                let k = [j * w + i, j * w + i + 1, (j + 1) * w + i, (j + 1) * w + i + 1];
                let q = (self.p[k[3]] - self.p[k[0]]).cross(self.p[k[2]] - self.p[k[1]]);
                k.iter().for_each(|&k| n[k] += q);
            }
        }
        let first = m.v.len();
        for j in 0..rows {
            let (a, b) = (j * w, j * w + w - 1);
            if self.p[a].distance_squared(self.p[b]) < 1e-8 {
                let s = n[a] + n[b];
                (n[a], n[b]) = (s, s);
            }
        }
        for k in 0..self.p.len() {
            let q = n[k].normalize_or(Vec3::Y) * 127.0;
            m.v.push(Vertex { p: self.p[k].to_array(), n: [q.x as i8, q.y as i8, q.z as i8, (self.ao[k] * 127.0) as i8], uv: self.uv[k] });
        }
        for j in 0..rows - 1 {
            for i in 0..w - 1 {
                let k = (first + j * w + i) as u16;
                let w = w as u16;
                m.i.extend([k, k + 1, k + w + 1, k, k + w + 1, k + w]);
            }
        }
    }
}

/// The turning head of the wheel, its top at zero.
pub fn wheel(m: &mut Mesh) {
    let mut rings = vec![(0.08, -0.034), (0.297, -0.034), (0.306, -0.031), (0.310, -0.024), (0.310, -0.008), (0.307, -0.002), (0.301, 0.0)];
    let edge = rings.len() - 1;
    rings.extend((1..=14).map(|k| (0.301 * (1.0 - k as f32 / 14.0), 0.0)));
    let (n, all) = (72, rings.len());
    let mut g = Grid { cols: n + 1, p: Vec::new(), uv: Vec::new(), ao: Vec::new() };
    for (k, (r, y)) in rings.iter().enumerate() {
        for i in 0..=n {
            let a = TAU * (i % n) as f32 / n as f32;
            g.p.push(vec3(r * a.sin(), *y, r * a.cos()));
            // The upper half of the picture is the top, from the edge to the middle.
            g.uv.push([i as f32 / n as f32, if k < edge { 0.5 * k as f32 / edge as f32 } else { 0.5 + 0.5 * (k - edge) as f32 / (all - 1 - edge) as f32 }]);
            g.ao.push(if k < 2 { 0.4 } else if k < edge { 0.8 } else { 1.0 });
        }
    }
    g.finish(m);
    m.parts = m.i.len();
}

fn tube(m: &mut Mesh, way: &[Vec3], side: Vec3, r: impl Fn(f32) -> f32, n: usize) {
    let mut g = Grid { cols: n + 1, p: Vec::new(), uv: Vec::new(), ao: Vec::new() };
    let l = way.len();
    for (i, q) in way.iter().enumerate() {
        let t = (way[(i + 1).min(l - 1)] - way[i.saturating_sub(1)]).normalize_or(Vec3::Y);
        let s = (side - t * side.dot(t)).normalize_or(Vec3::X);
        let o = t.cross(s);
        let r = r(i as f32 / (l - 1) as f32);
        for k in 0..=n {
            let a = TAU * (k % n) as f32 / n as f32;
            g.p.push(*q + (s * a.cos() * 1.15 + o * a.sin()) * r);
            g.uv.push([k as f32 / n as f32, i as f32 / l as f32]);
            g.ao.push(0.92);
        }
    }
    g.finish(m);
}

fn ball(m: &mut Mesh, c: Vec3, r: f32, long: f32) {
    let (n, h) = (12, 7);
    let mut g = Grid { cols: n + 1, p: Vec::new(), uv: Vec::new(), ao: Vec::new() };
    let _ = long;
    for j in 0..=h {
        let b = PI * j as f32 / h as f32;
        for i in 0..=n {
            let a = TAU * (i % n) as f32 / n as f32;
            g.p.push(c + vec3(b.sin() * a.sin(), -b.cos(), b.sin() * a.cos()) * r);
            g.uv.push([i as f32 / n as f32, j as f32 / h as f32]);
            g.ao.push(0.95);
        }
    }
    g.finish(m);
}

fn turned(m: &mut Mesh, rings: &[(f32, f32)]) {
    let n = 48;
    let mut g = Grid { cols: n + 1, p: Vec::new(), uv: Vec::new(), ao: Vec::new() };
    for (k, (r, y)) in rings.iter().enumerate() {
        for i in 0..=n {
            let a = TAU * (i % n) as f32 / n as f32;
            g.p.push(vec3(r * a.sin(), *y, r * a.cos()));
            g.uv.push([i as f32 / n as f32, k as f32 / rings.len() as f32]);
            g.ao.push(0.55 + 0.4 * (y * 25.0).min(1.0));
        }
    }
    g.finish(m);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lump_becomes_exactly_the_vase() {
        let mut rng = Rng::new(3);
        for _ in 0..50 {
            let v = Vase::random(&mut rng, &[vec![0], vec![0], vec![0], vec![0]], &[0], 3);
            let (a, b) = (v.thrown(0.0, 0.0), v.thrown(1.0, 1.0));
            assert!(a.height == Vase::lump().height && (b.height - v.height).abs() < 1e-4 && (b.facet - v.facet).abs() < 1e-4);
            assert!(b.r.iter().zip(&v.r).all(|(p, q)| (p - q).abs() < 1e-4) && b.born == [1.0; 4]);
            // No jumps on the way: in one picture nothing moves further than a few millimetres.
            let mut last = a;
            for i in 1..=140 {
                let n = v.thrown(i as f32 / 140.0, 0.0);
                assert!((n.height - last.height).abs() < 0.012 && n.r.iter().zip(&last.r).all(|(p, q)| (p - q).abs() < 0.007));
                last = n;
            }
        }
    }

    #[test]
    fn the_inside_never_shows_through() {
        let mut rng = Rng::new(9);
        for n in 0..60 {
            let mut v = Vase::random(&mut rng, &[vec![0], vec![0], vec![0], vec![0]], &[], 4);
            for _ in 0..n % 5 { v.pull(rng.unit(), rng.range(-0.1, 0.1), 0.05); }
            let mut m = Mesh::default();
            v.mesh(&mut m);
            // Rows of the inside follow after the outside; compare every edge with the wall.
            let cols = SIDES + 1;
            let inside = 3 + RINGS + 2;
            for i in 0..31 {
                for j in (0..SIDES).step_by(7) {
                    let (a, b) = (m.v[(inside + i) * cols + j].p, m.v[(inside + i + 1) * cols + j].p);
                    for k in 0..=8 {
                        let q = Vec3::from(a).lerp(Vec3::from(b), k as f32 / 8.0);
                        let wall = v.radius_at(((q.y - v.foot()) / v.height).clamp(0.0, 1.0), TAU * j as f32 / SIDES as f32);
                        assert!(vec3(q.x, 0.0, q.z).length() < wall, "vase {n}, row {i}");
                    }
                }
            }
        }
    }
}
