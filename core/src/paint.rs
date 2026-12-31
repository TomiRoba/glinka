//! Colours, patterns and brush strokes, drawn on a picture wrapped around the vase.

use crate::rng::Rng;
use std::f32::consts::{PI, TAU};

pub const SIZE: usize = 512;

/// Colours on sale. The first ones belong to everybody.
pub const PIGMENTS: [u32; 28] = [
    0xF2EADB, 0x2F7F78, 0xC8553D, 0xE2B04A, 0x24272B, 0x7FA8B8,
    0x1F3F66, 0x8FAE7B, 0xD98E8A, 0x7B4B2E, 0xE87B35, 0x5C3A63,
    0xA9D6C8, 0x9B2335, 0xF4C9A8, 0x3E6B3A, 0x4C7FD0, 0xF6E27A,
    0xB79CC9, 0x6E7B80, 0xD9417A, 0x16A3A0, 0xC9A66B, 0x0E5C4B,
    0xFF9F80, 0x8A1C5C, 0xBFE04A, 0xFFFFFF,
];
pub const FREE_PIGMENTS: usize = 5;

pub const PATTERNS: usize = 18;
pub const FREE_PATTERNS: usize = 3;

/// Matte, satin, gloss, crackle, speckled, pearl, metal.
pub const FINISHES: usize = 7;
pub const FREE_FINISHES: usize = 2;

/// Red clay, porcelain, black clay, clay with mica.
pub const CLAYS: usize = 4;
/// How each looks after the kiln, as light: the wall itself.
pub const FIRED: [[f32; 3]; CLAYS] = [[0.60, 0.27, 0.125], [0.86, 0.84, 0.80], [0.030, 0.028, 0.032], [0.60, 0.42, 0.20]];

/// The same as a colour on the screen.
pub fn clay_rgb(k: u8) -> [f32; 3] {
    FIRED[k as usize % CLAYS].map(f32::sqrt)
}

/// A colour of the shop, made darker or lighter.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hue { pub id: u8, pub tint: f32 }

impl Hue {
    pub fn new(id: u8) -> Hue {
        Hue { id, tint: 0.0 }
    }
    pub fn rgb(self) -> [f32; 3] {
        let c = PIGMENTS[self.id as usize % PIGMENTS.len()];
        [16, 8, 0].map(|s| {
            let v = (c >> s & 255) as f32 / 255.0;
            if self.tint < 0.0 { v * (1.0 + self.tint * 0.8) } else { v + (0.97 - v) * self.tint * 0.85 }
        })
    }
    /// How different two colours look, 0 to about 1.
    pub fn distance(self, o: Hue) -> f32 {
        difference(self.rgb(), o.rgb())
    }
}

pub fn difference(a: [f32; 3], b: [f32; 3]) -> f32 {
    let lab = |c: [f32; 3]| {
        let [r, g, b] = c.map(|v| v * v);
        let l = 0.41 * r + 0.54 * g + 0.05 * b;
        let m = 0.21 * r + 0.68 * g + 0.11 * b;
        let s = 0.09 * r + 0.28 * g + 0.63 * b;
        let [l, m, s] = [l, m, s].map(f32::cbrt);
        [0.21 * l + 0.79 * m, 1.98 * l - 2.43 * m + 0.45 * s, 0.03 * l + 0.78 * m - 0.81 * s]
    };
    let (a, b) = (lab(a), lab(b));
    ((a[0] - b[0]).powi(2) + 4.0 * (a[1] - b[1]).powi(2) + 4.0 * (a[2] - b[2]).powi(2)).sqrt()
    }

#[derive(Clone, PartialEq, Debug)]
pub enum Layer {
    Band { pattern: u8, hue: Hue, at: f32, width: f32, count: u8 },
    /// Points around and up, 0 to 1. The first number of the points may leave that range.
    /// The line is drawn `times` times around the vase.
    Stroke { hue: Hue, size: f32, times: u8, points: Vec<[f32; 2]> },
    /// Plain colour between two heights, `soft` is how far it runs out.
    Zone { hue: Hue, from: f32, to: f32, soft: f32 },
    /// One of the pictures of `tattoo`: place around and up, width as a part of the height, turn, how many around.
    Tattoo { kind: u8, hue: Hue, at: [f32; 2], size: f32, turn: f32, times: u8 },
}

impl Layer {
    pub fn hue(&self) -> Hue {
        match self { Layer::Band { hue, .. } | Layer::Stroke { hue, .. } | Layer::Zone { hue, .. } | Layer::Tattoo { hue, .. } => *hue }
    }
    /// The same while it appears: a pattern widens, a picture grows, a line is drawn.
    fn grown(&self, k: f32) -> Layer {
        let mut l = self.clone();
        match &mut l {
            Layer::Band { width, .. } => *width *= k,
            Layer::Tattoo { size, .. } => *size *= k,
            Layer::Stroke { points, .. } => { let n = (points.len() as f32 * k).ceil() as usize; points.truncate(n.max(1)); }
            Layer::Zone { .. } => {}
        }
        l
    }
    /// Zones lie under everything else.
    pub fn zone(&self) -> bool {
        matches!(self, Layer::Zone { .. })
    }
}

/// How much of a zone covers a height.
fn zone_at(v: f32, from: f32, to: f32, soft: f32) -> f32 {
    let w = 0.004 + soft * 0.16;
    let k = |d: f32| { let t = (d / w * 0.5 + 0.5).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
    let low = if from <= 0.012 { 1.0 } else { k(v - from) };
    low * if to >= 0.988 { 1.0 } else { k(to - v) }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Coat {
    /// Nothing means bare clay.
    pub base: Option<Hue>,
    /// Second colour running up from the bottom.
    pub fade: Option<Hue>,
    pub accent: Option<Hue>,
    pub finish: u8,
    pub layers: Vec<Layer>,
}

impl Default for Coat {
    fn default() -> Self {
        Coat { base: None, fade: None, accent: None, finish: 1, layers: Vec::new() }
    }
}

fn step(d: f32, px: f32) -> f32 {
    // Distance inside is negative.
    (0.5 - d / px).clamp(0.0, 1.0)
}

fn seg(x: f32, y: f32, a: [f32; 2], b: [f32; 2]) -> f32 {
    let (px, py, bx, by) = (x - a[0], y - a[1], b[0] - a[0], b[1] - a[1]);
    let h = ((px * bx + py * by) / (bx * bx + by * by)).clamp(0.0, 1.0);
    ((px - bx * h).powi(2) + (py - by * h).powi(2)).sqrt()
}

/// How much of a pattern covers a place. `x` counts the repetitions, `y` runs from
/// -tall/2 to tall/2 in the same unit, `px` is the size of a pixel.
pub fn cover(pattern: u8, x: f32, y: f32, tall: f32, px: f32) -> f32 {
    let c = x.rem_euclid(1.0) - 0.5;
    let h = tall * 0.5;
    let k = tall.min(1.0);
    let l = |x: f32, y: f32| (x * x + y * y).sqrt();
    let odd = x.floor().rem_euclid(2.0) as i32;
    match pattern {
        // Plain stripe.
        0 => step(y.abs() - h, px),
        // Three lines.
        1 => { let d = (y.abs() - h * 0.8).abs() - h * 0.14; step(d.min(y.abs() - h * 0.24), px) }
        // Dots.
        2 => step(l(c, y) - 0.34 * k, px),
        // Zigzag.
        3 => { let t = (c.abs() - 0.25) * 4.0 * h * 0.62; step((y - t).abs() * 0.72 - 0.15 * k, px) }
        // Waves.
        4 => { let t = (x * TAU).sin() * h * 0.5; let s = (x * TAU).cos() * h * 0.5 * TAU; step(((y - t).abs() - 0.17 * k) / (1.0 + s * s * 0.35).sqrt(), px) }
        // Chess board.
        5 => { let q = (y / 0.5).floor() as i32; let a = c.abs().min(0.5 - c.abs()); let r = (y / 0.5).fract().abs(); let e = a.min(r.min(1.0 - r) * 0.5); let on = ((x * 2.0).floor() as i32 + q).rem_euclid(2) == 0; if on { (0.5 + e / px).min(1.0) } else { (0.5 - e / px).max(0.0) } }
        // Diamonds, one in the other.
        6 => { let d = c.abs() * 2.0 * h + y.abs() - h * 0.94; let n = (1.0 + 4.0 * h * h).sqrt(); let q = d / n; step(q, px) - step(q + 0.12 * k, px) + step(q + 0.24 * k, px) }
        // Triangles.
        7 => { let d = (y + 2.0 * h * (c.abs() * 2.0) - h * 0.9) / (1.0 + 16.0 * h * h).sqrt(); step(d.max(-y - h), px) }
        // Greek key.
        8 => {
            let (u, v) = (c + 0.5, y / tall + 0.5);
            let (i, j) = ((u * 7.0) as usize, (v * 7.0) as usize);
            const KEY: [&[u8; 7]; 7] = [b"#######", b"#.....#", b"#.###.#", b"#.#.#.#", b"#.#...#", b"#.#####", b"#......"];
            if !(0.0..1.0).contains(&v) { return 0.0 }
            f32::from(KEY[6 - j.min(6)][i.min(6)] == b'#')
        }
        // Scales in three rows.
        9 => {
            let row = tall / 3.0;
            let mut out = 0.0;
            for r in 0..4 {
                let top = h - row * r as f32 + row * 0.5;
                let xx = (x + 0.5 * (r % 2) as f32).rem_euclid(1.0) - 0.5;
                let d = l(xx, (y - top) * 0.5 / row.max(0.01) * 0.62) - 0.5;
                if y < top && d.abs() < 0.16 { out = f32::max(out, step(d.abs() - 0.055, px)); }
            }
            if y.abs() > h { 0.0 } else { out }
        }
        // Twig with leaves.
        10 => {
            let t = (x * PI).sin() * h * 0.18;
            let mut d = (y - t).abs() - 0.03;
            let s = if odd == 0 { 1.0 } else { -1.0 };
            let (a, b) = (c * 0.8 + (y - t) * s * -0.45, (y - t) * s * 0.9 + c * 0.35);
            let leaf = l(a / 0.16, (b - 0.34 * k) / (0.30 * k)) - 1.0;
            d = d.min(leaf * 0.14);
            step(d, px)
        }
        // Flowers.
        11 => { let a = y.atan2(c); let r = l(c, y) / k; let p = 0.29 + 0.13 * (a * 5.0).cos(); let ring = step((r - p) * k * 0.8, px) - step((r - 0.12) * k, px); ring + step((r - 0.065) * k, px) }
        // Stars.
        12 => { let a = (c.atan2(y)).rem_euclid(TAU / 5.0) - PI / 5.0; let r = l(c, y); let (u, v) = (r * a.abs().sin(), r * a.cos()); let (ox, oy) = (0.44 * k * (PI / 5.0).sin(), 0.44 * k * (PI / 5.0).cos()); let (ix, iy) = (0.0, 0.19 * k); let (ex, ey) = (ox - ix, oy - iy); let d = ((u - ix) * -ey + (v - iy) * ex) / l(ex, ey); step(d, px) }
        // Hearts.
        13 => { let (u, v) = (c.abs() / k * 2.5, y / k * 2.5 + 0.42); let d = if u + v > 1.0 { l(u - 0.25, v - 0.75) - 0.3536 } else { l(u, v - 1.0).min({ let m = 0.5 * (u + v).max(0.0); l(u - m, v - m) }) * (u - v).signum() }; step(d / 2.5 * k, px) }
        // Drops.
        14 => { let v = (y / k + 0.12) * 1.15; let w = 0.26 * (1.0 - ((v - 0.0) / 0.52).clamp(0.0, 1.0)).powf(0.9); let d = if v < 0.0 { l(c / k, v) - 0.26 } else { (c / k).abs() - w }; step(d * k, px) }
        // Braid of three.
        15 => { let mut o = 0.0; for i in 0..3 { let q = x * TAU * 0.5 + TAU * i as f32 / 3.0; let t = q.sin() * h * 0.68; let z = (q * 2.0).cos(); let d = (y - t).abs(); let s = (1.0 + (q.cos() * h * 0.68 * PI).powi(2)).sqrt(); let line = step(d / s - 0.09 * k, px); let gap = step(d / s - 0.13 * k, px); if z > 0.0 { o = f32::max(o * (1.0 - gap), line) } else { o = f32::max(o, line) } } o }
        // Cross stitch.
        16 => { let d = ((c.abs() - y.abs()).abs() * std::f32::consts::FRAC_1_SQRT_2 - 0.07 * k).max(l(c, y) - 0.42 * k); let e = l(c.abs() - 0.5, y) - 0.05 * k; step(d.min(e), px) }
        // Fishes.
        _ => { let (u, v) = (c / k, y / k); let body = l(u / 0.32, v / 0.17) - 1.0; let tail = (v.abs() - (u - 0.24) * 0.95).max(0.27 - u).max(u - 0.45); let eye = l(u + 0.17, v - 0.03) - 0.03; let bones = seg(u, v, [0.02, 0.1], [0.02, -0.1]) - 0.014; step((body * 0.17).min(tail).max(-eye).max(-bones) * k, px) }
    }
}

/// Picture of a pattern for buttons, one byte per pixel.
pub fn sample(pattern: u8, n: usize) -> Vec<u8> {
    let reps = if pattern < 2 { 1.0 } else if matches!(pattern, 12 | 13 | 14 | 16 | 17 | 11) { 2.0 } else { 3.0 };
    (0..n * n).map(|i| {
        let (x, y) = ((i % n) as f32 / n as f32, 0.5 - (i / n) as f32 / n as f32);
        let tall = if pattern < 2 { 0.45 } else if reps == 2.0 { 1.0 } else { 1.5 };
        (cover(pattern, x * reps, y * reps, tall, reps / n as f32 * 1.4) * 255.0) as u8
    }).collect()
}

/// A band of relief, pressed into the wet clay or raised from it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Carve { pub kind: u8, pub at: f32, pub width: f32, pub count: u8, /// Below zero goes inwards.
    pub depth: f32 }

pub const RELIEFS: usize = 16;
pub const FREE_RELIEFS: usize = 4;

/// Height of a relief, 0 to 1. Places as in `cover`.
pub fn relief(kind: u8, x: f32, y: f32, tall: f32) -> f32 {
    let c = x.rem_euclid(1.0) - 0.5;
    let k = tall.min(1.0);
    let round = |d: f32| (1.0 - d * d).max(0.0).sqrt();
    let l = |x: f32, y: f32| (x * x + y * y).sqrt();
    match kind {
        // Flutes, straight and winding.
        0 => round(c * 2.05),
        1 => round(((x + y * 0.55).rem_euclid(1.0) - 0.5) * 2.05),
        // Rings left by the fingers.
        2 => round(((y * 1.6).rem_euclid(1.0) - 0.5) * 2.05),
        // Hammered.
        3 => {
            let q = [x * 1.5, y * 1.5];
            let (i, j) = (q[0].floor(), q[1].floor());
            let mut d = 9.0f32;
            for a in -1..=1 { for b in -1..=1 {
                let (m, n) = (i + a as f32, j + b as f32);
                let r = |s: f32| ((m * 127.1 + n * 311.7 + s).sin() * 43758.547).fract().abs();
                d = d.min(l(m + 0.2 + 0.6 * r(0.0) - q[0], n + 0.2 + 0.6 * r(4.0) - q[1]));
            } }
            round((d / 0.78).min(1.0))
        }
        // Woven like a basket.
        4 => { let (i, j) = ((x * 2.0).floor(), (y * 2.0).floor()); let (u, v) = ((x * 2.0).fract().abs(), (y * 2.0).rem_euclid(1.0)); let (u, v) = if (i + j).rem_euclid(2.0) < 1.0 { (u, v) } else { (v, u) }; round((v - 0.5) * 2.1) * (0.55 + 0.45 * round((u - 0.5) * 2.0)) }
        // Scales.
        5 => {
            let row = 0.46;
            let mut h = 0.0f32;
            for r in 0..2 {
                let j = (y / row).floor() + r as f32;
                let u = (x + 0.5 * j.rem_euclid(2.0)).rem_euclid(1.0) - 0.5;
                let v = y - j * row;
                let d = l(u, v * 0.9 + 0.02) / 0.52;
                if d < 1.0 && v <= row { h = h.max((0.35 + 0.65 * (-v / row + 1.0).clamp(0.0, 1.5) / 1.5) * (1.0 - d.powi(8))); }
            }
            h
        }
        // Quilted.
        6 => { let (a, b) = ((x + y).rem_euclid(1.0) - 0.5, (x - y).rem_euclid(1.0) - 0.5); round(a * 2.02) * round(b * 2.02) }
        // Petals of a lotus, two rows.
        7 => {
            let v = y / tall + 0.5;
            let mut h = 0.0f32;
            for r in 0..2 {
                let u = (x + 0.5 * r as f32).rem_euclid(1.0) - 0.5;
                let wide = 0.5 * (1.0 - (v / if r == 0 { 0.78 } else { 1.0 }).clamp(0.0, 1.0).powi(3)).sqrt();
                let d = u.abs() / wide.max(0.01);
                if d < 1.0 { h = h.max(if r == 0 { 0.55 } else { 0.2 } + 0.4 * round(d) - 0.25 * (1.0 - (u.abs() / 0.05).min(1.0))); }
            }
            h
        }
        // Beads in rows.
        8 => { let j = (y * 2.0).floor(); round(l((x * 2.0 + 0.5 * j.rem_euclid(2.0)).rem_euclid(1.0) - 0.5, (y * 2.0).rem_euclid(1.0) - 0.5) / 0.46) }
        // Rope.
        9 => { let v = y / tall; round((v * 2.0).clamp(-1.0, 1.0)) * (0.45 + 0.55 * round(((x * 2.0 + v * 1.4).rem_euclid(1.0) - 0.5) * 2.0)) }
        // Ripples.
        10 => 0.5 + 0.5 * ((y * 2.2 + (x * TAU).sin() * 0.16) * TAU).cos(),
        // Bricks.
        11 => { let j = (y * 2.4).floor(); let u = (x + 0.5 * j.rem_euclid(2.0)).rem_euclid(1.0); let v = (y * 2.4).rem_euclid(1.0); (u.min(1.0 - u).min(v.min(1.0 - v) * 0.42) / 0.07).min(1.0) }
        // The patterns which look good in clay.
        _ => { let p = [8u8, 10, 11, 15][kind as usize % 4]; cover(p, x, y, tall, 0.16 * k) }
    }
}

/// Picture of a relief for buttons: lit from the upper left.
pub fn relief_sample(kind: u8, n: usize) -> Vec<u8> {
    let reps = if matches!(kind, 0 | 1) { 4.0 } else if matches!(kind, 7 | 9) { 3.0 } else { 2.2 };
    let tall = if kind == 9 { 1.2 } else { reps * 0.92 };
    let h = |x: f32, y: f32| relief(kind, x * reps, (0.5 - y) * reps, tall);
    (0..n * n).map(|i| {
        let (x, y, e) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32, 1.0 / n as f32);
        let d = (h(x + e, y) - h(x - e, y)) * 0.7 + (h(x, y + e) - h(x, y - e)) * 0.7;
        ((0.42 + 0.30 * (h(x, y) - 0.5) + d * 1.1 / (reps * e * 9.0).max(0.3)).clamp(0.06, 1.0) * 255.0) as u8
    }).collect()
}

pub struct Canvas {
    /// RGBA, the last says how much glaze covers the clay.
    pub px: Vec<u8>,
    /// Relief of the wall: slope around and up, depth, and edges.
    pub carved: Vec<u8>,
    pub fresh: bool,
    flat: bool,
    /// Rows to send to the graphics card.
    pub dirty: Option<(usize, usize)>,
    /// Width of the vase divided by its height at each row, for round dots.
    round: Vec<f32>,
    /// Height of the vase in metres.
    tall: f32,
}

impl Canvas {
    pub fn new() -> Canvas {
        Canvas { px: vec![0; SIZE * SIZE * 4], carved: vec![128, 128, 0, 0].repeat(SIZE * SIZE), fresh: true, flat: true, dirty: Some((0, SIZE)), round: vec![1.0; SIZE], tall: 0.5 }
    }
    /// Without any pictures, for a vase which will not change again.
    pub fn empty() -> Canvas {
        Canvas { px: Vec::new(), carved: Vec::new(), fresh: false, flat: true, dirty: None, round: Vec::new(), tall: 0.5 }
    }

    fn touch(&mut self, a: usize, b: usize) {
        self.dirty = Some(self.dirty.map_or((a, b), |d| (d.0.min(a), d.1.max(b))));
    }

    pub fn shape(&mut self, v: &crate::vase::Vase) {
        self.tall = v.height;
        for (y, r) in self.round.iter_mut().enumerate() {
            *r = TAU * v.radius_at(y as f32 / SIZE as f32, 0.0) / v.height;
        }
    }

    pub fn redraw(&mut self, c: &Coat) {
        self.rows(c, 0, SIZE);
    }

    /// Rows touched by a layer.
    pub fn span(l: &Layer) -> (usize, usize) {
        let row = |v: f32| (v.clamp(0.0, 1.0) * SIZE as f32) as usize;
        match l {
            Layer::Band { at, width, .. } => (row(at - width * 0.5 - 0.01), row(at + width * 0.5 + 0.02)),
            Layer::Zone { from, to, soft, .. } => (row(from - soft * 0.2 - 0.01), row(to + soft * 0.2 + 0.02)),
            Layer::Tattoo { at, size, .. } => (row(at[1] - size * 0.75), row(at[1] + size * 0.75 + 0.01)),
            Layer::Stroke { size, points, .. } => {
                let (a, b) = points.iter().fold((1.0f32, 0.0f32), |r, p| (r.0.min(p[1]), r.1.max(p[1])));
                (row(a - size - 0.01), row(b + size + 0.02))
            }
        }
    }

    pub fn rows(&mut self, c: &Coat, y0: usize, y1: usize) {
        let base = c.base.map(Hue::rgb);
        let fade = c.fade.map(Hue::rgb);
        for y in y0..y1 {
            let v = y as f32 / SIZE as f32;
            let k = { let t = ((0.75 - v) / 0.6).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
            let p = match (base, fade) {
                (Some(b), Some(f)) => { let m = |i: usize| b[i] + (f[i] - b[i]) * k; [m(0), m(1), m(2), 1.0] }
                (Some(b), None) => [b[0], b[1], b[2], 1.0],
                (None, Some(f)) => [f[0], f[1], f[2], k],
                _ => [0.5, 0.4, 0.3, 0.0],
            }.map(|v| (v * 255.0) as u8);
            self.px[y * SIZE * 4..(y + 1) * SIZE * 4].chunks_exact_mut(4).for_each(|q| q.copy_from_slice(&p));
        }
        for l in c.layers.iter().filter(|l| l.zone()).chain(c.layers.iter().filter(|l| !l.zone())) {
            let (a, b) = Canvas::span(l);
            let (a, b) = (a.max(y0), b.min(y1));
            if a >= b { continue }
            match l {
                Layer::Band { pattern, hue, at, width, count } => {
                    let rgb = hue.rgb();
                    // The inside takes its colour from the lowest rows.
                    for y in a.max(5)..b {
                        let n = *count as f32;
                        let unit = self.round[(at * SIZE as f32).clamp(0.0, SIZE as f32 - 1.0) as usize] / n;
                        let v = (y as f32 / SIZE as f32 - 0.014) / 0.986;
                        let (h, tall) = ((v - at) / unit, width / unit);
                        if h.abs() > tall * 0.5 + 0.05 { continue }
                        // Around and up have different sizes of pixels, the middle will do.
                        let px = 0.5 * (n / SIZE as f32 + 1.0 / SIZE as f32 / unit) * 1.3;
                        for x in 0..SIZE {
                            blend(&mut self.px[(y * SIZE + x) * 4..][..4], rgb, cover(*pattern, x as f32 / SIZE as f32 * n, h, tall, px));
                        }
                    }
                }
                Layer::Stroke { hue, size, times, points } => {
                    let rgb = hue.rgb();
                    for k in 0..*times {
                        let turn = |p: [f32; 2]| [p[0] + k as f32 / *times as f32, p[1]];
                        if points.len() == 1 { self.line(rgb, *size, turn(points[0]), turn(points[0]), a, b); }
                        for w in points.windows(2) { self.line(rgb, *size, turn(w[0]), turn(w[1]), a, b); }
                    }
                }
                Layer::Zone { hue, from, to, soft } => {
                    let rgb = hue.rgb();
                    // The lowest rows also colour the inside, which is the end of the rim.
                    for y in a..b {
                        let k = zone_at(if y < 5 { if *from <= 0.012 { 0.0 } else { continue } } else { (y as f32 / SIZE as f32 - 0.014) / 0.986 }, *from, *to, *soft);
                        for x in 0..SIZE { blend(&mut self.px[(y * SIZE + x) * 4..][..4], rgb, k); }
                    }
                }
                Layer::Tattoo { kind, hue, at, size, turn, times } => {
                    let rgb = hue.rgb();
                    let p = crate::tattoo::picture(*kind);
                    let (co, si) = (turn.cos(), turn.sin());
                    for y in a.max(5)..b {
                        let v = ((y as f32 / SIZE as f32 - 0.014) / 0.986 - at[1]) / size;
                        let wide = self.round[y] / size;
                        let reach = (0.75 / wide * SIZE as f32).ceil() as i32;
                        for n in 0..*times {
                            let mid = (at[0] + n as f32 / *times as f32).rem_euclid(1.0) * SIZE as f32;
                            for x in mid as i32 - reach.min(SIZE as i32 / 2)..mid as i32 + reach.min(SIZE as i32 / 2) {
                                let u = (x as f32 + 0.5 - mid) / SIZE as f32 * wide;
                                let k = crate::tattoo::at(p, u * co + v * si + 0.5, 0.5 - (v * co - u * si));
                                if k > 0.003 { blend(&mut self.px[(y * SIZE + x.rem_euclid(SIZE as i32) as usize) * 4..][..4], rgb, k); }
                            }
                        }
                    }
                }
            }
        }
        self.touch(y0, y1);
    }

    /// Adds the newest piece of a stroke without drawing the rest again.
    pub fn extend(&mut self, hue: Hue, size: f32, a: [f32; 2], b: [f32; 2]) {
        self.line(hue.rgb(), size, a, b, 0, SIZE);
    }

    /// Works out the light on carved lines and rows of beads, on a paw and in cracks.
    pub fn carve(&mut self, v: &crate::vase::Vase) {
        let list = &v.carve;
        let plain = list.is_empty() && v.paw.is_none();
        if plain && v.cracks.is_empty() && self.flat { return }
        self.flat = plain && v.cracks.is_empty();
        self.fresh = true;
        self.carved.chunks_exact_mut(4).for_each(|q| q.copy_from_slice(&[128, 128, 0, 0]));
        if !plain { self.engrave(list, v.paw); }
        for c in &v.cracks {
            // First what is open, so that gold lies over it where they meet.
            for gold in [false, true] {
                for i in (0..c.pieces()).filter(|i| c.has(*i) == gold) { self.seam(c.points[i], c.points[i + 1], gold); }
            }
        }
    }

    /// One piece of a crack: a dark gap, or a bead of gold, which is marked by being deep and an edge at once.
    fn seam(&mut self, a: [f32; 2], b: [f32; 2], gold: bool) {
        let s = SIZE as f32;
        let half = if gold { 0.0040 } else { 0.0021 };
        let row = |v: f32| (v * 0.986 + 0.014) * s;
        let more = half / self.tall * s + 2.0;
        for y in (row(a[1].min(b[1])) - more).max(5.0) as usize..((row(a[1].max(b[1])) + more).max(0.0) as usize).min(SIZE) {
            let wide = self.round[y] * self.tall;
            let v = (y as f32 / s - 0.014) / 0.986 * self.tall;
            let (p, q) = ([a[0] * wide, a[1] * self.tall], [b[0] * wide, b[1] * self.tall]);
            let reach = half / wide * s + 2.0;
            for x in (a[0].min(b[0]) * s - reach) as i32..=(a[0].max(b[0]) * s + reach) as i32 {
                let u = x as f32 / s * wide;
                let d = seg(u, v, p, q);
                // Neither the gap nor the gold is equally wide everywhere.
                let h = half * (0.90 + 0.2 * (v * 190.0).sin() * (v * 83.0 + 1.0).cos());
                // Soft at the edge, as one point of the picture is almost as wide as a crack.
                let cover = ((h - d) / (wide / s) + 0.5).clamp(0.0, 1.0);
                if cover <= 0.0 { continue }
                let on = (cover * 255.0) as u8;
                let i = (y * SIZE + x.rem_euclid(SIZE as i32) as usize) * 4;
                if gold {
                    // Which way the bead falls off.
                    let e = 0.0008;
                    let (gx, gy) = (seg(u + e, v, p, q) - seg(u - e, v, p, q), seg(u, v + e, p, q) - seg(u, v - e, p, q));
                    let k = (d / h).min(1.0) / (2.0 * e) * 0.50;
                    let n = |g: f32| (128.0 + (g * k).clamp(-1.0, 1.0) * 127.0) as u8;
                    if on >= self.carved[i + 3] { let deep = on.max(self.carved[i + 2]); self.carved[i..i + 4].copy_from_slice(&[n(gx), n(gy), deep, on]); }
                } else {
                    self.carved[i + 2] = self.carved[i + 2].max(on);
                    if cover > 0.5 { (self.carved[i], self.carved[i + 1], self.carved[i + 3]) = (128, 128, 0); }
                }
            }
        }
    }

    fn engrave(&mut self, list: &[Carve], paw: Option<[f32; 2]>) {
        let s = SIZE as f32;
        let mut h = vec![0.0f32; SIZE * SIZE];
        for c in list {
            let n = c.count.max(1) as f32;
            let (a, b) = (((c.at - c.width * 0.5) * s) as i32 - 2, ((c.at + c.width * 0.5) * s) as i32 + 10);
            let unit = self.round[(c.at * s).clamp(0.0, s - 1.0) as usize] / n;
            for y in a.max(5) as usize..(b.max(5) as usize).min(SIZE) {
                let v = (y as f32 / s - 0.014) / 0.986 - c.at;
                // Runs out softly at both ends.
                let end = ((c.width * 0.5 - v.abs()) / (0.02 + 0.05 * c.width)).clamp(0.0, 1.0);
                if end <= 0.0 { continue }
                for x in 0..SIZE {
                    h[y * SIZE + x] += c.depth * 0.0075 * end * relief(c.kind, x as f32 / s * n, v / unit, c.width / unit);
                }
            }
        }
        let mut soles = Vec::new();
        if let Some([u, v]) = paw {
            let size = crate::kiln::PAW;
            let mid = (v * 0.986 + 0.014) * s;
            let more = size * 1.2 / self.tall * s;
            for y in (mid - more).max(5.0) as usize..((mid + more) as usize).min(SIZE) {
                let wide = self.round[y] * self.tall;
                let reach = (size * 1.2 / wide * s) as i32;
                for x in -reach..=reach {
                    let d = crate::kiln::paw(x as f32 / s * wide / size, (y as f32 - mid) / s * self.tall / size);
                    let i = y * SIZE + ((u * s) as i32 + x).rem_euclid(SIZE as i32) as usize;
                    // It presses flat whatever was carved there.
                    h[i] = h[i] * (1.0 - d) - 0.0085 * d;
                    soles.push((i, d));
                }
            }
        }
        for y in 1..SIZE - 1 {
            let (dx, dy) = (self.round[y] / s * 0.5, 0.5 / s);
            for x in 0..SIZE {
                let at = |x: usize, y: usize| h[y * SIZE + x % SIZE];
                let (l, r, d, u) = (at(x + SIZE - 1, y), at(x + 1, y), at(x, y - 1), at(x, y + 1));
                // Slopes of a vase half a metre high.
                let slope = |a: f32, b: f32, w: f32| (128.0 + ((a - b) / (w * 4.0 * 0.45) * 0.75).clamp(-1.0, 1.0) * 127.0) as u8;
                let near = (at(x + SIZE - 5, y) + at(x + 5, y) + at(x, y.saturating_sub(5)) + at(x, (y + 5).min(SIZE - 1))) * 0.25;
                let deep = ((near - at(x, y)) / 0.0035).clamp(-1.0, 1.0);
                self.carved[(y * SIZE + x) * 4..][..4].copy_from_slice(&[slope(l, r, dx), slope(d, u, dy), (deep.max(0.0) * 205.0) as u8, ((-deep).max(0.0) * 255.0) as u8]);
            }
        }
        // Less light comes to the bottom of it.
        for (i, d) in soles { let b = &mut self.carved[i * 4 + 2]; *b = (*b).max((d * 170.0) as u8); }
    }

    fn line(&mut self, rgb: [f32; 3], size: f32, a: [f32; 2], b: [f32; 2], y0: usize, y1: usize) {
        let s = SIZE as f32;
        let lo = (((a[1].min(b[1]) - size) * s - 1.0).max(5.0) as usize).max(y0);
        let hi = (((a[1].max(b[1]) + size) * s + 2.0).max(0.0) as usize).min(y1);
        for y in lo..hi {
            // Sizes are parts of the height, around the vase they are narrower.
            let k = self.round[y];
            let v = y as f32 / s;
            let (from, to) = ((a[0].min(b[0]) - size / k) * s - 1.0, (a[0].max(b[0]) + size / k) * s + 1.0);
            for x in from.floor() as i32..=(to.ceil() as i32).min(from as i32 + SIZE as i32) {
                let d = seg(x as f32 / s * k, v, [a[0] * k, a[1]], [b[0] * k, b[1]]) - size;
                let c = step(d, 1.6 / s * k.max(1.0));
                if c > 0.0 {
                    let x = x.rem_euclid(SIZE as i32) as usize;
                    blend(&mut self.px[(y * SIZE + x) * 4..][..4], rgb, c);
                }
            }
        }
        if lo < hi { self.touch(lo, hi); }
    }
}

impl Default for Canvas {
    fn default() -> Self {
        Canvas::new()
    }
}

fn blend(q: &mut [u8], rgb: [f32; 3], a: f32) {
    if a <= 0.003 { return }
    let under = q[3] as f32 / 255.0;
    let all = a + under * (1.0 - a);
    for i in 0..3 {
        q[i] = ((rgb[i] * 255.0 * a + q[i] as f32 * under * (1.0 - a)) / all) as u8;
    }
    q[3] = (all * 255.0) as u8;
}

impl Coat {
    /// These colours with only a part of the patterns: `k` from none to all, one after the other.
    pub fn grown(&self, k: f32) -> Coat {
        let n = self.layers.iter().filter(|l| !l.zone()).count() as f32;
        let mut i = 0.0;
        let layers = self.layers.iter().filter_map(|l| {
            if l.zone() { return Some(l.clone()) }
            // Each begins while the one before is still on its way.
            let long = 1.0 / (1.0 + (n - 1.0) * 0.5);
            let t = ((k - i * 0.5 * long) / long).clamp(0.0, 1.0);
            i += 1.0;
            (t > 0.0).then(|| l.grown(t * t * (3.0 - 2.0 * t)))
        }).collect();
        Coat { layers, ..self.clone() }
    }

    /// Colours only from what is owned.
    pub fn random(rng: &mut Rng, pigments: &[u8], patterns: &[u8], finishes: &[u8], tattoos: &[u8], level: u32) -> Coat {
        let base = Hue::new(rng.pick(pigments));
        let mut c = Coat { base: Some(base), finish: rng.pick(finishes), ..Coat::default() };
        let other = |rng: &mut Rng, from: Hue| {
            let far: Vec<u8> = pigments.iter().copied().filter(|p| Hue::new(*p).distance(from) > 0.22).collect();
            Hue::new(if far.is_empty() { rng.pick(pigments) } else { rng.pick(&far) })
        };
        c.accent = Some(other(rng, base));
        if level > 2 && rng.chance(0.25) { c.fade = Some(other(rng, base)); }
        let n = if level == 0 { 1 } else { 1 + rng.below(2 + (level > 3) as usize) };
        let mut at = rng.range(0.22, 0.4);
        if level > 0 && rng.chance(0.45) {
            // A part of its own colour: the foot, the neck or a belt.
            let (from, to) = rng.pick(&[(0.0, 0.22), (0.0, 0.34), (0.78, 1.0), (0.66, 1.0), (0.42, 0.62)]);
            c.layers.push(Layer::Zone { hue: other(rng, base), from, to, soft: rng.pick(&[0.0, 0.0, 0.5]) });
        }
        for _ in 0..n {
            let pattern = rng.pick(patterns);
            let width = if pattern < 2 { rng.range(0.05, 0.12) } else { rng.range(0.10, 0.2) };
            c.layers.push(Layer::Band { pattern, hue: other(rng, base), at, width, count: rng.pick(&[8, 10, 12, 16]) });
            at += rng.range(0.2, 0.3);
        }
        if level > 1 && !tattoos.is_empty() && rng.chance(0.4) {
            c.layers.retain(|l| !matches!(l, Layer::Band { at, .. } if (0.36..0.72).contains(at)));
            c.layers.push(Layer::Tattoo { kind: rng.pick(tattoos), hue: other(rng, base), at: [rng.unit(), 0.54], size: rng.range(0.26, 0.38), turn: 0.0, times: rng.pick(&[1, 2, 3, 4]) });
        }
        c
    }

    /// The plain colour at a height, with fade and zones, or none for bare clay.
    pub fn tone(&self, v: f32) -> Option<[f32; 3]> {
        let mix = |a: [f32; 3], b: [f32; 3], k: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k);
        let mut c = self.base.map(Hue::rgb);
        if let Some(f) = self.fade {
            let t = ((0.75 - v) / 0.6).clamp(0.0, 1.0);
            let k = t * t * (3.0 - 2.0 * t);
            c = match c { Some(b) => Some(mix(b, f.rgb(), k)), None => (k > 0.5).then(|| f.rgb()) };
        }
        for l in &self.layers {
            if let Layer::Zone { hue, from, to, soft } = l {
                let k = zone_at(v, *from, *to, *soft);
                c = match c { Some(b) => Some(mix(b, hue.rgb(), k)), None => (k > 0.5).then(|| hue.rgb()) };
            }
        }
        c
    }

    pub fn effort(&self) -> f32 {
        let mut e = 0.0;
        if self.base.is_some() { e += 0.25; }
        if self.fade.is_some() { e += 0.15; }
        e += [0.0, 0.05, 0.15, 0.25, 0.2, 0.3, 0.4][self.finish as usize % FINISHES];
        let bands = self.layers.iter().filter(|l| matches!(l, Layer::Band { .. })).count();
        let points: usize = self.layers.iter().map(|l| if let Layer::Stroke { points, .. } = l { points.len() } else { 0 }).sum();
        let zones = self.layers.iter().filter(|l| l.zone()).count();
        let tattoos = self.layers.iter().filter(|l| matches!(l, Layer::Tattoo { .. })).count();
        e + (zones as f32 * 0.12).min(0.4) + (tattoos as f32 * 0.25).min(0.8) + (bands as f32 * 0.22).min(0.9) + (points as f32 / 300.0).min(0.6)
    }
}
