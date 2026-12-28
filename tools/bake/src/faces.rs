//! The customers, modelled in clay: ten busts with a calm face, closed eyes,
//! a happy face, and a raised hand with a paddle. `glinka-bake build/faces faces`

use glinka_core::glam::{vec3, Mat3, Vec3};

pub const CELL: usize = 256;
pub const PEOPLE: usize = 10;

/// Colours which stand for the first and the second cloth.
const DYE: u32 = 0xE4E3E2;
const DYE2: u32 = 0xE2E3E4;

#[derive(Clone, Copy)]
enum Form {
    Ball(Vec3),
    /// From the middle to there, with a radius at both ends.
    Bone(Vec3, f32, f32),
    Ring(f32, f32),
    /// A ball without what lies beyond a plane.
    Shell(Vec3, Vec3, f32),
}

#[derive(Clone, Copy)]
struct Part { form: Form, at: Vec3, turn: Mat3, c: Vec3, k: f32, gloss: f32, skin: bool, reach: f32, /// Cloth which the game dyes: 1 or 2.
    dye: u8 }

fn hex(c: u32) -> Vec3 {
    vec3((c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32).map(|v| (v / 255.0).powf(2.2))
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263) ^ z.wrapping_mul(1274126177)) as u32;
    h = (h ^ h >> 13).wrapping_mul(1274126177);
    (h ^ h >> 16) as f32 / u32::MAX as f32
}
fn noise(p: Vec3) -> f32 {
    let i = p.floor();
    let f = p - i;
    let f = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let g = |dy, dz| l(hash(x, y + dy, z + dz), hash(x + 1, y + dy, z + dz), f.x);
    l(l(g(0, 0), g(1, 0), f.y), l(g(0, 1), g(1, 1), f.y), f.z) * 2.0 - 1.0
}

fn ball(p: Vec3, r: Vec3) -> f32 {
    let a = (p / r).length();
    let b = (p / (r * r)).length();
    if b < 1e-6 { -r.min_element() } else { a * (a - 1.0) / b }
}

impl Part {
    fn far(&self, p: Vec3) -> f32 {
        let q = self.turn.transpose() * (p - self.at);
        match self.form {
            Form::Ball(r) => ball(q, r),
            Form::Bone(b, r0, r1) => { let t = (q.dot(b) / b.length_squared()).clamp(0.0, 1.0); (q - b * t).length() - (r0 + (r1 - r0) * t) }
            Form::Ring(a, r) => { let d = (q.x * q.x + q.y * q.y).sqrt() - a; (d * d + q.z * q.z).sqrt() - r }
            Form::Shell(r, n, o) => { let (a, b) = (ball(q, r), q.dot(n) - o); let h = (0.5 + 0.5 * (a - b) / 0.06).clamp(0.0, 1.0); b + (a - b) * h + 0.06 * h * (1.0 - h) }
        }
    }
}

struct Bust { parts: Vec<Part>, seed: f32, weave: Weave }

#[derive(Clone, Copy, PartialEq)]
enum Weave { Plain, Stripes, Dots, Checks }

/// The head; everything on the face finds its place on it.
const HEAD: Vec3 = vec3(0.0, 0.12, 0.0);

impl Bust {
    fn add(&mut self, form: Form, at: Vec3, c: u32) -> &mut Part {
        let reach = match form { Form::Ball(r) | Form::Shell(r, ..) => r.max_element(), Form::Bone(b, r, s) => b.length() + r.max(s), Form::Ring(a, r) => a + r };
        self.parts.push(Part { form, at, turn: Mat3::IDENTITY, c: hex(c), k: 0.025, gloss: 0.10, skin: false, reach, dye: match c { DYE => 1, DYE2 => 2, _ => 0 } });
        self.parts.last_mut().unwrap()
    }
    fn bone(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, c: u32) -> &mut Part { self.add(Form::Bone(b - a, r0, r1), a, c) }
    fn orb(&mut self, at: Vec3, r: f32, c: u32) -> &mut Part { self.add(Form::Ball(Vec3::splat(r)), at, c) }
    fn egg(&mut self, at: Vec3, r: Vec3, c: u32) -> &mut Part { self.add(Form::Ball(r), at, c) }
    /// A line through some points.
    fn string(&mut self, p: &[Vec3], r: f32, c: u32) { for w in p.windows(2) { self.bone(w[0], w[1], r, r, c).k = 0.004; } }

    /// Distance, colour, gloss, dye.
    fn look(&self, p: Vec3) -> (f32, Vec3, f32, u8) {
        let (mut d, mut near, mut c, mut g, mut dye) = (9.0f32, 9.0f32, Vec3::ZERO, 0.0, 0);
        for q in &self.parts {
            if (p - q.at).length() - q.reach > d + 0.1 { continue }
            let e = q.far(p);
            if e < near {
                near = e;
                g = q.gloss;
                dye = q.dye;
                c = q.c;
                if q.skin {
                    // Warm cheeks and a warm nose.
                    let b = [-0.33f32, 0.33].iter().map(|x| (-(p - vec3(*x, -0.06, 0.45)).length_squared() * 26.0).exp()).sum::<f32>();
                    c = c.lerp(c * vec3(1.05, 0.50, 0.44), (b * 0.62).min(0.7));
                }
            }
            let h = (0.5 + 0.5 * (d - e) / q.k).clamp(0.0, 1.0);
            d = d + (e - d) * h - q.k * h * (1.0 - h);
        }
        (d, c, g, dye)
    }
    fn dist(&self, p: Vec3) -> f32 {
        let d = self.look(p).0;
        // Traces of the fingers.
        if d < 0.08 { d + 0.010 * noise(p * 3.3 + Vec3::splat(self.seed)) + 0.0035 * noise(p * vec3(11.0, 17.0, 11.0) + Vec3::splat(self.seed * 2.0)) } else { d }
    }

    fn light(&self, o: Vec3) -> Option<(Vec3, u8)> {
        let dir = vec3(0.0, 0.0, -1.0);
        let mut t = 0.0;
        for _ in 0..110 {
            let p = o + dir * t;
            let d = self.dist(p);
            if d < 0.0012 {
                let e = 0.004;
                let g = |v: Vec3| self.dist(p + v * e) - self.dist(p - v * e);
                let n = vec3(g(Vec3::X), g(Vec3::Y), g(Vec3::Z)).normalize_or(Vec3::Z);
                let (_, c, gloss, mut dye) = self.look(p);
                if dye == 1 {
                    let a = p.x.atan2(p.z + 0.35);
                    let on = match self.weave {
                        Weave::Plain => false,
                        Weave::Stripes => (p.y * 4.6).rem_euclid(1.0) < 0.42,
                        Weave::Dots => { let (u, v) = (a * 3.6, p.y * 4.4); let u = u + 0.5 * v.floor().rem_euclid(2.0); let (u, v) = (u.rem_euclid(1.0) - 0.5, v.rem_euclid(1.0) - 0.5); u * u + v * v < 0.055 }
                        Weave::Checks => ((a * 4.0).rem_euclid(1.0) < 0.5) != ((p.y * 4.0).rem_euclid(1.0) < 0.5),
                    };
                    if on { dye = 2; }
                }
                let key = vec3(-0.50, 0.72, 0.62).normalize();
                let mut shade = 1.0f32;
                let mut s = 0.03;
                while s < 1.6 { let h = self.dist(p + n * 0.012 + key * s); shade = shade.min(h * 7.0 / s); if shade < 0.01 { break } s += h.clamp(0.02, 0.15); }
                let shade = smooth(0.0, 1.0, shade.clamp(0.0, 1.0));
                let ao = (0..5).map(|i| { let h = 0.03 + 0.09 * i as f32; (h - self.dist(p + n * h)).max(0.0) * 0.75f32.powi(i) }).sum::<f32>();
                let ao = (1.0 - 1.5 * ao).clamp(0.12, 1.0);
                // Light goes a little way into clay, so the edge of the shadow is soft and warm.
                let wrap = ((n.dot(key) + 0.28) / 1.28).max(0.0);
                let warm = vec3(1.0, 0.94, 0.84) * 1.85 * wrap * (0.12 + 0.88 * shade);
                let sky = vec3(0.62, 0.72, 0.80) * (0.52 + 0.32 * n.y) * ao;
                let floor = vec3(0.55, 0.40, 0.28) * (0.5 - 0.5 * n.y) * 0.45 * ao;
                let rim = vec3(1.0, 0.86, 0.66) * f32::powi(1.0 - n.z, 3) * smooth(-0.2, 0.7, n.x * 0.7 + n.y * 0.5) * 0.55 * ao;
                let half = (key + Vec3::Z).normalize();
                let sharp = if gloss > 0.5 { 90.0 } else { 16.0 };
                let shine = n.dot(half).max(0.0).powf(sharp) * gloss * (0.3 + 0.7 * shade);
                return Some((c * (warm + sky + floor + rim) + Vec3::splat(shine), dye));
            }
            t += d * 0.72;
            if t > 5.0 { break }
        }
        None
    }
}

/// How the face looks: calm, eyes closed, happy; or only the arm.
#[derive(Clone, Copy, PartialEq)]
enum Mood { Calm, Blink, Happy, Arm }

struct Who { skin: u32, hair: u32, cloth: u32, brow: f32, head: Vec3, eye: f32, lip: u32 }

struct Face { nose: f32, small: f32, brow: u32, lashes: bool, lips: bool, wide: f32 }

/// The bare head, to find places on it.
struct Skull(Bust);
impl Skull {
    /// A place on the face, `out` before the skin.
    fn on(&self, x: f32, y: f32, out: f32) -> Vec3 {
        let mut z = 1.0f32;
        for _ in 0..40 { z -= self.0.look(vec3(x, y, z)).0 * 0.8; if z < 0.0 { break } }
        vec3(x, y, z.max(0.0) + out)
    }
}

/// Head, face and shoulders without hair; or only the arm.
fn plain(w: &Who, f: &Face, mood: Mood, seed: f32) -> (Bust, Option<Skull>) {
    let mut b = Bust { parts: Vec::new(), seed, weave: Weave::Plain };
    if mood == Mood::Arm {
        // The sleeve comes from below, the paddle is large enough for a number.
        b.bone(vec3(0.16, -1.9, 0.0), vec3(0.03, -0.92, 0.0), 0.25, 0.19, w.cloth);
        let mut cuff = Form::Ring(0.15, 0.055);
        if let Form::Ring(a, _) = &mut cuff { *a = 0.15; }
        b.add(cuff, vec3(0.02, -0.88, 0.0), w.cloth).turn = Mat3::from_rotation_x(1.5);
        b.bone(vec3(0.02, -0.9, 0.0), vec3(0.0, -0.62, 0.03), 0.115, 0.12, w.skin);
        b.bone(vec3(0.0, -0.75, 0.0), vec3(0.0, 0.25, 0.0), 0.055, 0.055, 0x9A6238);
        b.egg(vec3(0.0, -0.50, 0.0), vec3(0.16, 0.16, 0.12), w.skin);
        for k in 0..4 { let y = -0.60 + 0.078 * k as f32; b.bone(vec3(-0.13, y, 0.03), vec3(0.10, y + 0.01, 0.12), 0.046, 0.044, w.skin).k = 0.012; }
        b.bone(vec3(0.13, -0.52, 0.04), vec3(0.06, -0.33, 0.12), 0.05, 0.045, w.skin);
        b.egg(vec3(0.0, 0.72, 0.0), vec3(0.72, 0.72, 0.075), 0xB57A46);
        b.egg(vec3(0.0, 0.72, 0.045), vec3(0.60, 0.60, 0.055), 0xF5EBD8);
        return (b, None);
    }
    let h = w.head;
    b.add(Form::Ball(h), HEAD, w.skin).skin = true;
    // Jaw and cheeks keep it from being an egg.
    b.egg(vec3(0.0, -0.17, 0.08), vec3(h.x * 0.82, 0.36, 0.46), w.skin).k = 0.16;
    b.parts.last_mut().unwrap().skin = true;
    let skull = Skull(Bust { parts: b.parts.clone(), seed: 0.0, weave: Weave::Plain });
    let on = |x: f32, y: f32, out: f32| skull.on(x, y, out);
    for s in [-1.0f32, 1.0] {
        let e = b.egg(vec3(h.x * 0.98 * s, 0.08, -0.02), vec3(0.075, 0.145, 0.10), w.skin);
        e.k = 0.05;
        b.egg(vec3(h.x * 1.05 * s, 0.08, 0.055), vec3(0.03, 0.075, 0.03), w.lip).k = 0.05;
    }
    b.bone(vec3(0.0, -0.40, -0.04), vec3(0.0, -0.95, -0.06), 0.27, 0.32, w.skin);
    // Shoulders.
    let small = f.small;
    b.egg(vec3(0.0, -1.56, -0.05), vec3(1.04 * small, 0.88, 0.54), w.cloth);
    b.add(Form::Ring(0.32, 0.080), vec3(0.0, -0.76, 0.0), w.cloth).turn = Mat3::from_rotation_x(1.35);
    let nose = f.nose;
    let q = b.egg(on(0.0, 0.00, 0.035), vec3(nose, nose * 0.9, nose * 0.95), w.skin);
    q.k = 0.05;
    q.c *= vec3(1.0, 0.80, 0.76);
    let ink = 0x1C1514;
    for s in [-1.0f32, 1.0] {
        let x = 0.225 * s;
        match mood {
            Mood::Blink => { let p: Vec<Vec3> = (0..=6).map(|k| { let t = k as f32 / 3.0 - 1.0; on(x + t * 0.085, 0.145 - 0.035 * (1.0 - t * t), 0.012) }).collect(); b.string(&p, 0.017, ink); }
            _ => {
                let e = w.eye * if mood == Mood::Happy { 1.08 } else { 1.0 };
                let q = b.egg(on(x, 0.155, -0.002), vec3(e, e * 1.28, 0.045), ink);
                (q.gloss, q.k) = (0.9, 0.004);
                b.orb(on(x - e * 0.34, 0.155 + e * 0.50, 0.036), e * 0.27, 0xFFFFFF).k = 0.002;
            }
        }
        let up = if mood == Mood::Happy { 0.055 } else { 0.0 };
        let p: Vec<Vec3> = (0..=5).map(|k| { let t = k as f32 / 5.0; on(s * (0.125 + 0.21 * t), 0.335 + up + 0.055 * (t * 2.6).sin() - 0.03 * t, 0.018) }).collect();
        b.string(&p, w.brow, f.brow);
        // Lashes.
        if f.lashes && mood != Mood::Blink { b.string(&[on(x + s * w.eye * 0.7, 0.215, 0.02), on(x + s * (w.eye + 0.055), 0.262, 0.022)], 0.012, ink); }
    }
    // Mouth.
    if mood == Mood::Happy {
        let m = on(0.0, -0.235, -0.012);
        b.egg(m, vec3(0.155, 0.095, 0.045), 0x4A1716).k = 0.006;
        b.egg(m + vec3(0.0, 0.046, 0.016), vec3(0.092, 0.024, 0.030), 0xFFF8EC).k = 0.004;
        b.egg(m + vec3(0.0, -0.050, 0.020), vec3(0.085, 0.034, 0.028), 0xC85A56).k = 0.004;
        let p: Vec<Vec3> = (0..=8).map(|k| { let t = k as f32 / 4.0 - 1.0; on(t * 0.175, -0.255 - 0.080 * (1.0 - t * t) + 0.045, 0.012) }).collect();
        if f.lips { b.string(&p.iter().map(|q| *q - vec3(0.0, 0.062, -0.012)).collect::<Vec<_>>(), 0.024, w.lip); }
    } else {
        let wide = f.wide;
        let p: Vec<Vec3> = (0..=8).map(|k| { let t = k as f32 / 4.0 - 1.0; on(t * wide, -0.225 - 0.052 * (1.0 - t * t), 0.008) }).collect();
        b.string(&p, if f.lips { 0.030 } else { 0.019 }, w.lip);
    }
    (b, Some(skull))
}

fn person(i: usize, mood: Mood) -> Bust {
    let w = [
        Who { skin: 0xEBC0A0, hair: 0xC9C5C2, cloth: 0x7D5A8A, brow: 0.030, head: vec3(0.61, 0.64, 0.58), eye: 0.062, lip: 0x9C4A48 },
        Who { skin: 0xE0A080, hair: 0xE9E4DA, cloth: 0x2F4664, brow: 0.050, head: vec3(0.62, 0.68, 0.58), eye: 0.058, lip: 0x8A3F38 },
        Who { skin: 0xF0C4A2, hair: 0xB0602C, cloth: 0xE0AE3C, brow: 0.024, head: vec3(0.64, 0.60, 0.58), eye: 0.082, lip: 0xA84C48 },
        Who { skin: 0xD8A078, hair: 0x3A2A22, cloth: 0xEFEBE2, brow: 0.046, head: vec3(0.66, 0.66, 0.60), eye: 0.060, lip: 0x8A4038 },
        Who { skin: 0xE8BE94, hair: 0x2A2628, cloth: 0x4C705A, brow: 0.030, head: vec3(0.57, 0.68, 0.56), eye: 0.060, lip: 0x96504A },
        Who { skin: 0x8A5638, hair: 0x241C1A, cloth: 0xB6503C, brow: 0.040, head: vec3(0.59, 0.68, 0.57), eye: 0.064, lip: 0x5E2A26 },
        Who { skin: 0xC98A60, hair: 0x2C1E1C, cloth: 0xA03C5E, brow: 0.026, head: vec3(0.55, 0.66, 0.55), eye: 0.070, lip: 0xB03038 },
        Who { skin: 0xF0CBA6, hair: 0x2E2624, cloth: 0x64864E, brow: 0.026, head: vec3(0.60, 0.62, 0.56), eye: 0.066, lip: 0xA85450 },
        Who { skin: 0xEBB898, hair: 0xBC6530, cloth: 0x3C6C94, brow: 0.042, head: vec3(0.57, 0.70, 0.56), eye: 0.058, lip: 0x93473F },
        Who { skin: 0x70422C, hair: 0x2A1C18, cloth: 0xC87832, brow: 0.032, head: vec3(0.63, 0.65, 0.58), eye: 0.068, lip: 0x8C2F34 },
    ].into_iter().nth(i).unwrap();
    let f = Face {
        nose: match i { 1 => 0.135, 2 => 0.080, 3 => 0.130, 6 | 7 => 0.082, _ => 0.105 }, small: if i == 2 { 0.82 } else { 1.0 }, brow: if i == 9 || i == 5 { 0x1E1614 } else { w.hair },
        lashes: matches!(i, 6 | 9 | 0), lips: matches!(i, 6 | 9), wide: if matches!(i, 2 | 5 | 9) { 0.165 } else { 0.135 },
    };
    let (mut b, skull) = plain(&w, &f, mood, i as f32 * 3.7 + 1.3);
    let Some(skull) = skull else { return b };
    let on = |x: f32, y: f32, out: f32| skull.on(x, y, out);
    let h = w.head;
    // What makes everybody themselves.
    let shell = |b: &mut Bust, grow: f32, n: Vec3, o: f32| { b.add(Form::Shell(h * grow, n.normalize(), o), HEAD + vec3(0.0, 0.02, -0.02), w.hair); };
    let glasses = |b: &mut Bust, r: f32, c: u32| {
        for s in [-1.0f32, 1.0] {
            let m = on(0.225 * s, 0.150, 0.055);
            let q = b.add(Form::Ring(r, 0.019), m, c);
            (q.turn, q.k, q.gloss) = (Mat3::from_rotation_y(0.28 * s), 0.004, 0.7);
            b.string(&[m + vec3(r * s, 0.03, -0.04), vec3(h.x * 1.05 * s, 0.17, 0.05)], 0.016, c);
        }
        b.string(&[on(-0.225 + r, 0.17, 0.075), on(0.0, 0.195, 0.085), on(0.225 - r, 0.17, 0.075)], 0.017, c);
    };
    let curls = |b: &mut Bust, n: usize, r: f32, low: f32, grow: f32| {
        for k in 0..n {
            let y = 1.0 - (1.0 - low) * (k as f32 + 0.5) / n as f32;
            let a = k as f32 * 2.39996;
            let s = (1.0 - y * y).max(0.0).sqrt();
            let d = vec3(a.sin() * s, y, a.cos() * s);
            // The face stays free.
            if d.z > 0.35 && d.y < 0.62 { continue }
            b.orb(HEAD + vec3(0.0, 0.03, -0.03) + d * h * grow, r * (0.88 + 0.24 * hash(k as i32, 7, 3)), w.hair).k = 0.03;
        }
    };
    match i {
        0 => {
            shell(&mut b, 1.09, vec3(0.0, -0.62, 0.80), 0.02);
            b.orb(vec3(0.0, 0.92, -0.16), 0.24, w.hair);
            for s in [-1.0f32, 1.0] { b.egg(vec3(0.27 * s, 0.60, 0.30), vec3(0.30, 0.15, 0.20), w.hair).turn = Mat3::from_rotation_z(-0.45 * s); }
            glasses(&mut b, 0.150, 0x8A6A36);
            for k in 0..9 { let a = -1.25 + k as f32 * 0.31; b.orb(vec3(a.sin() * 0.36, -0.93 - 0.10 * a.cos(), 0.24 + 0.17 * a.cos()), 0.046, 0xF3ECDF).gloss = 0.6; }
        }
        1 => {
            // The beard goes around the mouth.
            for k in 0..46 {
                let (u, v) = ((k % 9) as f32 / 8.0 * 2.0 - 1.0, (k / 9) as f32 / 4.0);
                let x = u * (0.60 - 0.26 * v);
                if x.abs() < 0.20 && v < 0.3 { continue }
                let y = -0.10 - 0.52 * v - 0.10 * (1.0 - u * u) + 0.14 * u * u;
                b.orb(vec3(x, y, (0.50 - 0.42 * u * u + 0.03 * v).max(0.02)), 0.135, w.hair).k = 0.05;
            }
            for s in [-1.0f32, 1.0] { b.bone(on(0.03 * s, -0.120, 0.05), on(0.27 * s, -0.185, 0.02), 0.075, 0.035, w.hair); }
            cap(&mut b, h, 0x2B3E5A, 0x171C26, 0xF1EBDC);
            for s in [-1.0f32, 1.0] { b.orb(vec3(0.30 * s, -1.12, 0.50), 0.060, 0xD6A63C).gloss = 0.8; }
        }
        2 => {
            shell(&mut b, 1.09, vec3(0.0, -0.55, 0.84), 0.12);
            for k in 0..5 { let x = -0.34 + 0.17 * k as f32; b.bone(vec3(x * 0.6, 0.70, 0.30), on(x, 0.44 - 0.03 * (k % 2) as f32, 0.03), 0.12, 0.050, w.hair); }
            for s in [-1.0f32, 1.0] {
                b.orb(vec3(0.66 * s, 0.38, -0.05), 0.085, 0xC8453A);
                b.egg(vec3(0.86 * s, 0.24, -0.05), vec3(0.17, 0.25, 0.17), w.hair).turn = Mat3::from_rotation_z(0.55 * s);
                b.bone(vec3(0.93 * s, 0.08, -0.05), vec3(1.0 * s, -0.12, -0.03), 0.12, 0.03, w.hair);
                for (x, y) in [(0.26, -0.02), (0.33, 0.03), (0.38, -0.04)] { b.orb(on(x * s, y, -0.008), 0.018, 0xB87850).k = 0.002; }
            }
            for s in [-1.0f32, 1.0] { b.bone(vec3(0.34 * s, -0.86, 0.30), vec3(0.30 * s, -1.6, 0.52), 0.07, 0.07, 0x5878A0); }
        }
        3 => {
            shell(&mut b, 1.05, vec3(0.0, -0.30, 0.95), -0.02);
            for s in [-1.0f32, 1.0] { b.bone(on(0.02 * s, -0.115, 0.07), on(0.20 * s, -0.150, 0.055), 0.070, 0.062, w.hair); b.bone(on(0.20 * s, -0.150, 0.055), on(0.36 * s, -0.050, 0.03), 0.058, 0.020, w.hair); }
            b.bone(vec3(0.0, 0.50, -0.02), vec3(0.0, 0.80, -0.03), 0.60, 0.56, 0xF4F0E6);
            for k in 0..8 { let a = k as f32 / 8.0 * 6.283; b.orb(vec3(0.38 * a.sin(), 1.12, 0.36 * a.cos() - 0.03), 0.27, 0xF8F4EA).k = 0.05; }
            b.orb(vec3(0.0, 1.22, -0.02), 0.33, 0xF8F4EA);
            b.bone(vec3(-0.30, -0.84, 0.32), vec3(0.18, -1.02, 0.44), 0.10, 0.07, 0xC04A38);
            b.bone(vec3(0.30, -0.84, 0.32), vec3(-0.10, -1.05, 0.44), 0.10, 0.07, 0xC04A38);
        }
        4 => {
            shell(&mut b, 1.08, vec3(0.0, -0.50, 0.86), 0.10);
            b.egg(vec3(-0.12, 0.70, 0.26), vec3(0.42, 0.17, 0.26), w.hair).turn = Mat3::from_rotation_z(0.18);
            b.egg(vec3(0.38, 0.58, 0.24), vec3(0.20, 0.20, 0.22), w.hair).turn = Mat3::from_rotation_z(-0.7);
            for s in [-1.0f32, 1.0] { b.bone(vec3(0.57 * s, 0.35, 0.10), vec3(0.58 * s, 0.10, 0.12), 0.075, 0.035, 0x8C8884); }
            glasses(&mut b, 0.140, 0x241E1C);
            b.egg(vec3(0.0, -1.35, 0.32), vec3(0.24, 0.5, 0.20), 0xF1EADB);
            for s in [-1.0f32, 1.0] { b.bone(vec3(0.03 * s, -0.86, 0.43), vec3(0.19 * s, -0.86, 0.41), 0.045, 0.10, 0xB8862E); }
            b.orb(vec3(0.0, -0.86, 0.46), 0.055, 0xB8862E);
        }
        5 => {
            curls(&mut b, 120, 0.105, 0.10, 1.02);
            for k in 0..19 { let u = k as f32 / 9.0 - 1.0; let a = u * 1.35; b.orb(vec3(a.sin() * h.x * 0.94, -0.46 + 0.40 * (1.0 - a.cos()) * 1.15, 0.20 + 0.27 * a.cos()), 0.095, w.hair).k = 0.05; }
            b.add(Form::Ring(0.42, 0.12), vec3(0.0, -0.84, -0.06), 0xA04432).turn = Mat3::from_rotation_x(1.2);
            for s in [-1.0f32, 1.0] { b.bone(vec3(0.12 * s, -0.94, 0.40), vec3(0.14 * s, -1.30, 0.50), 0.022, 0.022, 0xF0E6D4); }
        }
        6 => {
            shell(&mut b, 1.08, vec3(0.0, -0.52, 0.85), 0.05);
            b.egg(vec3(0.0, 0.94, -0.06), vec3(0.27, 0.23, 0.25), w.hair);
            b.add(Form::Ring(0.17, 0.05), vec3(0.0, 0.74, -0.05), 0xC8A23C).turn = Mat3::from_rotation_x(1.5);
            for s in [-1.0f32, 1.0] { b.egg(vec3(0.24 * s, 0.61, 0.28), vec3(0.32, 0.12, 0.20), w.hair).turn = Mat3::from_rotation_z(-0.55 * s); let q = b.add(Form::Ring(0.085, 0.022), vec3(0.58 * s, -0.17, 0.05), 0xDCAE3E); q.gloss = 0.9; }
            flower(&mut b, vec3(0.46, 0.60, 0.30), 0xD23B3E, 0xF0C04A, 0.10);
            b.egg(vec3(0.0, -1.05, 0.05), vec3(0.52, 0.32, 0.36), w.skin);
        }
        7 => {
            shell(&mut b, 1.10, vec3(0.0, -0.25, 0.97), 0.18);
            for s in [-1.0f32, 1.0] { b.egg(vec3(0.58 * s, -0.10, 0.06), vec3(0.12, 0.44, 0.24), w.hair); }
            for k in 0..7 { let x = -0.36 + 0.12 * k as f32; b.bone(vec3(x, 0.55, 0.36), on(x, 0.40, 0.03), 0.10, 0.060, w.hair); }
            let straw = 0xDDB468;
            let q = b.egg(vec3(0.0, 0.62, 0.0), vec3(1.12, 0.075, 0.98), straw);
            q.turn = Mat3::from_rotation_x(0.16);
            b.egg(vec3(0.0, 0.76, -0.04), vec3(0.58, 0.40, 0.56), straw);
            b.add(Form::Ring(0.57, 0.055), vec3(0.0, 0.72, -0.03), 0x6E8E52).turn = Mat3::from_rotation_x(1.5708 + 0.05);
            flower(&mut b, vec3(-0.40, 0.76, 0.44), 0xF2A0A8, 0xF6D060, 0.085);
            for s in [-1.0f32, 1.0] { b.bone(vec3(0.36 * s, -0.84, 0.30), vec3(0.32 * s, -1.6, 0.52), 0.08, 0.08, 0x8A5A38); }
        }
        8 => {
            shell(&mut b, 1.06, vec3(0.0, -0.40, 0.92), 0.0);
            for s in [-1.0f32, 1.0] { b.bone(vec3(0.57 * s, 0.30, 0.12), vec3(0.55 * s, -0.10, 0.16), 0.085, 0.055, w.hair); b.bone(on(0.02 * s, -0.115, 0.055), on(0.25 * s, -0.165, 0.035), 0.072, 0.030, w.hair); }
            cap(&mut b, h, 0x35628A, 0x1E2A38, 0xD6A63C);
            b.bone(vec3(-0.62, -0.90, 0.22), vec3(0.45, -1.75, 0.60), 0.070, 0.070, 0x7A4A2C);
            b.bone(vec3(0.0, -0.84, 0.36), vec3(0.0, -1.22, 0.50), 0.06, 0.09, 0xB04038);
        }
        _ => {
            // A cloth wound around the hair, with a knot.
            b.add(Form::Shell(h * 1.14, vec3(0.0, -0.66, 0.75).normalize(), -0.06), HEAD + vec3(0.0, 0.04, -0.03), 0xD8703A);
            for (k, c) in [0xE2A23C, 0xC2483A, 0x3F8C84].into_iter().enumerate() { let q = b.add(Form::Ring(0.60 - 0.075 * k as f32, 0.070), vec3(0.0, 0.47 + 0.155 * k as f32, -0.03), c); q.turn = Mat3::from_rotation_z(0.10 - 0.1 * k as f32) * Mat3::from_rotation_x(1.42); }
            b.orb(vec3(0.05, 0.98, 0.05), 0.24, 0xD8703A);
            b.egg(vec3(0.28, 1.04, 0.06), vec3(0.20, 0.11, 0.11), 0xE2A23C).turn = Mat3::from_rotation_z(0.6);
            b.egg(vec3(-0.18, 1.08, 0.06), vec3(0.20, 0.11, 0.11), 0xC2483A).turn = Mat3::from_rotation_z(-0.6);
            for s in [-1.0f32, 1.0] { let q = b.add(Form::Ring(0.115, 0.028), vec3(0.65 * s, -0.19, 0.05), 0xE0B040); q.gloss = 0.9; }
            for k in 0..11 { let a = -1.3 + k as f32 * 0.26; b.orb(vec3(a.sin() * 0.40, -0.92 - 0.14 * a.cos(), 0.22 + 0.20 * a.cos()), 0.058, [0x3F8C84, 0xE8C050, 0xC2483A][k % 3]).gloss = 0.6; }
        }
    }
    b
}

fn cap(b: &mut Bust, h: Vec3, top: u32, peak: u32, badge: u32) {
    b.bone(vec3(0.0, 0.47, -0.03), vec3(0.0, 0.62, -0.04), h.x * 0.99, h.x * 0.98, top);
    b.egg(vec3(0.0, 0.82, -0.02), vec3(0.80, 0.25, 0.70), top);
    b.add(Form::Ring(h.x * 0.985, 0.060), vec3(0.0, 0.53, -0.02), peak).turn = Mat3::from_rotation_x(1.5708);
    b.egg(vec3(0.0, 0.475, 0.56), vec3(0.46, 0.055, 0.30), peak).turn = Mat3::from_rotation_x(0.32);
    b.parts.last_mut().unwrap().gloss = 0.5;
    let q = b.egg(vec3(0.0, 0.75, 0.62), vec3(0.13, 0.13, 0.06), badge);
    q.gloss = 0.7;
}

fn flower(b: &mut Bust, m: Vec3, c: u32, mid: u32, r: f32) {
    for k in 0..6 { let a = k as f32 / 6.0 * 6.283; b.egg(m + vec3(a.cos() * r, a.sin() * r, 0.0), vec3(r * 0.72, r * 0.72, r * 0.45), c).k = 0.01; }
    b.orb(m + vec3(0.0, 0.0, r * 0.4), r * 0.5, mid).k = 0.006;
}

/// Pictures in a grid, and which parts of them are dyed.
fn cells(jobs: &[usize], fine: usize, make: impl Fn(usize) -> Bust + Sync) -> Vec<(usize, Vec<u8>, Vec<u8>)> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(2).max(2));
    std::thread::scope(|s| {
        (0..threads).map(|_| s.spawn(|| {
            let mut mine = Vec::new();
            while let Some(k) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let b = make(*k);
                let (mut px, mut dyes) = (Vec::with_capacity(CELL * CELL * 4), Vec::with_capacity(CELL * CELL * 4));
                for y in 0..CELL { for x in 0..CELL {
                    let (mut c, mut a, mut dye) = (Vec3::ZERO, 0.0, [0.0f32; 3]);
                    for i in 0..fine * fine {
                        let u = (x as f32 + ((i % fine) as f32 + 0.5) / fine as f32) / CELL as f32;
                        let v = (y as f32 + ((i / fine) as f32 + 0.5) / fine as f32) / CELL as f32;
                        if let Some((l, d)) = b.light(vec3((u - 0.5) * 3.0, 1.60 - v * 3.0, 2.5)) { c += (l * 0.62).map(|c| ((c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14)).clamp(0.0, 1.0).powf(1.0 / 2.2)); a += 1.0; dye[d as usize] += 1.0; }
                    }
                    let c = if a > 0.0 { c / a } else { hex(0x8A6A50) };
                    let c = Vec3::splat(c.dot(vec3(0.3, 0.59, 0.11))).lerp(c, 0.80);
                    let byte = |v: f32| (v * 255.0 + 0.5) as u8;
                    px.extend([c.x, c.y, c.z, a / (fine * fine) as f32].map(byte));
                    let n = a.max(1.0);
                    dyes.extend([byte(dye[1] / n), byte(dye[2] / n), 0, 255]);
                } }
                mine.push((*k, px, dyes));
            }
            mine
        })).collect::<Vec<_>>().into_iter().flat_map(|t| t.join().unwrap()).collect()
    })
}

fn save(path: &str, w: usize, h: usize, px: &[u8]) {
    let mut e = png::Encoder::new(std::fs::File::create(path).unwrap(), w as u32, h as u32);
    e.set_color(png::ColorType::Rgba);
    e.write_header().unwrap().write_image_data(px).unwrap();
}
fn put(out: &mut [u8], w: usize, x: usize, y: usize, px: &[u8]) {
    for r in 0..CELL { out[((y + r) * w + x) * 4..][..CELL * 4].copy_from_slice(&px[r * CELL * 4..][..CELL * 4]); }
}
const MOODS: [Mood; 4] = [Mood::Calm, Mood::Blink, Mood::Happy, Mood::Arm];

/// Eight pictures in a row: two people with calm, blink, happy, arm.
pub fn paint(dir: &str, fine: usize, only: Option<usize>) {
    let (cols, rows) = (8, PEOPLE.div_ceil(2));
    let (w, h) = (cols * CELL, rows * CELL);
    let mut out = vec![0u8; w * h * 4];
    let jobs: Vec<usize> = (0..PEOPLE * 4).filter(|k| only.is_none_or(|o| k / 4 == o)).collect();
    for (k, px, _) in cells(&jobs, fine, |k| person(k / 4, MOODS[k % 4])) { put(&mut out, w, k % cols * CELL, k / cols * CELL, &px); }
    save(&format!("{dir}/faces.png"), w, h, &out);
}

/// The guests of the auction, one picture for each: the four moods, below them the dyes.
pub fn paint_guests(dir: &str, fine: usize) {
    let jobs: Vec<usize> = (0..GUESTS * 4).collect();
    let (w, h) = (4 * CELL, 2 * CELL);
    let mut out = vec![vec![0u8; w * h * 4]; GUESTS];
    for (k, px, dyes) in cells(&jobs, fine, |k| guest(k / 4, MOODS[k % 4])) {
        put(&mut out[k / 4], w, k % 4 * CELL, 0, &px);
        put(&mut out[k / 4], w, k % 4 * CELL, CELL, &dyes);
    }
    for (i, o) in out.iter().enumerate() { save(&format!("{dir}/guest{i:02}.png"), w, h, o); }
}

pub const GUESTS: usize = 24;

#[derive(Clone, Copy, PartialEq)]
enum Hair { None, Short, Bob, Long, Curls, Bun, Braids, Side, Tail, Spikes, Ring, Puffs, Knot }
#[derive(Clone, Copy, PartialEq)]
enum Hat { None, Beret, Top, Beanie, Bowler, Veil, Turban, Fedora, Wide, Flowers, Phones, Band, Cap }
#[derive(Clone, Copy, PartialEq)]
enum Beard { None, Lip, Goat, Full, Stubble }
#[derive(Clone, Copy, PartialEq)]
enum Dress { Sweater, Tie, Suit, Straps, Scarf, Hood, Beads, Buttons, Collar }

/// Somebody nobody knows. Clothes are left white, the game dyes them.
fn guest(i: usize, mood: Mood) -> Bust {
    use {Beard as B, Dress as D, Hair as H, Hat as A, Weave as W};
    let (pale, rose, tan, olive, brown, dark) = (0xF2CDAE, 0xE8B494, 0xD9A078, 0xC08A5E, 0x8C5A3C, 0x68402C);
    // Skin, hair colour, head, eyes, nose; hair, hat, beard, dress, weave; glasses, woman, child.
    type G = (u32, u32, [f32; 3], f32, f32, Hair, Hat, Beard, Dress, Weave, bool, bool, bool);
    let g: G = [
        (rose, 0xD8D4CE, [0.60, 0.68, 0.58], 0.056, 0.132, H::Ring, A::None, B::Lip, D::Suit, W::Plain, false, false, false),
        (pale, 0xA8432A, [0.57, 0.64, 0.56], 0.070, 0.082, H::Bob, A::Beret, B::None, D::Scarf, W::Stripes, false, true, false),
        (tan, 0x4A3426, [0.60, 0.67, 0.58], 0.062, 0.110, H::Short, A::Beanie, B::Stubble, D::Hood, W::Plain, false, false, false),
        (olive, 0x2A1E1A, [0.57, 0.65, 0.56], 0.072, 0.086, H::None, A::Veil, B::None, D::Sweater, W::Plain, false, true, false),
        (olive, 0x221A18, [0.60, 0.69, 0.58], 0.060, 0.120, H::None, A::Turban, B::Full, D::Buttons, W::Plain, false, false, false),
        (dark, 0x1E1614, [0.62, 0.60, 0.57], 0.082, 0.078, H::Braids, A::None, B::None, D::Straps, W::Stripes, false, true, true),
        (pale, 0x6A6460, [0.56, 0.72, 0.56], 0.056, 0.124, H::Short, A::Top, B::Goat, D::Suit, W::Plain, false, false, false),
        (pale, 0xE2C078, [0.56, 0.66, 0.55], 0.072, 0.080, H::Long, A::None, B::None, D::Beads, W::Plain, false, true, false),
        (brown, 0x201814, [0.60, 0.66, 0.58], 0.064, 0.112, H::Curls, A::Phones, B::None, D::Sweater, W::Stripes, false, false, false),
        (rose, 0xE6E2DC, [0.63, 0.62, 0.59], 0.058, 0.108, H::Curls, A::None, B::None, D::Beads, W::Dots, true, true, false),
        (pale, 0xD89A4A, [0.62, 0.60, 0.58], 0.080, 0.078, H::Spikes, A::None, B::None, D::Hood, W::Stripes, false, false, true),
        (olive, 0x2E221C, [0.59, 0.67, 0.58], 0.060, 0.122, H::Short, A::Fedora, B::Lip, D::Collar, W::Plain, false, false, false),
        (pale, 0x1E1A1C, [0.58, 0.64, 0.56], 0.066, 0.076, H::Tail, A::None, B::None, D::Collar, W::Checks, true, true, false),
        (brown, 0x241A18, [0.58, 0.64, 0.56], 0.074, 0.092, H::Puffs, A::None, B::None, D::Sweater, W::Dots, false, true, false),
        (rose, 0xDDBB74, [0.57, 0.70, 0.56], 0.060, 0.108, H::Side, A::None, B::None, D::Tie, W::Plain, false, false, false),
        (pale, 0x8A5632, [0.56, 0.65, 0.55], 0.074, 0.080, H::Long, A::Flowers, B::None, D::Buttons, W::Plain, false, true, false),
        (rose, 0xB25A2A, [0.64, 0.67, 0.60], 0.058, 0.130, H::None, A::None, B::Full, D::Collar, W::Checks, false, false, false),
        (rose, 0xE4E0DA, [0.61, 0.67, 0.58], 0.056, 0.126, H::Ring, A::Bowler, B::Lip, D::Tie, W::Plain, true, false, false),
        (tan, 0x7A4A8E, [0.58, 0.63, 0.56], 0.074, 0.084, H::Side, A::None, B::None, D::Sweater, W::Plain, false, true, false),
        (tan, 0x3A2820, [0.58, 0.68, 0.57], 0.060, 0.106, H::Knot, A::None, B::Full, D::Buttons, W::Stripes, false, false, false),
        (rose, 0x2A2022, [0.55, 0.67, 0.55], 0.070, 0.084, H::Bob, A::Wide, B::None, D::Beads, W::Plain, false, true, false),
        (rose, 0x7A4A2C, [0.63, 0.60, 0.58], 0.084, 0.076, H::Braids, A::Cap, B::None, D::Straps, W::Dots, false, true, true),
        (pale, 0x9A948E, [0.57, 0.70, 0.56], 0.056, 0.122, H::Side, A::None, B::Goat, D::Scarf, W::Plain, true, false, false),
        (olive, 0x2C1E1A, [0.58, 0.64, 0.56], 0.072, 0.088, H::Bun, A::Band, B::None, D::Straps, W::Checks, false, true, false),
    ][i];
    let (skin, hair, [hx, hy, hz], eye, nose, style, hat, beard, dress, weave, glasses, woman, child) = g;
    let w = Who { skin, hair, cloth: DYE, brow: if woman || child { 0.025 } else { 0.042 }, head: vec3(hx, hy, hz), eye, lip: if skin == dark || skin == brown { 0x6E302A } else if woman && !child { 0xB4403E } else { 0x99504A } };
    let f = Face { nose, small: if child { 0.82 } else { 1.0 }, brow: hair, lashes: woman, lips: woman && !child, wide: if child { 0.16 } else { 0.135 } };
    let (mut b, skull) = plain(&w, &f, mood, i as f32 * 2.9 + 40.0);
    b.weave = weave;
    let Some(skull) = skull else { return b };
    let on = |x: f32, y: f32, out: f32| skull.on(x, y, out);
    let h = w.head;
    let gold = 0xDCAE3E;
    let covered = matches!(hat, A::Beret | A::Top | A::Beanie | A::Bowler | A::Fedora | A::Wide | A::Cap);
    let shell = |b: &mut Bust, grow: f32, n: Vec3, o: f32, c: u32| { b.add(Form::Shell(h * grow, n.normalize(), o), HEAD + vec3(0.0, 0.02, -0.02), c); };
    let sides = |b: &mut Bust, low: f32, r: f32| for s in [-1.0f32, 1.0] { b.bone(vec3((h.x + 0.01) * s, 0.34, 0.06), vec3((h.x + 0.01) * s, low, 0.08), r, r * 0.7, hair); };
    match style {
        H::None => {}
        H::Short => { shell(&mut b, 1.06, vec3(0.0, -0.42, 0.90), 0.02, hair); sides(&mut b, 0.06, 0.08); }
        H::Bob => {
            shell(&mut b, 1.10, vec3(0.0, -0.32, 0.95), 0.14, hair);
            for s in [-1.0f32, 1.0] { b.egg(vec3(0.60 * s, -0.08, 0.02), vec3(0.14, 0.42, 0.28), hair); }
            for k in 0..7 { let x = -0.36 + 0.12 * k as f32; b.bone(vec3(x, 0.58, 0.34), on(x, 0.42, 0.03), 0.10, 0.060, hair); }
        }
        H::Long => {
            shell(&mut b, 1.09, vec3(0.0, -0.50, 0.86), 0.08, hair);
            for s in [-1.0f32, 1.0] {
                b.bone(vec3(0.10 * s, 0.76, 0.24), vec3(0.56 * s, 0.30, 0.24), 0.11, 0.12, hair);
                for (k, z) in [0.12f32, -0.08].into_iter().enumerate() { b.string(&[vec3(0.62 * s, 0.30, z), vec3(0.68 * s, -0.20, z), vec3((0.62 + 0.08 * k as f32) * s, -0.70, z + 0.08), vec3(0.58 * s, -1.16, z + 0.28)], 0.125, hair); }
            }
            for q in b.parts.iter_mut().rev().take(12) { q.k = 0.05; }
        }
        H::Curls | H::Puffs => {
            let (n, r, low) = if style == H::Curls { (130, if i == 8 { 0.13 } else { 0.115 }, -0.05) } else { (0, 0.0, 0.0) };
            for k in 0..n {
                let y = 1.0 - (1.0 - low) * (k as f32 + 0.5) / n as f32;
                let a = k as f32 * 2.39996;
                let s = (1.0 - y * y).max(0.0).sqrt();
                let d = vec3(a.sin() * s, y, a.cos() * s);
                if d.z > 0.30 && d.y < 0.60 { continue }
                b.orb(HEAD + vec3(0.0, 0.03, -0.03) + d * h * 1.04, r * (0.88 + 0.24 * hash(k as i32, 7, i as i32)), hair).k = 0.03;
            }
            if style == H::Puffs {
                shell(&mut b, 1.05, vec3(0.0, -0.50, 0.86), 0.03, hair);
                for s in [-1.0f32, 1.0] {
                    for k in 0..34 { let y = 1.0 - 2.0 * (k as f32 + 0.5) / 34.0; let a = k as f32 * 2.39996; let q = (1.0 - y * y).sqrt(); b.orb(vec3(0.56 * s, 0.74, -0.10) + vec3(a.sin() * q, y, a.cos() * q) * 0.24, 0.085, hair).k = 0.03; }
                    b.orb(vec3(0.42 * s, 0.60, -0.04), 0.10, DYE2);
                }
            }
        }
        H::Bun | H::Knot | H::Tail => {
            shell(&mut b, 1.07, vec3(0.0, -0.52, 0.85), 0.04, hair);
            match style {
                H::Bun => { b.egg(vec3(0.0, 0.96, -0.08), vec3(0.29, 0.25, 0.26), hair); }
                H::Knot => { b.orb(vec3(0.0, 0.92, -0.05), 0.17, hair); b.add(Form::Ring(0.11, 0.04), vec3(0.0, 0.78, -0.04), DYE2).turn = Mat3::from_rotation_x(1.5); sides(&mut b, 0.08, 0.07); }
                _ => {
                    b.string(&[vec3(0.30, 0.80, -0.30), vec3(0.72, 0.74, -0.34), vec3(0.92, 0.30, -0.30), vec3(0.88, -0.30, -0.22)], 0.14, hair);
                    b.orb(vec3(0.42, 0.80, -0.24), 0.13, DYE2);
                    for k in 0..6 { let x = -0.32 + 0.128 * k as f32; b.bone(vec3(x, 0.64, 0.30), on(x, 0.45, 0.03), 0.10, 0.055, hair); }
                }
            }
        }
        H::Braids => {
            shell(&mut b, 1.07, vec3(0.0, -0.50, 0.86), 0.05, hair);
            for s in [-1.0f32, 1.0] {
                for k in 0..6 { let t = k as f32 / 5.0; b.orb(vec3((0.64 + 0.10 * (t * 3.0).sin()) * s, 0.10 - 0.86 * t, 0.06 + 0.22 * t), 0.125 - 0.03 * t, hair).k = 0.02; }
                b.orb(vec3(0.66 * s, -0.86, 0.32), 0.085, DYE2);
            }
        }
        H::Side => {
            shell(&mut b, 1.07, vec3(0.0, -0.46, 0.88), 0.05, hair);
            b.egg(vec3(-0.12, 0.70, 0.26), vec3(0.44, 0.17, 0.27), hair).turn = Mat3::from_rotation_z(0.18);
            b.egg(vec3(0.38, 0.58, 0.24), vec3(0.21, 0.21, 0.22), hair).turn = Mat3::from_rotation_z(-0.7);
            sides(&mut b, if woman { -0.10 } else { 0.08 }, 0.09);
        }
        H::Spikes => {
            shell(&mut b, 1.05, vec3(0.0, -0.46, 0.88), 0.03, hair);
            for k in 0..26 {
                let y = 1.0 - 0.62 * (k as f32 + 0.5) / 26.0;
                let a = k as f32 * 2.39996;
                let s = (1.0 - y * y).sqrt();
                let d = vec3(a.sin() * s, y, a.cos() * s);
                if d.z > 0.4 && d.y < 0.66 { continue }
                let p = HEAD + d * h;
                b.bone(p, p + (d + vec3(0.25, 0.3, 0.1)) * 0.20, 0.12, 0.022, hair).k = 0.03;
            }
        }
        H::Ring => for s in [-1.0f32, 1.0] { for k in 0..7 { let a = 0.75 + k as f32 * 0.24; b.orb(vec3(a.sin() * (h.x + 0.05) * s, 0.16 + 0.05 * (k % 2) as f32, a.cos() * 0.46), 0.12, hair).k = 0.05; } },
    }
    match beard {
        B::None => {}
        B::Lip | B::Goat | B::Full => {
            for s in [-1.0f32, 1.0] { b.bone(on(0.03 * s, -0.120, 0.05), on(0.25 * s, -0.160, 0.03), 0.070, if beard == B::Lip { 0.045 } else { 0.030 }, hair); if beard == B::Lip { b.bone(on(0.25 * s, -0.160, 0.03), on(0.37 * s, -0.070, 0.03), 0.045, 0.018, hair); } }
            if beard == B::Goat { for k in 0..5 { let t = k as f32 / 4.0; b.orb(vec3(0.0, -0.44 - 0.26 * t, 0.50 - 0.05 * t), 0.13 - 0.07 * t, hair).k = 0.05; } }
            if beard == B::Full { for k in 0..46 {
                let (u, v) = ((k % 9) as f32 / 8.0 * 2.0 - 1.0, (k / 9) as f32 / 4.0);
                let x = u * (0.60 - 0.26 * v);
                if x.abs() < 0.20 && v < 0.3 { continue }
                let y = -0.10 - 0.52 * v - 0.10 * (1.0 - u * u) + 0.14 * u * u;
                b.orb(vec3(x, y, (0.50 - 0.42 * u * u + 0.03 * v).max(0.02)), 0.125, hair).k = 0.05;
            } }
        }
        B::Stubble => for k in 0..19 { let u = k as f32 / 9.0 - 1.0; let a = u * 1.35; b.orb(vec3(a.sin() * h.x * 0.94, -0.46 + 0.46 * (1.0 - a.cos()), 0.20 + 0.27 * a.cos()), 0.080, hair).k = 0.06; },
    }
    if glasses {
        let r = 0.145;
        let c = if i == 12 { 0xB8862E } else { 0x2A2422 };
        for s in [-1.0f32, 1.0] {
            let m = on(0.225 * s, 0.150, 0.055);
            let q = b.add(Form::Ring(r, 0.019), m, c);
            (q.turn, q.k, q.gloss) = (Mat3::from_rotation_y(0.28 * s), 0.004, 0.7);
            b.string(&[m + vec3(r * s, 0.03, -0.04), vec3(h.x * 1.05 * s, 0.17, 0.05)], 0.016, c);
        }
        b.string(&[on(-0.225 + r, 0.17, 0.075), on(0.0, 0.195, 0.085), on(0.225 - r, 0.17, 0.075)], 0.017, c);
    }
    let flat = |t: f32| Mat3::from_rotation_x(1.5708 + t);
    let brim = |b: &mut Bust, y: f32, r: Vec3, c: u32| { b.egg(vec3(0.0, y, 0.0), r, c).turn = Mat3::from_rotation_x(0.12); };
    match hat {
        A::None => {}
        A::Beret => { b.egg(vec3(0.14, 0.72, -0.02), vec3(0.76, 0.24, 0.68), DYE2).turn = Mat3::from_rotation_z(-0.22); b.bone(vec3(0.22, 0.92, -0.02), vec3(0.26, 1.04, -0.02), 0.035, 0.03, DYE2); }
        A::Top => { b.bone(vec3(0.0, 0.70, -0.02), vec3(0.0, 0.88, -0.03), 0.47, 0.49, DYE2); b.egg(vec3(0.0, 1.24, -0.03), vec3(0.54, 0.13, 0.52), DYE2).k = 0.10; brim(&mut b, 0.52, vec3(0.86, 0.07, 0.80), DYE2); b.add(Form::Ring(0.50, 0.07), vec3(0.0, 0.64, -0.01), 0x2A2422).turn = flat(0.0); }
        A::Beanie => { b.bone(vec3(0.0, 0.42, -0.04), vec3(0.0, 0.62, -0.05), 0.60, 0.50, DYE2); b.add(Form::Ring(0.57, 0.11), vec3(0.0, 0.46, -0.02), DYE2).turn = flat(-0.10); b.orb(vec3(0.0, 1.16, -0.06), 0.18, 0xF1EADB); }
        A::Bowler => { b.bone(vec3(0.0, 0.56, -0.03), vec3(0.0, 0.70, -0.03), 0.53, 0.50, DYE2); brim(&mut b, 0.54, vec3(0.82, 0.075, 0.78), DYE2); b.add(Form::Ring(0.545, 0.05), vec3(0.0, 0.63, -0.02), 0x2A2422).turn = flat(0.0); }
        A::Fedora => { b.egg(vec3(0.0, 0.80, -0.03), vec3(0.54, 0.40, 0.52), DYE2); brim(&mut b, 0.56, vec3(1.02, 0.07, 0.90), DYE2); b.add(Form::Ring(0.545, 0.055), vec3(0.0, 0.67, -0.02), 0x3A2A22).turn = flat(0.05); }
        A::Wide => { b.egg(vec3(0.0, 0.76, -0.04), vec3(0.56, 0.32, 0.54), DYE2); brim(&mut b, 0.62, vec3(1.18, 0.07, 1.0), DYE2); b.add(Form::Ring(0.56, 0.06), vec3(0.0, 0.70, -0.03), 0xF1EADB).turn = flat(0.05); flower(&mut b, vec3(0.42, 0.76, 0.42), 0xF1EADB, gold, 0.095); }
        A::Veil => {
            b.add(Form::Shell(h * 1.16, vec3(0.0, -0.30, 0.95).normalize(), 0.20), HEAD + vec3(0.0, 0.03, -0.05), DYE2).k = 0.05;
            for s in [-1.0f32, 1.0] { b.string(&[vec3(0.60 * s, 0.30, 0.16), vec3(0.62 * s, -0.10, 0.20), vec3(0.46 * s, -0.50, 0.32), vec3(0.10 * s, -0.74, 0.44)], 0.135, DYE2); }
            b.bone(vec3(-0.40, -0.72, 0.24), vec3(0.42, -0.86, 0.30), 0.20, 0.22, DYE2);
            for q in b.parts.iter_mut().rev().take(7) { q.k = 0.07; }
        }
        A::Turban => for k in 0..5 { let s = if k % 2 == 0 { 1.0 } else { -1.0 }; b.add(Form::Ring(0.52 - 0.055 * k as f32, 0.135), vec3(0.0, 0.48 + 0.115 * k as f32, -0.04), DYE2).turn = Mat3::from_rotation_z(0.16 * s) * flat(-0.10); if k == 4 { b.egg(vec3(0.0, 0.92, -0.04), vec3(0.34, 0.20, 0.34), DYE2); b.egg(vec3(0.0, 0.62, 0.56), vec3(0.075, 0.095, 0.05), gold).gloss = 0.9; } },
        A::Flowers => for k in 0..9 { let a = -1.45 + k as f32 * 0.3625; flower(&mut b, vec3(a.sin() * 0.62, 0.50 + 0.13 * a.cos(), 0.44 * a.cos() + 0.04), if k % 2 == 0 { DYE2 } else { 0xF6EFE4 }, gold, if k % 2 == 0 { 0.095 } else { 0.075 }); },
        A::Phones => { let p: Vec<Vec3> = (0..=14).map(|k| { let a = -1.5 + k as f32 * 0.2143; vec3(a.sin() * 0.76, 0.10 + a.cos() * 0.86, 0.02) }).collect(); b.string(&p, 0.065, DYE2); for s in [-1.0f32, 1.0] { b.egg(vec3(0.74 * s, 0.08, 0.0), vec3(0.13, 0.22, 0.22), DYE2); b.egg(vec3(0.66 * s, 0.08, 0.0), vec3(0.10, 0.24, 0.24), 0x2A2624); } }
        A::Band => { b.add(Form::Ring(0.585, 0.085), vec3(0.0, 0.47, -0.02), DYE2).turn = flat(-0.35); for s in [-1.0f32, 1.0] { b.egg(vec3(0.13 * s, 0.76, 0.42), vec3(0.15, 0.085, 0.07), DYE2).turn = Mat3::from_rotation_z(0.55 * s); } }
        A::Cap => { b.bone(vec3(0.0, 0.44, -0.04), vec3(0.0, 0.56, -0.05), 0.60, 0.55, DYE2); b.egg(vec3(0.0, 0.50, 0.60), vec3(0.44, 0.055, 0.36), DYE2).turn = Mat3::from_rotation_x(0.22); b.orb(vec3(0.0, 1.10, -0.05), 0.055, 0xF1EADB); }
    }
    if covered && matches!(style, H::Short | H::Ring) { sides(&mut b, 0.05, 0.07); }
    let neck = |b: &mut Bust, c: u32| { b.egg(vec3(0.0, -1.35, 0.30), vec3(0.25, 0.52, 0.21), c); };
    match dress {
        D::Sweater => {}
        D::Tie | D::Suit | D::Collar => {
            if dress != D::Collar { neck(&mut b, 0xF1EADB); }
            for s in [-1.0f32, 1.0] { b.bone(vec3(0.10 * s, -0.86, 0.38), vec3(0.34 * s, -0.94, 0.30), 0.075, 0.055, if dress == D::Collar { DYE } else { 0xF1EADB }); }
            if dress == D::Tie { b.orb(vec3(0.0, -0.93, 0.47), 0.075, DYE2); b.bone(vec3(0.0, -1.0, 0.48), vec3(0.0, -1.36, 0.54), 0.06, 0.10, DYE2); }
            if dress == D::Suit {
                for s in [-1.0f32, 1.0] { b.bone(vec3(0.03 * s, -0.92, 0.47), vec3(0.18 * s, -0.92, 0.44), 0.045, 0.095, DYE2); b.bone(vec3(0.34 * s, -0.92, 0.30), vec3(0.14 * s, -1.46, 0.54), 0.085, 0.07, DYE); }
                b.orb(vec3(0.0, -0.92, 0.49), 0.055, DYE2);
            }
            if dress == D::Collar { for k in 0..3 { b.orb(vec3(0.0, -1.02 - 0.16 * k as f32, 0.46 + 0.03 * k as f32), 0.034, 0xF6EFE4).gloss = 0.5; } }
        }
        D::Straps => for s in [-1.0f32, 1.0] { b.bone(vec3(0.34 * s, -0.86, 0.30), vec3(0.30 * s, -1.6, 0.52), 0.07, 0.07, 0x4E6684); b.orb(vec3(0.32 * s, -1.22, 0.50), 0.05, gold).gloss = 0.7; },
        D::Scarf => { b.add(Form::Ring(0.36, 0.145), vec3(0.0, -0.76, 0.02), DYE2).turn = Mat3::from_rotation_x(1.30); b.bone(vec3(0.16, -0.88, 0.44), vec3(0.24, -1.40, 0.56), 0.115, 0.13, DYE2); }
        D::Hood => { b.add(Form::Ring(0.46, 0.155), vec3(0.0, -0.72, -0.10), DYE).turn = Mat3::from_rotation_x(1.12); for s in [-1.0f32, 1.0] { b.bone(vec3(0.12 * s, -0.90, 0.44), vec3(0.14 * s, -1.26, 0.52), 0.022, 0.022, DYE2); } }
        D::Beads => for k in 0..11 { let a = -1.3 + k as f32 * 0.26; b.orb(vec3(a.sin() * 0.38, -0.92 - 0.12 * a.cos(), 0.24 + 0.19 * a.cos()), 0.052, if k % 2 == 0 { DYE2 } else { 0xF3ECDF }).gloss = 0.7; },
        D::Buttons => { b.bone(vec3(0.0, -0.86, 0.40), vec3(0.0, -1.6, 0.52), 0.05, 0.05, DYE2); for k in 0..3 { b.orb(vec3(0.0, -0.98 - 0.17 * k as f32, 0.50 + 0.025 * k as f32), 0.042, gold).gloss = 0.8; } }
    }
    if woman && !child && !matches!(hat, A::Veil | A::Phones) && !matches!(style, H::Bob | H::Long) { for s in [-1.0f32, 1.0] { b.add(Form::Ring(0.085, 0.022), vec3((h.x + 0.03) * s, -0.17, 0.05), gold).gloss = 0.9; } }
    if child { for s in [-1.0f32, 1.0] { for (x, y) in [(0.26, -0.02), (0.33, 0.03), (0.38, -0.04)] { b.orb(on(x * s, y, -0.008), 0.017, if skin == dark { 0x3E2218 } else { 0xB87850 }).k = 0.002; } } }
    b
}
