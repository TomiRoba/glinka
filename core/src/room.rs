//! The two places to work at, a glade among spruces and the workshop, and the hall of the auction, built from patches. The same patches
//! are drawn by the game and lit ahead of time by `tools/bake`.

use glam::{vec2, vec3, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mat { Tile, Plank, Trim, Plaster, Wall, Paint, Kiln, Soot, Metal, Wood, Pot(u8), Leaf(u8), Head, Window, Lamp, Fire, Ground, Bark, Rings, Moss, Sage, Cloth, Gold, Globe }

/// Which picture gives a surface its relief.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Skin { Tile, Plaster, Wood, Wall, Ground, Bark }

/// Which sources shine.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Light { Day, Night }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place { Meadow, Workshop, Hall }

impl Mat {
    pub fn albedo(self) -> Vec3 {
        match self {
            Mat::Tile => vec3(0.76, 0.70, 0.58),
            Mat::Plank => vec3(0.58, 0.42, 0.28),
            Mat::Trim => vec3(0.06, 0.21, 0.19),
            Mat::Plaster => vec3(0.86, 0.81, 0.73),
            Mat::Wall => vec3(0.88, 0.85, 0.80),
            Mat::Paint => vec3(0.74, 0.70, 0.62),
            Mat::Kiln => vec3(0.62, 0.36, 0.25),
            Mat::Soot => vec3(0.24, 0.15, 0.11),
            Mat::Metal => vec3(0.20, 0.20, 0.19),
            Mat::Wood => vec3(0.52, 0.36, 0.23),
            Mat::Pot(k) => POTS[k as usize % POTS.len()],
            Mat::Leaf(k) => [vec3(0.12, 0.24, 0.07), vec3(0.17, 0.30, 0.09), vec3(0.09, 0.19, 0.08), vec3(0.72, 0.16, 0.12), vec3(0.85, 0.80, 0.74)][k as usize % 5],
            Mat::Head => vec3(0.45, 0.33, 0.24),
            Mat::Ground => vec3(0.085, 0.080, 0.032),
            Mat::Bark => vec3(0.36, 0.26, 0.19),
            Mat::Rings => vec3(0.66, 0.50, 0.33),
            Mat::Moss => vec3(0.155, 0.215, 0.050),
            Mat::Sage => vec3(0.46, 0.56, 0.49),
            Mat::Cloth => vec3(0.42, 0.075, 0.075),
            Mat::Gold => vec3(0.72, 0.50, 0.20),
            Mat::Window | Mat::Lamp | Mat::Fire | Mat::Globe => vec3(0.8, 0.8, 0.78),
        }
    }
    pub fn gloss(self) -> f32 {
        match self {
            Mat::Tile => 0.55, Mat::Plank => 0.5, Mat::Trim => 0.95, Mat::Metal => 0.7, Mat::Pot(1 | 5 | 6) => 0.9, Mat::Pot(3) => 0.7, Mat::Pot(_) => 0.35, Mat::Leaf(_) => 0.25, Mat::Wood => 0.25, Mat::Gold => 0.8,
            _ => 0.0,
        }
    }
    /// Metres per repetition of the relief: 8 tiles or 4 planks.
    pub fn repeat(self) -> f32 {
        match self {
            Mat::Tile => 1.2, Mat::Trim => 0.6, Mat::Plank => 0.64, _ => 1.0,
        }
    }
    pub fn skin(self) -> Skin {
        match self {
            Mat::Tile | Mat::Trim | Mat::Kiln => Skin::Tile,
            Mat::Plank | Mat::Wood | Mat::Rings => Skin::Wood,
            Mat::Ground => Skin::Ground,
            Mat::Bark => Skin::Bark,
            Mat::Wall => Skin::Wall,
            _ => Skin::Plaster,
        }
    }
    pub fn emission(self, l: Light) -> Vec3 {
        match (l, self) {
            (Light::Day, Mat::Window) => vec3(9.5, 9.6, 9.0),
            (Light::Night, Mat::Window) => vec3(0.10, 0.17, 0.30),
            (Light::Day, Mat::Globe) => vec3(29.0, 25.5, 20.5),
            (Light::Night, Mat::Globe) => vec3(27.0, 17.5, 9.0),
            (Light::Night, Mat::Lamp) => vec3(75.0, 44.0, 20.0),
            _ => Vec3::ZERO,
        }
    }
    /// Small sources which rays would hardly ever find by accident.
    pub fn aimed(self) -> bool {
        matches!(self, Mat::Lamp | Mat::Globe)
    }
}

/// Towards the morning sun, and its strength.
pub const SUN: Vec3 = Vec3::new(-1.0, 0.44, -0.27);
pub const SUN_COLOR: Vec3 = Vec3::new(9.5, 7.4, 5.0);
/// Largest brightness a texel can hold; stored as the square root.
pub const RANGE: f32 = 4.0;
pub const LIGHTMAP: usize = 1024;

/// Glazes and clays of the pots which stand around.
pub const POTS: [Vec3; 9] = [
    Vec3::new(0.62, 0.32, 0.20), Vec3::new(0.10, 0.27, 0.25), Vec3::new(0.80, 0.74, 0.62), Vec3::new(0.70, 0.45, 0.16),
    Vec3::new(0.30, 0.17, 0.12), Vec3::new(0.12, 0.20, 0.34), Vec3::new(0.36, 0.50, 0.44), Vec3::new(0.72, 0.52, 0.38), Vec3::new(0.10, 0.09, 0.085),
];

pub const HALF: f32 = 3.4;
pub const FRONT: f32 = 3.6;
pub const BACK: f32 = -3.4;
pub const TOP: f32 = 3.1;
/// Middle of the windows in the left wall, along z; their middle height and half of their size.
pub const WINDOWS: [f32; 2] = [-0.92, 1.64];
pub const WINDOW: [f32; 3] = [1.85, 0.62, 0.95];
pub const LAMPS: [Vec3; 3] = [Vec3::new(-1.0, 2.2, -1.75), Vec3::new(1.15, 2.2, -1.75), Vec3::new(0.35, 2.35, 1.9)];
/// Where the vase stands.
pub const TABLE: f32 = 0.84;
/// Top of the turning head.
pub const HEAD: f32 = TABLE;
pub const KILN: Vec3 = Vec3::new(2.62, 0.86, 1.05);
/// The fallen tree a cat can walk on: height of its back, and depth.
pub const LOG: [f32; 2] = [0.50, -1.72];
/// Bulbs on a string between the trees.
pub fn bulbs() -> impl Iterator<Item = Vec3> {
    (0..13).map(|i| { let t = (i as f32 + 0.5) / 13.0 * 2.0 - 1.0; vec3(t * 2.6, 2.06 + 0.38 * t * t, -1.57) })
}
/// Where the hall of the auction ends, how high it is, and its door: half the width and the height.
pub const HALL_BACK: f32 = -4.5;
pub const HALL_TOP: f32 = 3.9;
pub const DOOR: [f32; 2] = [0.62, 2.95];
/// Lights of the hall: two chandeliers, one at each side of the door, and one behind it.
pub fn globes() -> impl Iterator<Item = (Vec3, f32)> {
    let ring = |m: Vec3| (0..8).map(move |i| { let a = TAU * (i as f32 + 0.5) / 8.0; (m + vec3(a.sin(), 0.0, a.cos()) * 0.36, 0.052) });
    let door = [-0.86, 0.86].map(|x| (vec3(x, 2.30, HALL_BACK + 0.13), 0.060));
    ring(vec3(0.0, 2.68, -2.2)).chain(ring(vec3(0.0, 2.9, 1.5))).chain(door).chain([(vec3(0.0, 2.75, HALL_BACK - 1.2), 0.10)])
}
/// Centres of the baked reflections.
pub const VIEW_VASE: Vec3 = Vec3::new(0.0, 1.2, 0.0);
pub const VIEW_ROOM: Vec3 = Vec3::new(0.0, 1.4, -1.2);

pub struct Patch {
    pub mat: Mat,
    pub nu: usize,
    pub nv: usize,
    pub p: Vec<Vec3>,
    pub n: Vec<Vec3>,
    /// Position on the surface in metres, for the tiles.
    pub t: Vec<Vec2>,
    /// Stands in front, where the picture is sharp.
    pub near: bool,
    /// Place in the light map: x, y, width, height.
    pub map: [usize; 4],
}

impl Patch {
    pub fn at(&self, u: f32, v: f32) -> (Vec3, Vec3, Vec2) {
        let (x, y) = (u.clamp(0.0, 1.0) * self.nu as f32, v.clamp(0.0, 1.0) * self.nv as f32);
        let (i, j) = ((x as usize).min(self.nu - 1), (y as usize).min(self.nv - 1));
        let (a, b) = (x - i as f32, y - j as f32);
        let w = self.nu + 1;
        let k = [j * w + i, j * w + i + 1, (j + 1) * w + i, (j + 1) * w + i + 1];
        let f = [(1.0 - a) * (1.0 - b), a * (1.0 - b), (1.0 - a) * b, a * b];
        let mut r = (Vec3::ZERO, Vec3::ZERO, Vec2::ZERO);
        for q in 0..4 {
            r.0 += self.p[k[q]] * f[q];
            r.1 += self.n[k[q]] * f[q];
            r.2 += self.t[k[q]] * f[q];
        }
        (r.0, r.1.normalize_or(Vec3::Y), r.2)
    }
}

const JUG: &[(f32, f32)] = &[(0.13, 0.0), (0.24, 0.12), (0.30, 0.32), (0.27, 0.52), (0.15, 0.68), (0.10, 0.76), (0.11, 0.84), (0.15, 0.88), (0.13, 0.88), (0.08, 0.76), (0.0, 0.7)];
const BOWL: &[(f32, f32)] = &[(0.16, 0.0), (0.30, 0.10), (0.36, 0.26), (0.30, 0.42), (0.20, 0.50), (0.22, 0.55), (0.19, 0.55), (0.17, 0.5), (0.0, 0.45)];
const TALL: &[(f32, f32)] = &[(0.12, 0.0), (0.16, 0.2), (0.24, 0.5), (0.26, 0.72), (0.18, 0.88), (0.09, 0.96), (0.09, 1.05), (0.13, 1.1), (0.11, 1.1), (0.07, 1.0), (0.0, 0.95)];
const CUP: &[(f32, f32)] = &[(0.18, 0.0), (0.24, 0.05), (0.27, 0.28), (0.28, 0.55), (0.25, 0.55), (0.23, 0.3), (0.18, 0.1), (0.0, 0.08)];
const URN: &[(f32, f32)] = &[(0.16, 0.0), (0.30, 0.2), (0.33, 0.45), (0.2, 0.75), (0.13, 0.9), (0.18, 1.0), (0.15, 1.0), (0.0, 0.85)];

pub struct Room {
    pub patches: Vec<Patch>,
}

fn arch(w: f32, h: f32, n: usize) -> Vec<Vec2> {
    // From the lower left corner over the top to the lower right.
    let r = w * 0.5;
    let spring = h - r;
    let mut o = vec![vec2(-r, 0.0), vec2(-r, spring * 0.5)];
    o.extend((0..=n).map(|i| {
        let a = PI * (1.0 - i as f32 / n as f32);
        vec2(a.cos() * r, spring + a.sin() * r)
    }));
    o.extend([vec2(r, spring * 0.5), vec2(r, 0.0)]);
    o
}

impl Room {
    fn grid(&mut self, mat: Mat, nu: usize, nv: usize, density: f32, f: impl Fn(usize, usize) -> (Vec3, Vec2)) {
        let mut p = Vec::new();
        let mut t = Vec::new();
        for j in 0..=nv {
            for i in 0..=nu {
                let (a, b) = f(i, j);
                p.push(a);
                t.push(b);
            }
        }
        let w = nu + 1;
        let mut n = vec![Vec3::ZERO; p.len()];
        for j in 0..nv {
            for i in 0..nu {
                let k = [j * w + i, j * w + i + 1, (j + 1) * w + i, (j + 1) * w + i + 1];
                let m = (p[k[3]] - p[k[0]]).cross(p[k[2]] - p[k[1]]);
                k.iter().for_each(|&k| n[k] += m);
            }
        }
        // Closed rings share the normals of their seam.
        for j in 0..=nv {
            let (a, b) = (j * w, j * w + nu);
            if p[a].distance(p[b]) < 1e-4 {
                let m = n[a] + n[b];
                (n[a], n[b]) = (m, m);
            }
        }
        n.iter_mut().for_each(|n| *n = n.normalize_or(Vec3::Y));
        let side = |f: &dyn Fn(usize) -> f32, m: usize| (0..m).map(f).fold(0.0f32, f32::max);
        let lu = side(&|j| (0..nu).map(|i| p[j * w + i].distance(p[j * w + i + 1])).sum(), nv + 1);
        let lv = side(&|i| (0..nv).map(|j| p[j * w + i].distance(p[(j + 1) * w + i])).sum(), nu + 1);
        let size = |l: f32| ((l * density).ceil() as usize).clamp(4, 500);
        if mat == Mat::Wood {
            // Each piece is cut from one plank, with the grain along it.
            let plank = (self.patches.len() % 4) as f32 * 0.25;
            let long = lu > lv;
            for (k, t) in t.iter_mut().enumerate() {
                let (a, b) = ((k % w) as f32 / nu as f32, (k / w) as f32 / nv as f32);
                let (a, b, wide, len) = if long { (b, a, lv, lu) } else { (a, b, lu, lv) };
                *t = vec2(plank + 0.02 + a * 0.21 * (wide / 0.16).min(1.0), plank * 1.7 + 0.03 + b * len * 0.4);
            }
        }
        self.patches.push(Patch { mat, nu, nv, p, n, t, near: false, map: [0, 0, size(lu), size(lv)] });
    }

    /// Flat rectangle, seen from the side of a x b.
    fn quad(&mut self, mat: Mat, o: Vec3, a: Vec3, b: Vec3, density: f32) {
        let (la, lb) = (a.length(), b.length());
        let (nu, nv) = ((la / 1.0).ceil() as usize, (lb / 1.0).ceil() as usize);
        // Keeps the joints of neighbours in line.
        let along = |v: Vec3, l: f32| o.dot(v / l);
        self.grid(mat, nu, nv, density, |i, j| {
            let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
            (o + a * u + b * v, vec2(along(a, la) + la * u, along(b, lb) + lb * v))
        });
    }

    fn solid(&mut self, mat: Mat, lo: Vec3, hi: Vec3, density: f32) {
        let s = hi - lo;
        let (x, y, z) = (Vec3::X * s.x, Vec3::Y * s.y, Vec3::Z * s.z);
        self.quad(mat, lo + z, x, y, density);
        self.quad(mat, lo + x, -x, y, density);
        self.quad(mat, lo + x + z, -z, y, density);
        self.quad(mat, lo, z, y, density);
        self.quad(mat, lo + y + z, x, -z, density);
        self.quad(mat, lo, x, z, density);
    }

    /// Turned body around the vertical through `c`: radius and height of each ring, outside is right of the way up.
    fn turned(&mut self, mat: Mat, c: Vec3, rings: &[(f32, f32)], n: usize, density: f32) {
        let mut way = vec![0.0];
        for w in rings.windows(2) {
            way.push(way[way.len() - 1] + vec2(w[1].0 - w[0].0, w[1].1 - w[0].1).length());
        }
        let r = rings.iter().map(|r| r.0).fold(0.0, f32::max);
        let disc = mat == Mat::Wood;
        let mat = if disc { Mat::Plank } else { mat };
        // A whole number of tiles or planks around.
        let unit = mat.repeat() / if mat == Mat::Plank { 4.0 } else { 8.0 };
        let around = ((TAU * r / unit).round().max(1.0)) * unit;
        self.grid(mat, n, rings.len() - 1, density, |i, j| {
            // The seam looks at the wall.
            let a = TAU * i as f32 / n as f32 + PI;
            let (r, y) = rings[j];
            let p = vec3(r * a.sin(), y, r * a.cos());
            // Round boards are cut from planks glued side by side.
            (c + p, if disc { vec2(p.x + 0.08, p.z + p.y) } else { vec2(around * i as f32 / n as f32, way[j]) })
        });
    }

    /// Wall `w` by `h` with an arched hole, its reveal, and what is behind. `o` is the middle of the lower edge.
    fn bay(&mut self, mat: Mat, reveal: Mat, behind: Option<Mat>, o: Vec3, right: Vec3, w: f32, h: f32, hole: (f32, f32), sill: f32, depth: f32, density: f32) {
        let up = Vec3::Y;
        let out = right.cross(up);
        let edge = arch(hole.0, hole.1, 16);
        let r = hole.0 * 0.5;
        let spring = hole.1 - r;
        let top = h - sill;
        let corner = ((top - spring) / (w * 0.5)).atan();
        let m = edge.len();
        // The corners of the wall are at two of the points, the others spread between them.
        let outer: Vec<Vec2> = (0..m).map(|i| {
            if i < 2 { return vec2(-w * 0.5, edge[i].y) }
            if i >= m - 2 { return vec2(w * 0.5, edge[i].y) }
            let k = (i - 2) as f32 / 16.0;
            let a = if k <= 0.25 { PI - corner * k * 4.0 } else if k >= 0.75 { corner * (1.0 - k) * 4.0 } else { PI - corner - (PI - 2.0 * corner) * (k - 0.25) * 2.0 };
            let d = vec2(a.cos(), a.sin());
            let t = (w * 0.5 / d.x.abs().max(1e-5)).min((top - spring) / d.y.max(1e-5));
            vec2(0.0, spring) + d * t
        }).collect();
        let base = o + up * sill;
        let place = |q: Vec2| (base + right * q.x + up * q.y, vec2(o.dot(right) + q.x, base.y + q.y));
        self.grid(mat, m - 1, 2, density, |i, j| place(edge[i].lerp(outer[i], j as f32 * 0.5)));
        if sill > 0.0 {
            self.quad(mat, o - right * w * 0.5, right * w, up * sill, density);
            self.quad(reveal, base - right * r, right * hole.0, -out * depth, density);
        } else {
            self.quad(reveal, base - right * r, right * hole.0, -out * depth, density);
        }
        let mut way = vec![0.0f32];
        for i in 1..m {
            way.push(way[i - 1] + edge[i].distance(edge[i - 1]));
        }
        self.grid(reveal, m - 1, 1, density, |i, j| (place(edge[i]).0 - out * depth * (1.0 - j as f32), vec2(way[i], j as f32 * depth)));
        if let Some(b) = behind {
            let deep = base - out * depth;
            self.grid(b, m - 1, 1, 14.0, |i, j| {
                let q = edge[i];
                let q = if j == 0 { q } else { vec2(0.0, q.y.min(spring)) };
                (deep + right * q.x + up * q.y, q)
            });
            // The fan above faces the room like the wall does.
            let p = self.patches.last_mut().unwrap();
            p.n.iter_mut().for_each(|n| *n = out);
        }
    }

    /// A pot turned from a few rings, rounded between them. `bands` are glazes, each up to a part of the height.
    fn pot(&mut self, at: Vec3, k: f32, rings: &[(f32, f32)], bands: &[(f32, u8)], handles: u8, n: usize, density: f32) {
        let mut fine: Vec<(f32, f32)> = Vec::new();
        for i in 0..rings.len() - 1 {
            let g = |j: isize| { let q = rings[(i as isize + j).clamp(0, rings.len() as isize - 1) as usize]; vec2(q.0, q.1) };
            let (a, b, c, d) = (g(-1), g(0), g(1), g(2));
            for s in 0..5 {
                let t = s as f32 / 5.0;
                let q = 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
                fine.push((q.x.max(0.0) * k, q.y * k));
            }
        }
        fine.push((rings[rings.len() - 1].0 * k, rings[rings.len() - 1].1 * k));
        // Outside up to the rim in bands, the inside in the colour of the last one.
        let top = (0..fine.len()).max_by(|a, b| fine[*a].1.total_cmp(&fine[*b].1)).unwrap();
        let high = fine[top].1;
        let mut from = 0;
        for (i, (to, kind)) in bands.iter().enumerate() {
            let last = i + 1 == bands.len();
            let mut part = fine[from..=if last { fine.len() - 1 } else { (from..=top).find(|&j| fine[j].1 >= to * high).unwrap_or(top) }].to_vec();
            if !last {
                // Cuts the wall exactly where the glaze ends.
                let j = from + part.len() - 1;
                let (a, b) = (fine[j - 1], fine[j]);
                let t = ((to * high - a.1) / (b.1 - a.1)).clamp(0.05, 1.0);
                let cut = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                *part.last_mut().unwrap() = cut;
                fine[j - 1] = cut;
                from = j - 1;
            }
            self.turned(Mat::Pot(*kind), at, &part, n, density);
        }
        // Handles from the shoulder to the neck.
        let wall = |v: f32| { let y = v * high; fine[..=top].windows(2).find(|w| w[1].1 >= y).map_or(fine[top].0, |w| w[0].0 + (w[1].0 - w[0].0) * ((y - w[0].1) / (w[1].1 - w[0].1).max(1e-5)).clamp(0.0, 1.0)) };
        for h in 0..handles {
            let a = 0.35 + PI * h as f32;
            let d = vec3(a.cos(), 0.0, a.sin());
            let (lo, hi) = (0.58, 0.90);
            let way: Vec<Vec3> = (0..=10).map(|i| {
                let t = i as f32 / 10.0;
                let r = wall(lo) + (wall(hi) - wall(lo)) * t + 0.30 * k * (t * PI).sin().powf(0.7) * 0.55;
                at + d * (r - 0.004) + Vec3::Y * high * (lo + (hi - lo) * t)
            }).collect();
            self.pipe(Mat::Pot(bands[bands.len() - 1].1), &way, 0.030 * k, 7, density);
        }
    }

    /// Round bar along a line.
    fn pipe(&mut self, mat: Mat, way: &[Vec3], r: f32, n: usize, density: f32) {
        self.grid(mat, n, way.len() - 1, density, |i, j| {
            let t = (way[(j + 1).min(way.len() - 1)] - way[j.saturating_sub(1)]).normalize();
            let s = if t.y.abs() > 0.95 { Vec3::X } else { t.cross(Vec3::Y).normalize() };
            let o = s.cross(t);
            let a = -TAU * (i % n) as f32 / n as f32;
            (way[j] + (s * a.cos() + o * a.sin()) * r, vec2(i as f32 * 0.01, j as f32 * 0.03))
        });
    }

    /// Leaves which grow out of a pot and bow to all sides.
    fn plant(&mut self, at: Vec3, size: f32, leaves: usize, bloom: Option<u8>, seed: u64) {
        let mut r = crate::rng::Rng::new(seed);
        for i in 0..leaves {
            let a = i as f32 * 2.4 + r.range(-0.3, 0.3);
            let up = 1.0 - i as f32 / leaves as f32;
            let d = vec3(a.cos(), 0.0, a.sin());
            let side = vec3(-a.sin(), 0.0, a.cos());
            let long = size * r.range(0.7, 1.1);
            let rise = 0.35 + 1.0 * up;
            let wide = size * r.range(0.10, 0.16);
            let droop = r.range(0.5, 1.0) * (1.2 - up * 0.7);
            let line = |t: f32| at + d * long * t * (1.0 - 0.45 * up) + Vec3::Y * long * (rise * t - droop * t * t);
            self.grid(Mat::Leaf(r.below(3) as u8), 2, 4, 22.0, |x, y| {
                let t = y as f32 / 4.0;
                let w = wide * (t * 0.94 + 0.05).powf(0.6) * (1.0 - t).max(0.0).powf(0.55) * 1.9;
                let s = x as f32 - 1.0;
                (line(t) + side * s * w + Vec3::Y * s.abs() * w * 0.35, vec2(x as f32 * 0.1, t))
            });
            if let (Some(k), true) = (bloom, i % 3 == 0) {
                let q = line(0.95) + Vec3::Y * size * 0.16;
                self.turned(Mat::Leaf(k), q, &[(0.0, 0.0), (size * 0.07, size * 0.02), (size * 0.10, size * 0.08), (size * 0.05, size * 0.10), (0.0, size * 0.07)], 8, 30.0);
            }
        }
    }

    /// Bars of a window and the board under it.
    fn frame(&mut self, o: Vec3, right: Vec3, w: f32, sill: f32, h: f32) {
        let out = right.cross(Vec3::Y);
        let mut bar = |a: Vec3, b: Vec3, m: Mat| self.solid(m, a.min(b), a.max(b), 40.0);
        let base = o + Vec3::Y * sill - out * 0.16;
        let t = 0.022;
        bar(base - right * t - out * t, base + right * t + out * t + Vec3::Y * h, Mat::Paint);
        for k in [0.36, 0.7] {
            let y = Vec3::Y * h * k;
            bar(base + y - right * w * 0.5 - out * 0.018 - Vec3::Y * t, base + y + right * w * 0.5 + out * 0.018 + Vec3::Y * t, Mat::Paint);
        }
        bar(o + Vec3::Y * (sill - 0.045) - right * (w * 0.5 + 0.08) - out * 0.02, o + Vec3::Y * (sill + 0.004) + right * (w * 0.5 + 0.08) + out * 0.10, Mat::Wood);
    }

    pub fn new(place: Place) -> Room {
        let mut r = Room { patches: Vec::new() };
        match place { Place::Meadow => r.glade(), Place::Workshop => r.workshop(), Place::Hall => r.hall() }
        let from = r.patches.len();
        if place == Place::Hall { r.plinth() } else { r.stand() }
        r.patches[from..].iter_mut().for_each(|p| p.near = true);
        r.pack();
        r
    }

    /// The wheel on its wooden stand. The head turns, so it is only here to throw its shadow.
    fn stand(&mut self) {
        let o = Vec3::ZERO;
        self.turned(Mat::Plank, o, &[(0.385, 0.0), (0.375, 0.25), (0.37, 0.5), (0.37, 0.75)], 48, 80.0);
        for y in [0.10, 0.62] { self.turned(Mat::Metal, o, &[(0.375, y - 0.005), (0.389, y), (0.387, y + 0.045), (0.37, y + 0.05)], 48, 60.0); }
        // A wooden top with a raised edge which catches the water.
        self.turned(Mat::Wood, o, &[(0.37, 0.730), (0.425, 0.736), (0.434, 0.760), (0.432, 0.785), (0.420, 0.792), (0.408, 0.785), (0.404, 0.772), (0.2, 0.770)], 56, 80.0);
        self.turned(Mat::Metal, o, &[(0.10, 0.768), (0.10, HEAD - 0.03)], 20, 40.0);
        self.turned(Mat::Head, o, &[(0.10, HEAD - 0.034), (0.300, HEAD - 0.034), (0.310, HEAD - 0.02), (0.310, HEAD - 0.006), (0.1, HEAD - 0.004)], 32, 24.0);
    }

    /// A sawn stump with roots: bark around, rings on top.
    fn stump(&mut self, at: Vec3, r: f32, h: f32, seed: u64) {
        let mut g = crate::rng::Rng::new(seed);
        let w: Vec<(f32, f32)> = (0..4).map(|_| (g.unit() * TAU, g.range(0.5, 1.0))).collect();
        let round = move |a: f32| 1.0 + 0.035 * w[0].1 * (a * 2.0 + w[0].0).sin() + 0.03 * w[1].1 * (a * 3.0 + w[1].0).sin() + 0.015 * (a * 7.0 + w[2].0).sin();
        let roots = move |a: f32| 0.55 + 0.45 * (a * 5.0 + seed as f32).sin();
        let n = 48;
        self.grid(Mat::Bark, n, 9, 60.0, |i, j| {
            let a = TAU * (i % n) as f32 / n as f32 + PI;
            let t = j as f32 / 9.0;
            let q = r * (round(a) + 0.55 * roots(a) * (-t * h / 0.07).exp());
            (at + vec3(q * a.sin(), h * t, q * a.cos()), vec2(i as f32 / n as f32 * (TAU * r / 0.5).round().max(1.0) * 0.5, h * t))
        });
        self.grid(Mat::Rings, n, 4, 80.0, |i, j| {
            let a = TAU * (i % n) as f32 / n as f32 + PI;
            let t = 1.0 - j as f32 / 4.0;
            let q = r * round(a) * t;
            // Around the middle the grain of a plank becomes rings.
            (at + vec3(q * a.sin(), h + 0.002 * (1.0 - t), q * a.cos()), vec2(0.03 + 0.19 * t, 0.10 + 0.05 * (a * 2.0).sin()))
        });
    }

    /// A cushion of moss over a round stem along x.
    fn moss(&mut self, x: [f32; 2], m: Vec2, r: f32, turn: f32, wide: f32, seed: u64) {
        let mut g = crate::rng::Rng::new(seed);
        let w: Vec<f32> = (0..6).map(|_| g.unit() * TAU).collect();
        self.grid(Mat::Moss, 34, 10, 40.0, |i, j| {
            let (u, v) = (i as f32 / 34.0, j as f32 / 10.0 * 2.0 - 1.0);
            let end = (4.0 * u * (1.0 - u)).max(0.0).powf(0.35);
            let edge = wide * end * (0.75 + 0.18 * (u * 11.0 + w[0]).sin() + 0.12 * (u * 27.0 + w[1]).sin());
            let a = turn + v * edge;
            let lift = 0.014 * (1.0 - v * v * v * v) * end - 0.004 + 0.004 * (u * 60.0 + w[2]).sin() * (v * 9.0 + w[3]).cos() * (1.0 - v * v);
            let q = r + lift;
            (vec3(x[0] + (x[1] - x[0]) * u, m.x + q * a.cos(), m.y - q * a.sin()), vec2(u * (x[1] - x[0]) * 2.5, v * edge * r * 2.5))
        });
    }

    fn mushroom(&mut self, at: Vec3, k: f32) {
        self.turned(Mat::Leaf(4), at, &[(0.20 * k, 0.0), (0.15 * k, 0.4 * k), (0.14 * k, 0.9 * k)], 10, 40.0);
        self.turned(Mat::Kiln, at + Vec3::Y * 0.85 * k, &[(0.10 * k, 0.02 * k), (0.50 * k, -0.04 * k), (0.52 * k, 0.03 * k), (0.42 * k, 0.24 * k), (0.22 * k, 0.36 * k), (0.0, 0.40 * k)], 14, 40.0);
    }

    /// In the middle of the forest: moss, a fallen tree, stumps which serve as tables.
    fn glade(&mut self) {
        let r = self;
        // The game shows the painted ground on it.
        r.grid(Mat::Ground, 24, 18, 44.0, |i, j| (vec3(-3.9 + 7.8 * i as f32 / 24.0, 0.0, 1.0 - 4.0 * j as f32 / 18.0), vec2(i as f32, j as f32)));
        let [ly, lz] = LOG;
        let thick = 0.25;
        let m = vec2(ly - thick, lz);
        let n = 30;
        r.grid(Mat::Bark, n, 60, 46.0, |i, j| {
            let a = -TAU * (i % n) as f32 / n as f32 + PI;
            let x = -4.6 + 9.2 * j as f32 / 60.0;
            let q = thick * (1.0 + 0.02 * (a * 3.0 + x * 1.3).sin() * (1.0 - a.cos()) + 0.012 * (x * 5.0 + a * 2.0).sin() * (1.0 - a.cos()));
            (vec3(x, m.x + q * a.cos(), m.y - q * a.sin()), vec2(i as f32 / n as f32 * 1.5, x))
        });
        for (a, b, turn, wide, s) in [(-3.9, -1.5, -0.25, 1.15, 1), (-1.35, -0.1, -0.7, 0.75, 2), (0.35, 1.9, -0.35, 0.95, 3), (2.1, 4.2, -0.2, 1.2, 4)] { r.moss([a, b], m, thick, turn, wide, s); }
        for (x, k) in [(-0.62, 0.060), (-0.52, 0.042), (-0.71, 0.036), (0.22, 0.050), (0.30, 0.034), (2.02, 0.06)] { r.mushroom(vec3(x, m.x + thick * 0.72, m.y + thick * 0.66), k); }
        // Lights on a string from tree to tree.
        let line: Vec<Vec3> = (0..=40).map(|i| { let t = (i as f32 / 20.0 - 1.0) * 1.9; vec3(t * 2.6, 2.13 + 0.38 * t * t, -1.57) }).collect();
        r.pipe(Mat::Metal, &line, 0.004, 5, 14.0);
        for b in bulbs() {
            r.turned(Mat::Metal, b, &[(0.014, 0.03), (0.014, 0.07), (0.0, 0.072)], 8, 30.0);
            let ball: Vec<_> = (0..=6).map(|k| { let a = PI * k as f32 / 6.0; (0.030 * a.sin(), -0.034 * a.cos()) }).collect();
            r.turned(Mat::Lamp, b, &ball, 10, 30.0);
        }
        // Lanterns behind the player light the work.
        for x in [-0.95, 0.95] {
            let ball: Vec<_> = (0..=6).map(|k| { let a = PI * k as f32 / 6.0; (0.055 * a.sin(), -0.06 * a.cos()) }).collect();
            r.turned(Mat::Lamp, vec3(x, 2.35, 1.75), &ball, 10, 30.0);
        }
        // Finished work on the stumps.
        for (x, z, w, h, s) in [(0.88, -1.02, 0.25, 0.62, 1), (1.50, -1.16, 0.29, 0.44, 2), (2.20, -1.00, 0.24, 0.58, 3), (-1.20, -1.10, 0.28, 0.54, 4), (-1.86, -1.02, 0.23, 0.38, 5)] { r.stump(vec3(x, 0.0, z), w, h, s); }
        r.pot(vec3(0.82, 0.622, -1.04), 0.29, JUG, &[(0.22, 4), (0.27, 2), (0.62, 5), (0.67, 2), (2.0, 5)], 2, 36, 60.0);
        r.pot(vec3(1.01, 0.622, -0.93), 0.13, BOWL, &[(0.30, 7), (0.36, 0), (0.42, 7), (2.0, 6)], 0, 30, 60.0);
        r.pot(vec3(1.40, 0.442, -1.18), 0.34, TALL, &[(0.16, 0), (0.50, 2), (0.54, 4), (0.58, 2), (0.62, 4), (2.0, 2)], 0, 34, 56.0);
        r.pot(vec3(1.64, 0.442, -1.08), 0.23, BOWL, &[(0.30, 7), (0.52, 6), (0.58, 2), (0.64, 6), (2.0, 2)], 0, 34, 56.0);
        r.pot(vec3(2.20, 0.582, -1.00), 0.32, URN, &[(0.35, 4), (2.0, 3)], 2, 32, 50.0);
        r.pot(vec3(-1.12, 0.542, -1.12), 0.31, URN, &[(0.18, 0), (0.34, 2), (0.38, 0), (0.42, 2), (0.70, 0), (0.75, 2), (2.0, 0)], 2, 36, 56.0);
        r.pot(vec3(-1.33, 0.542, -0.98), 0.17, CUP, &[(0.34, 7), (0.40, 5), (0.74, 2), (0.82, 5), (2.0, 2)], 1, 30, 56.0);
        r.pot(vec3(-1.86, 0.382, -1.02), 0.40, JUG, &[(0.30, 0), (0.34, 7), (0.58, 0), (0.62, 7), (0.66, 0), (0.70, 7), (2.0, 0)], 1, 36, 50.0);
        // Water for the hands.
        r.turned(Mat::Metal, vec3(-0.72, 0.0, -0.72), &[(0.105, 0.0), (0.14, 0.24), (0.147, 0.245), (0.135, 0.24), (0.11, 0.17), (0.0, 0.17)], 28, 44.0);
    }

    fn workshop(&mut self) {
        let r = self;
        let up = Vec3::Y;
        let long = FRONT - BACK;
        r.quad(Mat::Plank, vec3(-HALF, 0.0, FRONT), Vec3::X * 2.0 * HALF, Vec3::Z * -long, 48.0);
        r.quad(Mat::Plaster, vec3(-HALF, TOP, BACK), Vec3::X * 2.0 * HALF, Vec3::Z * long, 28.0);
        for i in 0..6 {
            let z = -2.75 + 1.15 * i as f32;
            r.solid(Mat::Wood, vec3(-HALF, TOP - 0.17, z - 0.08), vec3(HALF, TOP + 0.01, z + 0.08), 34.0);
        }
        // Morning windows on the left.
        let wide = WINDOWS[1] - WINDOWS[0];
        let [mid, half, tall] = WINDOW;
        for z in WINDOWS {
            let o = vec3(-HALF, 0.0, z);
            r.bay(Mat::Wall, Mat::Plaster, Some(Mat::Window), o, -Vec3::Z, wide, TOP, (half * 2.0, tall * 2.0), mid - tall, 0.28, 44.0);
            r.frame(o, -Vec3::Z, half * 2.0, mid - tall, tall * 2.0);
        }
        let (a, b) = (WINDOWS[0] - wide * 0.5, WINDOWS[1] + wide * 0.5);
        r.quad(Mat::Wall, vec3(-HALF, 0.0, a), Vec3::Z * (BACK - a), up * TOP, 40.0);
        r.quad(Mat::Wall, vec3(-HALF, 0.0, FRONT), Vec3::Z * (b - FRONT), up * TOP, 28.0);
        // The wall in front of the player, with a window to the garden.
        let (wx, ww) = (-1.0, 2.0);
        let o = vec3(wx, 0.0, BACK);
        r.bay(Mat::Wall, Mat::Plaster, None, o, Vec3::X, ww, TOP, (1.02, 1.42), 1.02, 0.26, 60.0);
        r.frame(o, Vec3::X, 1.02, 1.02, 1.42);
        r.quad(Mat::Wall, vec3(-HALF, 0.0, BACK), Vec3::X * (HALF + wx - ww * 0.5), up * TOP, 44.0);
        r.quad(Mat::Wall, vec3(wx + ww * 0.5, 0.0, BACK), Vec3::X * (HALF - wx - ww * 0.5), up * TOP, 60.0);
        // Right wall, tiled around the kiln, and the wall behind the player.
        let tile = -0.1;
        r.quad(Mat::Wall, vec3(HALF, 0.0, BACK), Vec3::Z * (tile - BACK), up * TOP, 40.0);
        r.quad(Mat::Tile, vec3(HALF, 0.0, tile), Vec3::Z * (FRONT - tile), up * TOP, 30.0);
        r.quad(Mat::Wall, vec3(HALF, 0.0, FRONT), Vec3::X * -2.0 * HALF, up * TOP, 20.0);
        // Lamps on cords.
        for g in LAMPS {
            r.turned(Mat::Metal, g, &[(0.006, 0.17), (0.006, TOP - g.y)], 6, 14.0);
            r.turned(Mat::Trim, g, &[(0.20, 0.0), (0.17, 0.07), (0.10, 0.13), (0.03, 0.16), (0.03, 0.2), (0.0, 0.2)], 24, 36.0);
            let ball: Vec<_> = (0..=8).map(|k| { let a = PI * k as f32 / 8.0; (0.07 * a.sin(), -0.02 - 0.07 * a.cos()) }).collect();
            r.turned(Mat::Lamp, g, &ball, 16, 24.0);
        }
        // Workbench and shelves on the right of the window.
        let (x0, x1) = (0.18, 2.5);
        let deep = BACK + 0.56;
        r.solid(Mat::Wood, vec3(x0, 0.80, BACK), vec3(x1, 0.86, deep), 56.0);
        r.solid(Mat::Wood, vec3(x0 + 0.06, 0.68, deep - 0.09), vec3(x1 - 0.06, 0.80, deep - 0.05), 44.0);
        r.solid(Mat::Wood, vec3(x0 + 0.05, 0.22, BACK), vec3(x1 - 0.05, 0.25, deep - 0.05), 40.0);
        for x in [x0 + 0.04, x1 - 0.11] {
            for z in [BACK + 0.02, deep - 0.11] { r.solid(Mat::Wood, vec3(x, 0.0, z), vec3(x + 0.07, 0.80, z + 0.07), 34.0); }
        }
        let shelves = [1.36, 1.84];
        for y in shelves {
            r.solid(Mat::Wood, vec3(x0 + 0.1, y - 0.035, BACK), vec3(x1 - 0.1, y, BACK + 0.27), 56.0);
            for x in [x0 + 0.32, x1 - 0.36] { r.solid(Mat::Wood, vec3(x, y - 0.16, BACK), vec3(x + 0.035, y - 0.035, BACK + 0.2), 40.0); }
        }
        // What was made here before.
        let z = BACK + 0.135;
        type Made<'a> = (Vec3, f32, &'a [(f32, f32)], &'a [(f32, u8)], u8);
        let pots: [Made; 15] = [
            (vec3(0.50, shelves[0], z), 0.31, JUG, &[(0.20, 4), (0.24, 2), (0.56, 0), (0.60, 2), (0.64, 0), (0.68, 2), (2.0, 4)], 1),
            (vec3(0.88, shelves[0], z), 0.29, TALL, &[(0.12, 7), (0.60, 1), (0.64, 2), (0.68, 1), (0.72, 2), (2.0, 1)], 0),
            (vec3(1.26, shelves[0], z), 0.25, CUP, &[(0.34, 7), (0.40, 5), (0.74, 2), (0.82, 5), (2.0, 2)], 1),
            (vec3(1.52, shelves[0], z), 0.25, CUP, &[(0.34, 7), (0.40, 5), (0.74, 2), (0.82, 5), (2.0, 2)], 1),
            (vec3(1.98, shelves[0], z), 0.28, BOWL, &[(0.24, 4), (0.44, 3), (0.50, 4), (2.0, 3)], 0),
            (vec3(0.60, shelves[1], z), 0.27, BOWL, &[(0.30, 7), (0.52, 6), (0.58, 2), (0.64, 6), (2.0, 2)], 0),
            (vec3(1.05, shelves[1], z), 0.33, URN, &[(0.18, 0), (0.34, 2), (0.38, 0), (0.42, 2), (0.70, 0), (0.75, 2), (2.0, 0)], 2),
            (vec3(1.46, shelves[1], z), 0.23, JUG, &[(0.30, 7), (2.0, 5)], 1),
            (vec3(1.86, shelves[1], z), 0.32, TALL, &[(0.20, 4), (0.44, 7), (0.48, 4), (0.52, 7), (0.56, 4), (2.0, 7)], 0),
            (vec3(0.46, 0.86, BACK + 0.26), 0.36, CUP, &[(0.12, 4), (2.0, 7)], 0),
            (vec3(0.92, 0.86, BACK + 0.25), 0.38, URN, &[(0.26, 7), (0.30, 1), (0.54, 6), (0.58, 1), (2.0, 6)], 2),
            (vec3(1.95, 0.86, BACK + 0.28), 0.42, BOWL, &[(0.18, 4), (0.40, 1), (0.46, 3), (0.52, 1), (2.0, 1)], 0),
            (vec3(1.2, 0.25, BACK + 0.28), 0.5, BOWL, &[(0.40, 0), (0.46, 7), (2.0, 0)], 0),
            (vec3(-1.95, 0.0, BACK + 0.45), 0.95, JUG, &[(0.30, 0), (0.34, 7), (0.58, 0), (0.62, 7), (0.66, 0), (0.70, 7), (2.0, 0)], 2),
            (vec3(-1.30, 1.024, BACK + 0.02), 0.26, CUP, &[(0.30, 7), (0.36, 1), (2.0, 7)], 0),
        ];
        for (at, k, rings, bands, handles) in pots { r.pot(at, k, rings, bands, handles, 32, if k > 0.6 { 40.0 } else { 54.0 }); }
        r.plant(vec3(-1.30, 1.024 + 0.12, BACK + 0.02), 0.20, 22, None, 3);
        // Lumps of clay which wait on the bench.
        r.pot(vec3(1.45, 0.86, BACK + 0.3), 0.12, &[(0.9, 0.0), (1.05, 0.25), (0.9, 0.7), (0.5, 0.98), (0.0, 1.05)], &[(2.0, 0)], 0, 20, 50.0);
        // The kiln: a brick block with a vaulted mouth and a chimney.
        let (kx, kz, kw, kh) = (KILN.x - 0.42, KILN.z, 1.5, 1.95);
        r.bay(Mat::Kiln, Mat::Soot, Some(Mat::Soot), vec3(kx, 0.0, kz), Vec3::Z, kw, kh, (0.86, 0.98), KILN.y, 0.95, 60.0);
        r.quad(Mat::Kiln, vec3(HALF, 0.0, kz - kw * 0.5), Vec3::X * (kx - HALF), up * kh, 34.0);
        r.quad(Mat::Kiln, vec3(kx, 0.0, kz + kw * 0.5), Vec3::X * (HALF - kx), up * kh, 34.0);
        r.solid(Mat::Trim, vec3(kx - 0.07, kh, kz - kw * 0.5 - 0.07), vec3(HALF, kh + 0.1, kz + kw * 0.5 + 0.07), 34.0);
        r.solid(Mat::Trim, vec3(kx - 0.12, KILN.y - 0.09, kz - 0.56), vec3(kx + 0.02, KILN.y - 0.004, kz + 0.56), 50.0);
        r.turned(Mat::Kiln, vec3(KILN.x + 0.3, kh + 0.1, kz), &[(0.2, 0.0), (0.2, TOP - 2.05)], 16, 30.0);
    }

    /// What the vase is shown on in the hall.
    fn plinth(&mut self) {
        let o = Vec3::ZERO;
        self.turned(Mat::Plank, o, &[(0.44, 0.0), (0.44, 0.07), (0.40, 0.10), (0.35, 0.13), (0.335, 0.20), (0.33, 0.62), (0.35, 0.67), (0.41, 0.71)], 48, 80.0);
        for (r, y) in [(0.352, 0.135), (0.350, 0.655)] { self.turned(Mat::Gold, o, &[(r - 0.02, y - 0.018), (r + 0.006, y - 0.010), (r + 0.010, y), (r + 0.006, y + 0.010), (r - 0.02, y + 0.018)], 48, 50.0); }
        self.turned(Mat::Wood, o, &[(0.41, 0.71), (0.435, 0.725), (0.440, 0.755), (0.432, 0.782), (0.415, 0.792), (0.2, 0.793)], 56, 80.0);
        self.turned(Mat::Gold, o, &[(0.10, 0.79), (0.10, HEAD - 0.03)], 20, 40.0);
        self.turned(Mat::Head, o, &[(0.10, HEAD - 0.034), (0.300, HEAD - 0.034), (0.310, HEAD - 0.02), (0.310, HEAD - 0.006), (0.1, HEAD - 0.004)], 32, 24.0);
    }

    /// Heavy cloth in folds from `o` upwards.
    fn curtain(&mut self, o: Vec3, right: Vec3, w: f32, h: f32) {
        let out = right.cross(Vec3::Y);
        let n = 40;
        self.grid(Mat::Cloth, n, 6, 40.0, |i, j| {
            let (u, v) = (i as f32 / n as f32, j as f32 / 6.0);
            // Gathered in the lower third.
            let slim = 1.0 - 0.38 * (-((v - 0.36) / 0.22).powi(2)).exp();
            (o + right * w * (0.5 + (u - 0.5) * slim) + Vec3::Y * h * v + out * (0.09 + 0.035 * (u * TAU * 4.5).sin()), vec2(u * w, v * h))
        });
    }

    /// A picture of a vase in a golden frame. `o` is its middle.
    fn painting(&mut self, o: Vec3, right: Vec3, w: f32, h: f32, colors: [u8; 3], shape: &[(f32, f32)]) {
        let (up, out) = (Vec3::Y, right.cross(Vec3::Y));
        let low = o - right * w * 0.5 - up * h * 0.5;
        self.quad(Mat::Pot(colors[0]), low + out * 0.02, right * w, up * h, 50.0);
        self.quad(Mat::Pot(colors[1]), low + out * 0.022, right * w, up * h * 0.26, 50.0);
        let k = h * 0.62;
        let high = shape.iter().map(|s| s.1).fold(0.0, f32::max);
        self.grid(Mat::Pot(colors[2]), 1, shape.len() - 1, 70.0, |i, j| (low + right * (w * 0.5 + (i as f32 * 2.0 - 1.0) * shape[j].0 * k) + up * (h * 0.16 + shape[j].1 / high * k) + out * 0.025, vec2(i as f32 * 0.1, j as f32 * 0.1)));
        let t = 0.06;
        let mut bar = |a: Vec3, b: Vec3| self.solid(Mat::Gold, a.min(b), a.max(b), 40.0);
        for s in [0.0, h + t] { bar(low + up * (s - t) - right * t, low + up * s + right * (w + t) + out * 0.055); }
        for s in [0.0, w + t] { bar(low + right * (s - t), low + right * s + up * h + out * 0.055); }
    }

    /// Where vases are sold: painted walls, pictures, chandeliers, and a door for the public.
    fn hall(&mut self) {
        let r = self;
        let up = Vec3::Y;
        let (b, top) = (HALL_BACK, HALL_TOP);
        let long = FRONT - b;
        r.quad(Mat::Plank, vec3(-HALF, 0.0, FRONT), Vec3::X * 2.0 * HALF, Vec3::Z * -long, 34.0);
        r.quad(Mat::Cloth, vec3(-0.55, 0.004, FRONT), Vec3::X * 1.10, Vec3::Z * -long, 20.0);
        r.quad(Mat::Plaster, vec3(-HALF, top, b), Vec3::X * 2.0 * HALF, Vec3::Z * long, 20.0);
        // The wall with the door, and the lit passage behind it.
        let [half, high] = DOOR;
        let ww = 2.4;
        r.bay(Mat::Sage, Mat::Plaster, None, vec3(0.0, 0.0, b), Vec3::X, ww, top, (half * 2.0, high), 0.0, 0.26, 50.0);
        for x in [-HALF, ww * 0.5] { r.quad(Mat::Sage, vec3(x, 0.0, b), Vec3::X * (HALF - ww * 0.5), up * top, 46.0); }
        let arch: Vec<Vec3> = arch(half * 2.0 + 0.09, high + 0.045, 20).into_iter().map(|q| vec3(q.x, q.y, b + 0.02)).collect();
        r.pipe(Mat::Gold, &arch, 0.048, 8, 40.0);
        let (z0, z1, wide, tall) = (b - 0.25, b - 2.3, 1.05, 3.1);
        r.quad(Mat::Plank, vec3(-wide, 0.0, z0), Vec3::X * 2.0 * wide, Vec3::Z * (z1 - z0), 20.0);
        r.quad(Mat::Plaster, vec3(-wide, 0.0, z1), Vec3::X * 2.0 * wide, up * tall, 30.0);
        r.quad(Mat::Plaster, vec3(-wide, tall, z1), Vec3::X * 2.0 * wide, Vec3::Z * (z0 - z1), 16.0);
        r.quad(Mat::Plaster, vec3(-wide, 0.0, z0), Vec3::Z * (z1 - z0), up * tall, 24.0);
        r.quad(Mat::Plaster, vec3(wide, 0.0, z1), Vec3::Z * (z0 - z1), up * tall, 24.0);
        r.painting(vec3(0.0, 2.0, z1), Vec3::X, 0.62, 0.80, [2, 7, 5], TALL);
        // Windows on the left with curtains.
        let step = WINDOWS[1] - WINDOWS[0];
        let [mid, w, h] = WINDOW;
        for z in WINDOWS {
            let o = vec3(-HALF, 0.0, z);
            r.bay(Mat::Sage, Mat::Plaster, Some(Mat::Window), o, -Vec3::Z, step, top, (w * 2.0, h * 2.0), mid - h, 0.28, 34.0);
            r.frame(o, -Vec3::Z, w * 2.0, mid - h, h * 2.0);
            for s in [-1.0, 1.0] { r.curtain(vec3(-HALF, 0.05, z + s * 0.80 + 0.24), -Vec3::Z, 0.48, 3.05); }
            r.pipe(Mat::Gold, &[vec3(-HALF + 0.09, 3.10, z - 1.12), vec3(-HALF + 0.09, 3.10, z), vec3(-HALF + 0.09, 3.10, z + 1.12)], 0.022, 6, 30.0);
        }
        let (a, e) = (WINDOWS[0] - step * 0.5, WINDOWS[1] + step * 0.5);
        r.quad(Mat::Sage, vec3(-HALF, 0.0, a), Vec3::Z * (b - a), up * top, 34.0);
        r.quad(Mat::Sage, vec3(-HALF, 0.0, FRONT), Vec3::Z * (e - FRONT), up * top, 20.0);
        r.quad(Mat::Sage, vec3(HALF, 0.0, b), Vec3::Z * long, up * top, 32.0);
        r.quad(Mat::Sage, vec3(HALF, 0.0, FRONT), Vec3::X * -2.0 * HALF, up * top, 14.0);
        // Panels below, a cornice above.
        for s in [-1.0f32, 1.0] {
            let (x0, x1) = (half + 0.10, HALF);
            let (lo, hi) = (x0.min(x1) * s, x0.max(x1) * s);
            r.solid(Mat::Wood, vec3(lo.min(hi), 0.0, b), vec3(lo.max(hi), 1.12, b + 0.035), 30.0);
            r.solid(Mat::Wood, vec3(lo.min(hi), 1.12, b), vec3(lo.max(hi), 1.17, b + 0.07), 34.0);
        }
        r.solid(Mat::Wood, vec3(HALF - 0.035, 0.0, b), vec3(HALF, 1.12, FRONT), 24.0);
        r.solid(Mat::Wood, vec3(HALF - 0.07, 1.12, b), vec3(HALF, 1.17, FRONT), 26.0);
        r.solid(Mat::Plaster, vec3(-HALF, top - 0.24, b), vec3(HALF, top, b + 0.14), 26.0);
        r.solid(Mat::Plaster, vec3(HALF - 0.14, top - 0.24, b), vec3(HALF, top, FRONT), 20.0);
        r.solid(Mat::Plaster, vec3(-HALF, top - 0.24, b), vec3(-HALF + 0.14, top, FRONT), 20.0);
        // What was sold here before.
        for (x, y, w, h, c, s) in [(-1.42, 2.72, 0.66, 0.90, [2, 7, 0], URN), (1.42, 2.72, 0.66, 0.90, [6, 2, 3], JUG), (-2.55, 2.40, 0.90, 1.15, [7, 4, 1], TALL), (2.55, 2.40, 0.90, 1.15, [2, 3, 5], BOWL)] { r.painting(vec3(x, y, b), Vec3::X, w, h, c, s); }
        for (z, c, s) in [(-3.2, [6, 7, 0], JUG), (-1.6, [2, 0, 1], URN), (0.2, [7, 5, 2], TALL)] { r.painting(vec3(HALF, 2.3, z), Vec3::Z, 0.85, 1.05, c, s); }
        // Lights.
        for (m, k) in [(vec3(0.0, 2.68, -2.2), 1.0), (vec3(0.0, 2.9, 1.5), 1.0)] {
            r.pipe(Mat::Gold, &[m + up * 0.02, m + up * 0.5, vec3(m.x, top, m.z)], 0.014, 6, 24.0);
            let ring: Vec<Vec3> = (0..=24).map(|i| { let a = TAU * (i % 24) as f32 / 24.0; m + vec3(a.sin(), 0.0, a.cos()) * 0.36 * k - up * 0.07 }).collect();
            r.pipe(Mat::Gold, &ring, 0.016, 6, 30.0);
            for i in 0..4 { let a = TAU * (i as f32 + 0.5) / 4.0; r.pipe(Mat::Gold, &[m + up * 0.20, m + vec3(a.sin(), 0.0, a.cos()) * 0.20 + up * 0.10, m + vec3(a.sin(), 0.0, a.cos()) * 0.36 - up * 0.06], 0.009, 5, 24.0); }
        }
        for x in [-0.86, 0.86] { r.turned(Mat::Gold, vec3(x, 2.12, b + 0.13), &[(0.0, 0.0), (0.03, 0.03), (0.02, 0.07), (0.05, 0.11), (0.05, 0.125), (0.0, 0.125)], 10, 34.0); }
        for (g, q) in globes() {
            let ball: Vec<_> = (0..=6).map(|k| { let a = PI * k as f32 / 6.0; (q * a.sin(), -q * a.cos()) }).collect();
            r.turned(Mat::Globe, g, &ball, 12, 24.0);
        }
    }

    /// Shelves of patches, tallest first.
    fn pack(&mut self) {
        let mut order: Vec<usize> = (0..self.patches.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(self.patches[i].map[3]));
        let mut scale = 1.0f32;
        'again: loop {
            let (mut x, mut y, mut tall) = (1, 1, 0);
            for &i in &order {
                let m = &mut self.patches[i].map;
                let s = |v: usize| ((v as f32 * scale) as usize).max(4);
                let (w, h) = (s(m[2]), s(m[3]));
                if x + w + 3 > LIGHTMAP {
                    (x, y, tall) = (1, y + tall + 3, 0);
                }
                if y + h + 2 > LIGHTMAP {
                    scale *= 0.97;
                    continue 'again;
                }
                (m[0], m[1]) = (x, y);
                x += w + 3;
                tall = tall.max(h);
            }
            for p in &mut self.patches {
                p.map[2] = ((p.map[2] as f32 * scale) as usize).max(4);
                p.map[3] = ((p.map[3] as f32 * scale) as usize).max(4);
            }
            return;
        }
    }

    /// Place in the light map, in texels.
    pub fn texel(p: &Patch, u: f32, v: f32) -> Vec2 {
        vec2(p.map[0] as f32 + 0.5 + u * (p.map[2] - 1) as f32, p.map[1] as f32 + 0.5 + v * (p.map[3] - 1) as f32)
    }
}
