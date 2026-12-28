//! The hall around the potter's wheel, built from patches. The same patches
//! are drawn by the game and lit ahead of time by `tools/bake`.

use glam::{vec2, vec3, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mat { Tile, Floor, Trim, Pool, Plaster, Kiln, Soot, Metal, Wood, Pot(u8), Window, Sky, Lamp, PoolLamp, Fire, End }

/// Which sources shine.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Light { Day, Night, Fire }

impl Mat {
    pub fn albedo(self) -> Vec3 {
        match self {
            Mat::Tile => vec3(0.79, 0.77, 0.67),
            Mat::Floor => vec3(0.70, 0.69, 0.60),
            Mat::Trim => vec3(0.06, 0.21, 0.19),
            Mat::Pool => vec3(0.36, 0.60, 0.54),
            Mat::Plaster => vec3(0.80, 0.78, 0.70),
            Mat::Kiln => vec3(0.66, 0.47, 0.35),
            Mat::Soot => vec3(0.24, 0.15, 0.11),
            Mat::Metal => vec3(0.30, 0.31, 0.29),
            Mat::Wood => vec3(0.42, 0.25, 0.13),
            Mat::Pot(k) => [vec3(0.62, 0.32, 0.20), vec3(0.10, 0.27, 0.25), vec3(0.80, 0.74, 0.62), vec3(0.70, 0.45, 0.16)][k as usize % 4],
            Mat::Window | Mat::Sky | Mat::Lamp | Mat::PoolLamp | Mat::Fire | Mat::End => vec3(0.8, 0.8, 0.78),
        }
    }
    pub fn gloss(self) -> f32 {
        match self {
            Mat::Tile => 0.55, Mat::Floor => 0.85, Mat::Trim => 0.95, Mat::Pool => 0.3, Mat::Metal => 0.8, Mat::Pot(1) => 0.9, Mat::Pot(_) => 0.35, Mat::Wood => 0.25,
            _ => 0.0,
        }
    }
    /// Metres per repetition of the relief, 8 tiles each.
    pub fn repeat(self) -> f32 {
        match self {
            Mat::Tile => 1.2, Mat::Floor => 1.2, Mat::Trim => 0.6, Mat::Pool => 1.0, _ => 1.0,
        }
    }
    /// Tiles have joints, the rest is only a little uneven.
    pub fn tiled(self) -> bool {
        matches!(self, Mat::Tile | Mat::Floor | Mat::Trim | Mat::Pool | Mat::Kiln)
    }
    pub fn emission(self, l: Light) -> Vec3 {
        match (l, self) {
            (Light::Day, Mat::Window) => vec3(2.3, 2.55, 2.6),
            (Light::Day, Mat::Sky) => vec3(3.4, 3.4, 3.1),
            (Light::Day, Mat::End) => vec3(3.6, 3.5, 2.9),
            (Light::Night, Mat::Window) => vec3(0.10, 0.17, 0.30),
            (Light::Night, Mat::Sky) => vec3(0.05, 0.08, 0.15),
            (Light::Night, Mat::Lamp) => vec3(19.0, 11.0, 4.6),
            (Light::Night, Mat::PoolLamp) => vec3(2.0, 11.0, 9.5),
            (Light::Night, Mat::End) => vec3(1.9, 1.05, 0.42),
            (Light::Fire, Mat::Fire) => vec3(9.0, 9.0, 9.0),
            _ => Vec3::ZERO,
        }
    }
    /// Small sources which rays would hardly ever find by accident.
    pub fn aimed(self) -> bool {
        matches!(self, Mat::Lamp | Mat::PoolLamp | Mat::Fire)
    }
}

/// Towards the morning sun, and its strength.
pub const SUN: Vec3 = Vec3::new(-1.0, 0.44, -0.27);
pub const SUN_COLOR: Vec3 = Vec3::new(7.4, 5.6, 3.6);
/// Largest brightness a texel can hold; stored as the square root.
pub const RANGE: f32 = 4.0;
pub const LIGHTMAP: usize = 1024;

pub const HALF: f32 = 3.4;
pub const FRONT: f32 = 3.6;
pub const BACK: f32 = -10.0;
pub const TOP: f32 = 4.65;
pub const WATER: f32 = -0.13;
pub const POOL: [f32; 4] = [-1.7, 1.7, -8.2, -1.25];
/// Where the vase stands.
pub const TABLE: f32 = 0.84;
pub const KILN: Vec3 = Vec3::new(2.62, 0.86, 1.05);
/// Centres of the baked reflections.
pub const VIEW_VASE: Vec3 = Vec3::new(0.0, 1.2, 0.0);
pub const VIEW_WATER: Vec3 = Vec3::new(0.0, 0.5, -4.4);

pub struct Patch {
    pub mat: Mat,
    pub nu: usize,
    pub nv: usize,
    pub p: Vec<Vec3>,
    pub n: Vec<Vec3>,
    /// Position on the surface in metres, for the tiles.
    pub t: Vec<Vec2>,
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
        self.patches.push(Patch { mat, nu, nv, p, n, t, map: [0, 0, size(lu), size(lv)] });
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
        // A whole number of tiles around.
        let unit = mat.repeat() / 8.0;
        let around = ((TAU * r / unit).round().max(1.0)) * unit;
        self.grid(mat, n, rings.len() - 1, density, |i, j| {
            let a = TAU * i as f32 / n as f32;
            let (r, y) = rings[j];
            (c + vec3(r * a.sin(), y, r * a.cos()), vec2(around * i as f32 / n as f32, way[j]))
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
            // The fan above faces the hall like the wall does.
            let p = self.patches.last_mut().unwrap();
            p.n.iter_mut().for_each(|n| *n = out);
        }
    }

    pub fn new() -> Room {
        let mut r = Room { patches: Vec::new() };
        let [x0, x1, z0, z1] = POOL;
        let (hi, lo) = (46.0, 26.0);
        let up = Vec3::Y;
        // Floor around the pool with a dark edge.
        let e = 0.15;
        let flat = |r: &mut Room, m: Mat, a: f32, b: f32, c: f32, d: f32, y: f32, k: f32| r.quad(m, vec3(a, y, d), Vec3::X * (b - a), Vec3::Z * (c - d), k);
        flat(&mut r, Mat::Floor, -HALF, HALF, z1 + e, FRONT, 0.0, 52.0);
        flat(&mut r, Mat::Floor, -HALF, HALF, BACK, z0 - e, 0.0, lo);
        flat(&mut r, Mat::Floor, -HALF, x0 - e, z0 - e, z1 + e, 0.0, hi);
        flat(&mut r, Mat::Floor, x1 + e, HALF, z0 - e, z1 + e, 0.0, hi);
        flat(&mut r, Mat::Trim, x0 - e, x1 + e, z1, z1 + e, 0.0, hi);
        flat(&mut r, Mat::Trim, x0 - e, x1 + e, z0 - e, z0, 0.0, lo);
        flat(&mut r, Mat::Trim, x0 - e, x0, z0, z1, 0.0, hi);
        flat(&mut r, Mat::Trim, x1, x1 + e, z0, z1, 0.0, hi);
        // The pool, with steps at the far end.
        let d = 1.35;
        let (w, l) = (x1 - x0, z1 - z0);
        flat(&mut r, Mat::Pool, x0, x1, z0 + 1.2, z1, -d, lo);
        r.quad(Mat::Pool, vec3(x0, -d, z1), Vec3::Z * -l, up * d, lo);
        r.quad(Mat::Pool, vec3(x1, -d, z0), Vec3::Z * l, up * d, lo);
        r.quad(Mat::Pool, vec3(x1, -d, z1), Vec3::X * -w, up * d, lo);
        r.quad(Mat::Pool, vec3(x0, -d, z0), Vec3::X * w, up * d, lo);
        for i in 0..4 {
            let (y, z) = (-0.27 * (i + 1) as f32, z0 + 0.3 * i as f32);
            r.quad(Mat::Pool, vec3(x0, y, z + 0.3), Vec3::X * w, Vec3::Z * -0.3, lo);
            r.quad(Mat::Pool, vec3(x0, y - 0.27, z + 0.3), Vec3::X * w, up * 0.27, lo);
        }
        for z in [-2.6, -4.7, -6.6] {
            for s in [-1.0f32, 1.0] {
                r.grid(Mat::PoolLamp, 12, 1, 24.0, |i, j| {
                    let a = TAU * i as f32 / 12.0 * -s;
                    (vec3(s * 1.69, -0.62 + a.sin() * 0.1 * j as f32, z + a.cos() * 0.1 * j as f32), Vec2::ZERO)
                });
                let p = r.patches.last_mut().unwrap();
                p.n.iter_mut().for_each(|n| *n = vec3(-s, 0.0, 0.0));
            }
        }
        // Side walls with windows, in bays as wide as the columns are apart.
        let step = 2.1;
        for i in 0..6 {
            let z = 1.65 - step * i as f32;
            for s in [-1.0f32, 1.0] {
                if s > 0.0 && i == 0 {
                    // Behind the kiln.
                    r.quad(Mat::Tile, vec3(HALF, 0.0, z - step * 0.5), Vec3::Z * (FRONT - z + step * 0.5), up * 3.1, 30.0);
                    continue;
                }
                r.bay(Mat::Tile, Mat::Tile, Some(Mat::Window), vec3(s * HALF, 0.0, z), Vec3::Z * s, step, 3.1, (1.0, 1.85), 0.95, 0.28, if s > 0.0 { hi } else { 34.0 });
            }
        }
        r.quad(Mat::Tile, vec3(-HALF, 0.0, FRONT), Vec3::Z * -(FRONT - 1.65 - step * 0.5), up * 3.1, lo);
        // Far wall with a bright passage, near wall behind the camera.
        r.bay(Mat::Tile, Mat::Tile, Some(Mat::End), vec3(0.0, 0.0, BACK), Vec3::X, 2.0 * HALF, TOP + 0.1, (1.9, 3.1), 0.0, 0.7, hi);
        r.quad(Mat::Tile, vec3(HALF, 0.0, FRONT), Vec3::X * -2.0 * HALF, up * (TOP + 0.1), 14.0);
        // Aisles, beams and the vault.
        let (c, cr) = (2.5, 0.17);
        let long = FRONT - BACK;
        for s in [-1.0f32, 1.0] {
            let (a, b) = if s < 0.0 { (-HALF, -c - cr) } else { (c + cr, HALF) };
            r.quad(Mat::Plaster, vec3(a, 3.1, BACK), Vec3::X * (b - a), Vec3::Z * long, 20.0);
            r.quad(Mat::Plaster, vec3(s * c - cr, 2.95, BACK), Vec3::X * 2.0 * cr, Vec3::Z * long, 24.0);
            r.quad(Mat::Plaster, vec3(s * (c - cr), 2.95, if s < 0.0 { FRONT } else { BACK }), Vec3::Z * long * s, up * 0.3, 24.0);
            r.quad(Mat::Plaster, vec3(s * (c + cr), 2.95, if s < 0.0 { BACK } else { FRONT }), Vec3::Z * long * -s, up * 0.15, 20.0);
        }
        let vr = c - cr;
        r.grid(Mat::Plaster, 28, 8, 26.0, |i, j| {
            let a = PI * i as f32 / 28.0;
            (vec3(-vr * a.cos(), 3.25 + (TOP - 3.25) * a.sin(), BACK + long * j as f32 / 8.0), vec2(i as f32 * 0.2, long * j as f32 / 8.0))
        });
        // Panels of light at the crown.
        for i in 0..6 {
            let z = 1.4 - step * i as f32;
            r.quad(Mat::Sky, vec3(-0.45, TOP - 0.06, z - 0.55), Vec3::X * 0.9, Vec3::Z * 1.1, 12.0);
            for (o, a) in [(vec3(-0.45, TOP - 0.06, z - 0.55), Vec3::Z * 1.1), (vec3(0.45, TOP - 0.06, z + 0.55), Vec3::Z * -1.1), (vec3(-0.45, TOP - 0.06, z + 0.55), Vec3::X * 0.9), (vec3(0.45, TOP - 0.06, z - 0.55), Vec3::X * -0.9)] {
                r.quad(Mat::Metal, o, a, up * 0.12, 14.0);
            }
        }
        // Columns with lamps.
        for i in 0..5 {
            let z = -1.5 - step * i as f32;
            for s in [-1.0f32, 1.0] {
                let q = vec3(s * c, 0.0, z);
                r.turned(Mat::Trim, q, &[(cr + 0.07, 0.0), (cr + 0.07, 0.16), (cr + 0.01, 0.2)], 24, 36.0);
                r.turned(Mat::Tile, q, &[(cr, 0.18), (cr, 1.0), (cr, 1.9), (cr, 2.72)], 24, hi);
                r.turned(Mat::Plaster, q, &[(cr, 2.7), (cr + 0.03, 2.74), (cr + 0.04, 2.8), (cr + 0.1, 2.88), (cr + 0.13, 2.96)], 24, 30.0);
                let g = vec3(s * (c - cr - 0.17), 2.05, z);
                r.turned(Mat::Metal, vec3(g.x, 1.86, z), &[(0.0, 0.0), (0.05, 0.02), (0.055, 0.09), (0.02, 0.1)], 12, 20.0);
                r.quad(Mat::Metal, vec3(g.x.min(s * (c - cr)), 1.89, z + 0.012), Vec3::X * 0.17, up * 0.025, 20.0);
                let ball: Vec<_> = (0..=8).map(|k| { let a = PI * k as f32 / 8.0; (0.1 * a.sin(), -0.1 * a.cos()) }).collect();
                r.turned(Mat::Lamp, g, &ball, 16, 24.0);
            }
        }
        // The plinth with the wheel.
        let o = Vec3::ZERO;
        r.turned(Mat::Trim, o, &[(0.42, 0.0), (0.42, 0.1), (0.38, 0.12)], 32, 60.0);
        r.turned(Mat::Tile, o, &[(0.375, 0.11), (0.375, 0.4), (0.375, 0.73)], 32, 80.0);
        r.turned(Mat::Trim, o, &[(0.39, 0.72), (0.40, 0.73), (0.40, 0.77), (0.39, 0.785), (0.2, 0.785)], 32, 80.0);
        r.turned(Mat::Metal, o, &[(0.12, 0.78), (0.12, 0.805)], 20, 40.0);
        r.turned(Mat::Wood, o, &[(0.30, 0.803), (0.325, 0.806), (0.328, 0.822), (0.325, 0.836), (0.315, TABLE), (0.15, TABLE), (0.001, TABLE)], 40, 90.0);
        // The kiln: a brick block with a vaulted mouth and a chimney.
        let (kx, kz, kw, kh) = (KILN.x - 0.42, KILN.z, 1.5, 1.95);
        r.bay(Mat::Kiln, Mat::Soot, Some(Mat::Fire), vec3(kx, 0.0, kz), Vec3::Z, kw, kh, (0.86, 0.98), KILN.y, 0.95, 60.0);
        r.quad(Mat::Kiln, vec3(HALF, 0.0, kz - kw * 0.5), Vec3::X * (kx - HALF), up * kh, 34.0);
        r.quad(Mat::Kiln, vec3(kx, 0.0, kz + kw * 0.5), Vec3::X * (HALF - kx), up * kh, 34.0);
        r.solid(Mat::Trim, vec3(kx - 0.07, kh, kz - kw * 0.5 - 0.07), vec3(HALF, kh + 0.1, kz + kw * 0.5 + 0.07), 34.0);
        r.solid(Mat::Trim, vec3(kx - 0.12, KILN.y - 0.09, kz - 0.56), vec3(kx + 0.02, KILN.y - 0.004, kz + 0.56), 50.0);
        r.turned(Mat::Kiln, vec3(KILN.x + 0.3, kh + 0.1, kz), &[(0.2, 0.0), (0.2, 1.1)], 16, 30.0);
        // Things left standing around.
        let pots: [(Vec3, f32, u8, &[(f32, f32)]); 6] = [
            (vec3(-2.0, 0.0, -1.0), 0.95, 0, &[(0.13, 0.0), (0.24, 0.12), (0.30, 0.32), (0.27, 0.52), (0.15, 0.68), (0.10, 0.76), (0.11, 0.84), (0.15, 0.88), (0.13, 0.88), (0.08, 0.76), (0.0, 0.7)]),
            (vec3(-1.45, 0.0, -0.55), 0.62, 1, &[(0.16, 0.0), (0.30, 0.10), (0.36, 0.26), (0.30, 0.42), (0.20, 0.50), (0.22, 0.55), (0.19, 0.55), (0.17, 0.5), (0.0, 0.45)]),
            (vec3(2.02, 0.0, -0.75), 0.85, 2, &[(0.12, 0.0), (0.16, 0.2), (0.24, 0.5), (0.26, 0.72), (0.18, 0.88), (0.09, 0.96), (0.09, 1.05), (0.13, 1.1), (0.11, 1.1), (0.07, 1.0), (0.0, 0.95)]),
            (vec3(1.62, 0.0, -0.3), 0.5, 3, &[(0.18, 0.0), (0.32, 0.14), (0.34, 0.3), (0.26, 0.46), (0.24, 0.5), (0.27, 0.54), (0.24, 0.54), (0.2, 0.46), (0.0, 0.4)]),
            (vec3(-2.05, 0.0, -9.0), 1.2, 2, &[(0.16, 0.0), (0.30, 0.2), (0.33, 0.45), (0.2, 0.75), (0.13, 0.9), (0.18, 1.0), (0.15, 1.0), (0.0, 0.85)]),
            (vec3(2.05, 0.0, -9.0), 1.2, 0, &[(0.16, 0.0), (0.30, 0.2), (0.33, 0.45), (0.2, 0.75), (0.13, 0.9), (0.18, 1.0), (0.15, 1.0), (0.0, 0.85)]),
        ];
        for (at, k, m, rings) in pots {
            // More rings for a round outline.
            let mut fine = Vec::new();
            for i in 0..rings.len() - 1 {
                let g = |j: isize| { let q = rings[(i as isize + j).clamp(0, rings.len() as isize - 1) as usize]; vec2(q.0, q.1) };
                let (a, b, c, d) = (g(-1), g(0), g(1), g(2));
                for s in 0..3 {
                    let t = s as f32 / 3.0;
                    let q = 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
                    fine.push((q.x.max(0.0) * k, q.y * k));
                }
            }
            fine.push((rings[rings.len() - 1].0 * k, rings[rings.len() - 1].1 * k));
            r.turned(Mat::Pot(m), at, &fine, 24, 40.0);
        }
        r.pack();
        r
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

impl Default for Room {
    fn default() -> Self {
        Room::new()
    }
}
