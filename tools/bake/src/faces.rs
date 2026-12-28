//! The customers, modelled in clay: ten busts with a calm face, closed eyes,
//! a happy face, and a raised hand with a paddle. `glinka-bake build/faces faces`

use glinka_core::glam::{vec3, Mat3, Vec3};

pub const CELL: usize = 256;
pub const PEOPLE: usize = 10;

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
struct Part { form: Form, at: Vec3, turn: Mat3, c: Vec3, k: f32, gloss: f32, skin: bool, reach: f32 }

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

struct Bust { parts: Vec<Part>, seed: f32 }

/// The head; everything on the face finds its place on it.
const HEAD: Vec3 = vec3(0.0, 0.12, 0.0);

impl Bust {
    fn add(&mut self, form: Form, at: Vec3, c: u32) -> &mut Part {
        let reach = match form { Form::Ball(r) | Form::Shell(r, ..) => r.max_element(), Form::Bone(b, r, s) => b.length() + r.max(s), Form::Ring(a, r) => a + r };
        self.parts.push(Part { form, at, turn: Mat3::IDENTITY, c: hex(c), k: 0.025, gloss: 0.10, skin: false, reach });
        self.parts.last_mut().unwrap()
    }
    fn bone(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, c: u32) -> &mut Part { self.add(Form::Bone(b - a, r0, r1), a, c) }
    fn orb(&mut self, at: Vec3, r: f32, c: u32) -> &mut Part { self.add(Form::Ball(Vec3::splat(r)), at, c) }
    fn egg(&mut self, at: Vec3, r: Vec3, c: u32) -> &mut Part { self.add(Form::Ball(r), at, c) }
    /// A line through some points.
    fn string(&mut self, p: &[Vec3], r: f32, c: u32) { for w in p.windows(2) { self.bone(w[0], w[1], r, r, c).k = 0.004; } }

    /// Distance, colour, gloss.
    fn look(&self, p: Vec3) -> (f32, Vec3, f32) {
        let (mut d, mut near, mut c, mut g) = (9.0f32, 9.0f32, Vec3::ZERO, 0.0);
        for q in &self.parts {
            if (p - q.at).length() - q.reach > d + 0.1 { continue }
            let e = q.far(p);
            if e < near {
                near = e;
                g = q.gloss;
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
        (d, c, g)
    }
    fn dist(&self, p: Vec3) -> f32 {
        let d = self.look(p).0;
        // Traces of the fingers.
        if d < 0.08 { d + 0.010 * noise(p * 3.3 + Vec3::splat(self.seed)) + 0.0035 * noise(p * vec3(11.0, 17.0, 11.0) + Vec3::splat(self.seed * 2.0)) } else { d }
    }

    fn light(&self, o: Vec3) -> Option<Vec3> {
        let dir = vec3(0.0, 0.0, -1.0);
        let mut t = 0.0;
        for _ in 0..110 {
            let p = o + dir * t;
            let d = self.dist(p);
            if d < 0.0012 {
                let e = 0.004;
                let g = |v: Vec3| self.dist(p + v * e) - self.dist(p - v * e);
                let n = vec3(g(Vec3::X), g(Vec3::Y), g(Vec3::Z)).normalize_or(Vec3::Z);
                let (_, c, gloss) = self.look(p);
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
                return Some(c * (warm + sky + floor + rim) + Vec3::splat(shine));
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
    let mut b = Bust { parts: Vec::new(), seed: i as f32 * 3.7 + 1.3 };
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
        return b;
    }
    let h = w.head;
    b.add(Form::Ball(h), HEAD, w.skin).skin = true;
    // Jaw and cheeks keep it from being an egg.
    b.egg(vec3(0.0, -0.17, 0.08), vec3(h.x * 0.82, 0.36, 0.46), w.skin).k = 0.16;
    b.parts.last_mut().unwrap().skin = true;
    let skull = Bust { parts: b.parts.clone(), seed: 0.0 };
    // A place on the face, `out` before the skin.
    let on = |x: f32, y: f32, out: f32| {
        let mut z = 1.0f32;
        for _ in 0..40 { z -= skull.look(vec3(x, y, z)).0 * 0.8; if z < 0.0 { break } }
        vec3(x, y, z.max(0.0) + out)
    };
    for s in [-1.0f32, 1.0] {
        let e = b.egg(vec3(h.x * 0.98 * s, 0.08, -0.02), vec3(0.075, 0.145, 0.10), w.skin);
        e.k = 0.05;
        b.egg(vec3(h.x * 1.05 * s, 0.08, 0.055), vec3(0.03, 0.075, 0.03), w.lip).k = 0.05;
    }
    b.bone(vec3(0.0, -0.40, -0.04), vec3(0.0, -0.95, -0.06), 0.27, 0.32, w.skin);
    // Shoulders.
    let small = if i == 2 { 0.82 } else { 1.0 };
    b.egg(vec3(0.0, -1.56, -0.05), vec3(1.04 * small, 0.88, 0.54), w.cloth);
    b.add(Form::Ring(0.32, 0.080), vec3(0.0, -0.76, 0.0), w.cloth).turn = Mat3::from_rotation_x(1.35);
    let nose = match i { 1 => 0.135, 2 => 0.080, 3 => 0.130, 6 | 7 => 0.082, _ => 0.105 };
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
        b.string(&p, w.brow, if i == 9 || i == 5 { 0x1E1614 } else { w.hair });
        // Lashes.
        if matches!(i, 6 | 9 | 0) && mood != Mood::Blink { b.string(&[on(x + s * w.eye * 0.7, 0.215, 0.02), on(x + s * (w.eye + 0.055), 0.262, 0.022)], 0.012, ink); }
    }
    // Mouth.
    if mood == Mood::Happy {
        let m = on(0.0, -0.235, -0.012);
        b.egg(m, vec3(0.155, 0.095, 0.045), 0x4A1716).k = 0.006;
        b.egg(m + vec3(0.0, 0.046, 0.016), vec3(0.092, 0.024, 0.030), 0xFFF8EC).k = 0.004;
        b.egg(m + vec3(0.0, -0.050, 0.020), vec3(0.085, 0.034, 0.028), 0xC85A56).k = 0.004;
        let p: Vec<Vec3> = (0..=8).map(|k| { let t = k as f32 / 4.0 - 1.0; on(t * 0.175, -0.255 - 0.080 * (1.0 - t * t) + 0.045, 0.012) }).collect();
        if matches!(i, 6 | 9) { b.string(&p.iter().map(|q| *q - vec3(0.0, 0.062, -0.012)).collect::<Vec<_>>(), 0.024, w.lip); }
    } else {
        let wide = if matches!(i, 2 | 5 | 9) { 0.165 } else { 0.135 };
        let p: Vec<Vec3> = (0..=8).map(|k| { let t = k as f32 / 4.0 - 1.0; on(t * wide, -0.225 - 0.052 * (1.0 - t * t), 0.008) }).collect();
        b.string(&p, if matches!(i, 6 | 9) { 0.030 } else { 0.019 }, w.lip);
    }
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

/// Eight pictures in a row: two people with calm, blink, happy, arm.
pub fn paint(dir: &str, fine: usize, only: Option<usize>) {
    let (cols, rows) = (8, PEOPLE.div_ceil(2));
    let (w, h) = (cols * CELL, rows * CELL);
    let mut out = vec![0u8; w * h * 4];
    let jobs: Vec<usize> = (0..PEOPLE * 4).filter(|k| only.is_none_or(|o| k / 4 == o)).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(2).max(2));
    let cells: Vec<(usize, Vec<u8>)> = std::thread::scope(|s| {
        (0..threads).map(|_| s.spawn(|| {
            let mut mine = Vec::new();
            while let Some(k) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let b = person(k / 4, [Mood::Calm, Mood::Blink, Mood::Happy, Mood::Arm][k % 4]);
                let mut px = Vec::with_capacity(CELL * CELL * 4);
                for y in 0..CELL { for x in 0..CELL {
                    let (mut c, mut a) = (Vec3::ZERO, 0.0);
                    for i in 0..fine * fine {
                        let u = (x as f32 + ((i % fine) as f32 + 0.5) / fine as f32) / CELL as f32;
                        let v = (y as f32 + ((i / fine) as f32 + 0.5) / fine as f32) / CELL as f32;
                        if let Some(l) = b.light(vec3((u - 0.5) * 3.0, 1.60 - v * 3.0, 2.5)) { c += (l * 0.62).map(|c| ((c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14)).clamp(0.0, 1.0).powf(1.0 / 2.2)); a += 1.0; }
                    }
                    let c = if a > 0.0 { c / a } else { hex(0x8A6A50) };
                    let c = Vec3::splat(c.dot(vec3(0.3, 0.59, 0.11))).lerp(c, 0.80);
                    px.extend([c.x, c.y, c.z, a / (fine * fine) as f32].map(|v| (v * 255.0 + 0.5) as u8));
                } }
                mine.push((*k, px));
            }
            mine
        })).collect::<Vec<_>>().into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    for (k, px) in cells {
        let (x, y) = (k % cols * CELL, k / cols * CELL);
        for r in 0..CELL { out[((y + r) * w + x) * 4..][..CELL * 4].copy_from_slice(&px[r * CELL * 4..][..CELL * 4]); }
    }
    let mut e = png::Encoder::new(std::fs::File::create(format!("{dir}/faces.png")).unwrap(), w as u32, h as u32);
    e.set_color(png::ColorType::Rgba);
    e.write_header().unwrap().write_image_data(&out).unwrap();
}
