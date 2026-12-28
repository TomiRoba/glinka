//! What moves by itself around the potter: a cat on its way, birds, butterflies,
//! falling leaves, swinging boughs, and the clock in the workshop.

use crate::audio::Cue;
use crate::rng::Rng;
use crate::room::{self, Place};
use glam::{vec2, vec3, Mat3, Vec3};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy)]
#[repr(C)]
pub struct LifeVertex { pub p: [f32; 3], /// Normal, and how much it shines by itself.
    pub n: [i8; 4], pub c: [u8; 4] }

#[derive(Default)]
pub struct Shapes { pub v: Vec<LifeVertex>, pub i: Vec<u16> }

type Rgb = [f32; 3];

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Shapes {
    fn put(&mut self, p: Vec3, n: Vec3, c: Rgb, shine: f32) -> u16 {
        self.v.push(LifeVertex {
            p: p.to_array(), n: [n.x, n.y, n.z, shine].map(|v| (v.clamp(-1.0, 1.0) * 127.0) as i8),
            c: [c[0], c[1], c[2], 1.0].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8),
        });
        self.v.len() as u16 - 1
    }
    fn quad(&mut self, q: [Vec3; 4], c: Rgb, shine: f32) {
        let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or(Vec3::Y);
        let k = q.map(|p| self.put(p, n, c, shine));
        self.i.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
    }
    /// A body along a line; `r` gives height and width at 0 to 1, `c` the colour there and around.
    fn tube(&mut self, way: &[Vec3], n: usize, r: impl Fn(f32) -> [f32; 2], c: impl Fn(f32, f32) -> Rgb) {
        let first = self.v.len() as u16;
        let l = way.len();
        for (j, q) in way.iter().enumerate() {
            let t = j as f32 / (l - 1) as f32;
            let d = (way[(j + 1).min(l - 1)] - way[j.saturating_sub(1)]).normalize_or(Vec3::X);
            let side = if d.y.abs() > 0.98 { Vec3::Z } else { d.cross(Vec3::Y).normalize() };
            let up = side.cross(d);
            let [h, w] = r(t);
            for i in 0..=n {
                let a = TAU * i as f32 / n as f32;
                let m = up * a.cos() / h.max(1e-4) + side * a.sin() / w.max(1e-4);
                self.put(*q + up * a.cos() * h + side * a.sin() * w, m.normalize_or(Vec3::Y), c(t, a.cos()), 0.0);
            }
        }
        let w = n as u16 + 1;
        for j in 0..l as u16 - 1 { for i in 0..n as u16 { let k = first + j * w + i; self.i.extend([k, k + 1, k + w + 1, k, k + w + 1, k + w]); } }
    }
    fn ball(&mut self, m: Vec3, r: Vec3, turn: Mat3, c: impl Fn(Vec3) -> Rgb, shine: f32) {
        let first = self.v.len() as u16;
        let (n, h) = (10u16, 7u16);
        for j in 0..=h { for i in 0..=n {
            let (a, b) = (TAU * i as f32 / n as f32, PI * j as f32 / h as f32);
            let d = vec3(b.sin() * a.cos(), b.cos(), b.sin() * a.sin());
            self.put(m + turn * (d * r), (turn * (d / r)).normalize(), c(d), shine);
        } }
        for j in 0..h { for i in 0..n { let k = first + j * (n + 1) + i; self.i.extend([k, k + 1, k + n + 2, k, k + n + 2, k + n + 1]); } }
    }
    fn cone(&mut self, base: Vec3, tip: Vec3, side: Vec3, w: f32, thick: f32, c: Rgb, inner: Rgb) {
        let d = (tip - base).normalize();
        let out = side.cross(d).normalize();
        let q = [base + side * w, base + out * thick, base - side * w, base - out * thick];
        for k in 0..4 {
            let n = ((q[(k + 1) % 4] - q[k]).cross(tip - q[k])).normalize_or(Vec3::Y);
            let c = if k < 2 { inner } else { c };
            let a = [self.put(q[k], n, c, 0.0), self.put(q[(k + 1) % 4], n, c, 0.0), self.put(tip, n, c, 0.0)];
            self.i.extend(a);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mood { Away, Walk, Sit }

pub struct Cat {
    mood: Mood,
    x: f32,
    dir: f32,
    /// How far it has walked, for the legs.
    way: f32,
    /// 0 stands, 1 sits.
    sit: f32,
    /// Where it stops, and for how long.
    stop: f32,
    wait: f32,
    look: f32,
    coat: usize,
}

pub struct Life { pub shapes: Shapes, pub cat: Cat, time: f32, rng: Rng, birds: f32, pub calls: Vec<Cue> }

/// Length of the steps of the cat, and its speed.
const STRIDE: f32 = 0.30;
const SPEED: f32 = 0.36;
const COATS: [[Rgb; 3]; 4] = [
    // Back, stripes, belly.
    [[0.86, 0.55, 0.30], [0.70, 0.36, 0.17], [0.96, 0.90, 0.82]],
    [[0.50, 0.48, 0.46], [0.27, 0.26, 0.26], [0.92, 0.90, 0.87]],
    [[0.16, 0.15, 0.16], [0.13, 0.12, 0.13], [0.93, 0.92, 0.90]],
    [[0.90, 0.84, 0.74], [0.55, 0.40, 0.31], [0.96, 0.93, 0.88]],
];

impl Life {
    pub fn new(seed: u64) -> Life {
        let mut rng = Rng::new(seed ^ 0xCA7);
        let wait = rng.range(6.0, 13.0);
        Life { shapes: Shapes::default(), cat: Cat { mood: Mood::Away, x: 0.0, dir: 1.0, way: 0.0, sit: 0.0, stop: 9.0, wait, look: 0.0, coat: rng.below(4) }, time: rng.range(0.0, 50.0), rng, birds: 4.0, calls: Vec::new() }
    }

    /// Path of the cat: height and depth.
    fn path(place: Place) -> (f32, f32, f32) {
        match place { Place::Meadow => (room::LOG[0], room::LOG[1], 3.0), Place::Workshop => (0.0, -1.75, 3.2) }
    }

    /// Lets the cat come now, for pictures.
    pub fn call(&mut self, x: f32, sit: bool) {
        self.cat = Cat { mood: if sit { Mood::Sit } else { Mood::Walk }, x, dir: 1.0, way: 0.1, sit: f32::from(u8::from(sit)), stop: 9.0, wait: 99.0, look: 1.0, coat: 0 };
    }

    pub fn step(&mut self, dt: f32, place: Place) {
        self.time += dt;
        self.birds -= dt;
        if self.birds < -26.0 { self.birds = self.rng.range(9.0, 30.0); }
        let far = Life::path(place).2;
        let c = &mut self.cat;
        match c.mood {
            Mood::Away => {
                c.wait -= dt;
                if c.wait <= 0.0 {
                    c.dir = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
                    c.x = -far * c.dir;
                    // Often it stops to have a look.
                    c.stop = if self.rng.chance(0.7) { self.rng.range(-0.62, 0.62) } else { 9.0 };
                    c.mood = Mood::Walk;
                    c.coat = self.rng.below(COATS.len());
                }
            }
            Mood::Walk => {
                // Stands up before it goes on.
                c.sit = (c.sit - dt * 1.7).max(0.0);
                let go = (1.0 - c.sit * 2.0).clamp(0.0, 1.0);
                c.x += c.dir * SPEED * go * dt;
                c.way += SPEED * go * dt;
                if (c.x - c.stop) * c.dir > 0.0 && c.stop < 5.0 {
                    c.mood = Mood::Sit;
                    c.stop = 9.0;
                    c.wait = self.rng.range(5.0, 11.0);
                    if self.rng.chance(0.6) { self.calls.push(Cue::Meow); }
                }
                if c.x * c.dir > far { c.mood = Mood::Away; c.wait = self.rng.range(24.0, 60.0); }
            }
            Mood::Sit => {
                c.sit = (c.sit + dt * 1.5).min(1.0);
                c.wait -= dt;
                if c.wait <= 0.0 { c.mood = Mood::Walk; }
            }
        }
        let look = if c.mood == Mood::Sit { 0.75 + 0.35 * (self.time * 0.5).sin() } else { 0.10 * (self.time * 0.8).sin() };
        c.look += (look - c.look) * (1.0 - (-dt * 3.0).exp());
    }

    /// Where the cat throws its shadow.
    pub fn shadow(&self, place: Place) -> Option<Vec3> {
        let (y, z, _) = Life::path(place);
        (self.cat.mood != Mood::Away).then(|| vec3(self.cat.x, y, z))
    }

    /// Builds everything anew for this moment.
    pub fn build(&mut self, place: Place, night: bool, clock: f32) {
        let s = &mut self.shapes;
        s.v.clear();
        s.i.clear();
        let t = self.time;
        if self.cat.mood != Mood::Away {
            let (y, z, _) = Life::path(place);
            cat(s, &self.cat, vec3(self.cat.x, y, z), t, night);
        }
        match place {
            Place::Meadow => {
                boughs(s, t, night);
                if !night {
                    if self.birds < 0.0 { birds(s, -self.birds, t); }
                    for k in 0..3 { butterfly(s, k, t); }
                }
                leaves(s, t, night);
            }
            Place::Workshop => {
                pendulum(s, t, clock);
                if !night && self.birds < 0.0 { birds(s, -self.birds, t); }
            }
        }
    }
}

/// Two bones from `a` to `b`, the knee towards `bend`.
fn knee(a: Vec3, b: Vec3, l: f32, bend: Vec3) -> Vec3 {
    let d = b - a;
    let half = d.length() * 0.5;
    a + d * 0.5 + (bend - d * bend.dot(d) / d.length_squared().max(1e-6)).normalize_or(Vec3::X) * (l * l - half * half).max(0.0).sqrt()
}

fn cat(s: &mut Shapes, c: &Cat, at: Vec3, t: f32, night: bool) {
    let coat = COATS[c.coat % 4];
    let fur = move |x: f32, up: f32| {
        let stripe = smooth(0.35, 0.75, (x * 62.0 + up * 1.2).sin());
        let back = mix(coat[0], coat[1], stripe * 0.8 * smooth(-0.35, 0.2, up));
        mix(back, coat[2], smooth(-0.35, -0.85, up))
    };
    // From the way of the cat to the world: x forward, y up, z to its right.
    let w = |p: Vec3| at + vec3(p.x * c.dir, p.y, p.z);
    let phase = c.way / STRIDE;
    let k = c.sit * c.sit * (3.0 - 2.0 * c.sit);
    let walk = 1.0 - k;
    let bob = 0.004 * (phase * TAU * 2.0).sin() * walk;
    let breathe = 0.002 * (t * 2.2).sin();
    let l = |a: Vec3, b: Vec3| a.lerp(b, k);
    // Rump, back, chest, neck, head.
    let rump = l(vec3(-0.175, 0.222 + bob, 0.0), vec3(-0.100, 0.075, 0.0));
    let back = l(vec3(-0.045, 0.232 - bob, 0.0), vec3(-0.062, 0.165 + breathe, 0.0));
    let chest = l(vec3(0.105, 0.225 + bob, 0.0), vec3(0.018, 0.222 + breathe, 0.0));
    let neck = l(vec3(0.170, 0.262 + bob, 0.0), vec3(0.040, 0.290 + breathe, 0.0));
    let head = l(vec3(0.225, 0.305 + bob * 1.4, 0.0), vec3(0.062, 0.348 + breathe, 0.0));
    let key = [rump, back, chest, neck, head];
    let line = |t: f32| {
        let x = t * 4.0;
        let i = (x as usize).min(3);
        let f = x - i as f32;
        let g = |j: isize| key[(i as isize + j).clamp(0, 4) as usize];
        let (a, b, c, d) = (g(-1), g(0), g(1), g(2));
        0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (3.0 * b - a - 3.0 * c + d) * f * f * f)
    };
    let way: Vec<Vec3> = (0..=16).map(|i| w(line(i as f32 / 16.0))).collect();
    let r = |t: f32| {
        let q = [0.028, 0.060, 0.066, 0.068, 0.064, 0.066, 0.062, 0.050, 0.034];
        let x = t * 8.0;
        let i = (x as usize).min(7);
        let v = q[i] + (q[i + 1] - q[i]) * smooth(0.0, 1.0, x - i as f32);
        // Sitting makes it round below.
        let v = v * (1.0 + 0.28 * k * (1.0 - smooth(0.2, 0.55, t)));
        [v, v * 0.84]
    };
    s.tube(&way, 12, r, |t, up| fur(t * 0.42, up));
    s.ball(w(rump), vec3(0.052, 0.055, 0.045) * (1.0 + 0.25 * k), Mat3::IDENTITY, |d| fur(0.02, d.y), 0.0);
    // Legs.
    for i in 0..4 {
        let front = i < 2;
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let p = (phase + [0.0, 0.5, 0.75, 0.25][i]).fract();
        // On the ground it moves back, in the air quickly forward.
        let (dx, up) = if p < 0.64 { (0.5 - p / 0.64, 0.0) } else { let q = (p - 0.64) / 0.36; (-0.5 + smooth(0.0, 1.0, q), (q * PI).sin()) };
        let (hip, x0) = if front { (l(vec3(0.115, 0.195, 0.036 * side), vec3(0.030, 0.185, 0.034 * side)), l(vec3(0.115, 0.0, 0.0), vec3(0.058, 0.0, 0.0)).x) } else { (l(vec3(-0.150, 0.200, 0.040 * side), vec3(-0.085, 0.085, 0.058 * side)), l(vec3(-0.150, 0.0, 0.0), vec3(0.012, 0.0, 0.0)).x) };
        let foot = vec3(x0 + dx * STRIDE * 0.62 * walk, 0.014 + up * 0.035 * walk, hip.z * (0.82 + if front { 0.0 } else { 0.35 * k }));
        let bend = if front { vec3(-1.0, 0.2, 0.0) } else { vec3(-1.0 + 2.2 * k, 0.6 * k, 0.0) };
        let mid = knee(hip, foot, if front { 0.108 } else { 0.115 }, bend);
        let way: Vec<Vec3> = (0..=8).map(|j| { let t = j as f32 / 8.0; let u = 1.0 - t; w(hip * u * u + mid * 1.0 * 2.0 * u * t + foot * t * t) }).collect();
        let thick = if front { 0.026 } else { 0.036 + 0.012 * k };
        s.tube(&way, 8, |t| { let v = thick + (0.0135 - thick) * smooth(0.0, 0.62, t); [v, v] }, |t, _| mix(fur(0.1 + t * 0.12, 0.4), coat[2], smooth(0.72, 0.9, t)));
        s.ball(w(foot + vec3(0.010, 0.0, 0.0)), vec3(0.024, 0.014, 0.016), Mat3::IDENTITY, |_| coat[2], 0.0);
    }
    // The tail swings on its own time.
    let tail: Vec<Vec3> = (0..=14).map(|i| {
        let t = i as f32 / 14.0;
        let sway = (self_time(t, 1.5, phase) + t * 2.6).sin();
        let up = vec3(-0.21 - 0.16 * t + 0.09 * t * t, 0.235 + 0.27 * t * t + 0.05 * t, 0.035 * sway * t);
        // Sitting, it lies around the paws.
        let a = 0.35 + 3.0 * t;
        let lie = vec3(-0.155 * a.cos() - 0.005, 0.022 + 0.018 * (sway * 0.5 + 0.5) * t * t * 2.0, 0.115 * a.sin());
        w(l(up, lie))
    }).collect();
    s.tube(&tail, 8, |t| { let v = 0.017 * (1.0 - 0.35 * t) * (1.0 - smooth(0.93, 1.0, t) * 0.8); [v, v] }, |t, up| mix(fur(t * 0.5, up.max(0.0)), coat[if c.coat == 2 { 2 } else { 1 }], smooth(0.78, 0.86, t)));
    // The head looks to the player, who is at +z.
    let yaw = c.look * PI * 0.42;
    let (sy, cy) = (yaw.sin(), yaw.cos());
    let nod = 0.05 * (t * 0.9).sin();
    let turn = Mat3::from_cols(vec3(cy * c.dir, -nod, sy), Vec3::Y, vec3(-sy * c.dir, 0.0, cy));
    let h = w(head);
    let q = |p: Vec3| h + turn * p;
    s.ball(h, vec3(0.052, 0.047, 0.050), turn, |d| mix(fur(0.40 + d.z * 0.05, 0.3 + d.y), coat[2], smooth(0.45, 0.85, d.x) * smooth(0.25, -0.25, d.y)), 0.0);
    s.ball(q(vec3(0.041, -0.014, 0.0)), vec3(0.021, 0.016, 0.024), turn, |_| coat[2], 0.0);
    s.ball(q(vec3(0.061, -0.006, 0.0)), vec3(0.006, 0.005, 0.007), turn, |_| [0.80, 0.46, 0.42], 0.0);
    let flick = if (t * 0.31).fract() < 0.03 { 0.3 } else { 0.0 };
    for e in [-1.0, 1.0] {
        let base = q(vec3(-0.004, 0.032, 0.027 * e));
        let tip = q(vec3(-0.004 - 0.02 * flick, 0.088, (0.038 + 0.02 * flick) * e));
        s.cone(base, tip, turn * vec3(0.12, 0.0, 1.0).normalize(), 0.021, 0.010, fur(0.41, 0.8), mix(coat[0], [0.85, 0.60, 0.55], 0.6));
        // Eyes close now and then.
        let open = if (t * 0.23).fract() < 0.025 { 0.15 } else { 1.0 };
        let m = vec3(0.043, 0.008, 0.021 * e);
        let glow = if night { 0.75 } else { 0.15 };
        s.ball(q(m), vec3(0.007, 0.0085 * open, 0.009), turn, |_| if c.coat == 3 { [0.45, 0.70, 0.90] } else { [0.72, 0.78, 0.25] }, glow);
        s.ball(q(m + vec3(0.0046, 0.0, 0.0008 * e)), vec3(0.0036, 0.0068 * open, 0.0032), turn, |_| [0.03, 0.03, 0.03], 0.0);
        for j in 0..3 {
            let a = q(vec3(0.050, -0.012 + 0.004 * j as f32, 0.014 * e));
            let b = q(vec3(0.040, -0.022 + 0.014 * j as f32, 0.075 * e));
            s.quad([a, b, b + Vec3::Y * 0.0008, a + Vec3::Y * 0.0014], [0.95, 0.94, 0.92], 0.0);
        }
    }
}

fn self_time(t: f32, speed: f32, phase: f32) -> f32 {
    phase * TAU * 0.35 * speed + t
}

fn birds(s: &mut Shapes, since: f32, t: f32) {
    // A loose flock high between the crowns.
    for i in 0..7 {
        let f = i as f32;
        let row = ((i + 1) / 2) as f32 * if i % 2 == 0 { 1.0 } else { -1.0 };
        let p = vec3(-30.0 + since * 2.6 - row.abs() * 1.7 + (t * 0.7 + f).sin() * 0.3, 9.4 + row * 0.55 + (t * 0.5 + f * 1.7).sin() * 0.4, -36.0 + row * 1.2);
        let beat = (t * 7.5 + f * 1.3).sin() * if (t * 0.35 + f * 0.37).fract() < 0.7 { 1.0 } else { 0.15 };
        let c = [0.20, 0.21, 0.24];
        for e in [-1.0, 1.0] {
            let mid = p + vec3(-0.06, 0.16 * beat, 0.34 * e);
            let tip = p + vec3(-0.30, 0.42 * beat - 0.05, 0.86 * e);
            s.quad([p + Vec3::X * 0.14, mid + Vec3::X * 0.12, mid - Vec3::X * 0.12, p - Vec3::X * 0.16], c, 0.1);
            s.quad([mid + Vec3::X * 0.12, tip, tip - Vec3::X * 0.03, mid - Vec3::X * 0.12], c, 0.1);
        }
        s.quad([p + vec3(0.36, 0.0, 0.0), p + vec3(0.0, 0.07, 0.0), p + vec3(-0.36, 0.02, 0.0), p + vec3(0.0, -0.07, 0.0)], c, 0.1);
    }
}

fn butterfly(s: &mut Shapes, k: usize, t: f32) {
    let f = k as f32;
    let u = t * 0.21 + f * 2.1;
    let p = vec3(0.95 * (u * 1.3 + f).sin() + 0.35 * (u * 3.1).sin(), 1.10 + 0.20 * (u * 2.3).sin() + 0.05 * (t * 5.0 + f).sin(), -1.15 - 0.45 * (u * 0.9).cos());
    let d = vec2((u * 1.3 + f).cos(), (u * 0.9).sin()).normalize_or(vec2(1.0, 0.0));
    let (fwd, side) = (vec3(d.x, 0.15, d.y * 0.4).normalize(), vec3(-d.y * 0.4, 0.0, d.x).normalize_or(Vec3::Z));
    let beat = (t * 17.0 + f * 2.0).sin() * 1.05;
    let c = [[0.97, 0.80, 0.36], [0.96, 0.95, 0.92], [0.52, 0.70, 0.94]][k % 3];
    for e in [-1.0f32, 1.0] {
        let out = side * e * beat.cos() + Vec3::Y * beat.sin();
        let q = |a: f32, b: f32| p + fwd * a * 0.032 + out * b * 0.032;
        s.quad([q(0.1, 0.0), q(1.0, 0.8), q(0.55, 1.25), q(-0.1, 0.9)], c, 0.35);
        s.quad([q(-0.1, 0.0), q(-0.1, 0.9), q(-0.75, 0.85), q(-0.7, 0.2)], mix(c, [0.5, 0.3, 0.2], 0.25), 0.35);
    }
    s.quad([p + fwd * 0.026, p + Vec3::Y * 0.003, p - fwd * 0.026, p - Vec3::Y * 0.003], [0.12, 0.09, 0.08], 0.0);
}

fn leaves(s: &mut Shapes, t: f32, night: bool) {
    let mut r = Rng::new(31);
    for _ in 0..6 {
        let (a, b, c, v, h) = (r.unit(), r.unit(), r.unit(), r.range(0.8, 1.3), r.unit());
        let k = (t * 0.052 * v + a).fract();
        let p = vec3(-3.0 + 6.6 * b + k * 1.4 + 0.22 * (t * 0.9 * v + a * 9.0).sin(), 3.4 - 3.6 * k, -2.2 - 3.0 * c);
        let (x, y) = (t * 1.7 * v + a * 20.0, t * 1.1 * v + b * 20.0);
        let m = Mat3::from_rotation_y(y) * Mat3::from_rotation_x(x);
        let col = mix([0.80, 0.72, 0.22], [0.86, 0.50, 0.18], h);
        let col = if night { mix(col, [0.2, 0.25, 0.35], 0.55) } else { col };
        s.quad([m * vec3(0.045, 0.0, 0.0), m * vec3(0.0, 0.006, 0.024), m * vec3(-0.045, 0.0, 0.0), m * vec3(0.0, 0.006, -0.024)].map(|q| p + q), col, 0.25);
    }
}

/// Boughs of the spruce under which the potter sits. They sway as a whole, and their twigs follow.
fn boughs(s: &mut Shapes, t: f32, night: bool) {
    let mut r = Rng::new(77);
    let dim = if night { 0.5 } else { 1.0 };
    let c = |c: Rgb| [c[0] * dim, c[1] * dim, c[2] * dim];
    for (x, y, z, e, long) in [(-2.15f32, 2.62f32, -1.25f32, 1.0f32, 1.35f32), (2.25, 2.70, -1.35, -1.0, 1.35), (-2.9, 2.25, -1.9, 1.0, 1.5), (3.0, 2.30, -2.0, -1.0, 1.5), (-1.5, 3.05, -2.3, 1.0, 1.3), (1.7, 3.10, -2.4, -1.0, 1.3)] {
        let own = r.range(0.0, TAU);
        let gust = 0.6 + 0.4 * (t * 0.31 + x * 0.4).sin();
        let n = 12;
        let at = |k: f32| {
            let lift = 0.085 * (t * 0.95 + own).sin() * gust + 0.02 * (t * 2.3 + own + k * 3.0).sin() * gust;
            let yaw = 0.05 * (t * 0.67 + own * 1.7).sin() * gust;
            vec3(x + e * long * k * 0.95, y + long * (0.02 * k - 0.50 * k * k + 0.17 * k * k * k + lift * k * k), z + long * (0.12 * k + yaw * k * k))
        };
        let way: Vec<Vec3> = (0..=n).map(|i| at(i as f32 / n as f32)).collect();
        s.tube(&way, 5, |k| [0.013 * (1.1 - k); 2], |_, _| c([0.36, 0.28, 0.22]));
        for i in 0..=2 * n {
            let k = 0.08 + 0.92 * i as f32 / (2 * n) as f32;
            let p = at(k);
            for side in [-1.0f32, 1.0] {
                let l = (0.42 * (1.12 - k) * (k * 4.0).min(1.0) + 0.06) * r.range(0.8, 1.15);
                let hang = 0.45 + 0.10 * (t * 1.6 + own + i as f32 * 0.5).sin() * gust;
                let d = vec3(e * 0.70, -hang, side * 0.75).normalize();
                let across = d.cross(Vec3::Y).normalize();
                let m = (l / 0.017) as usize;
                let young = r.unit();
                for q in 0..m {
                    let u = q as f32 / m as f32;
                    let o = p + d * l * u - Vec3::Y * l * 0.2 * u * u;
                    let a = q as f32 * 2.4;
                    let w = (d * 0.75 + across * a.cos() * 0.8 + Vec3::Y * (a.sin() * 0.55 + 0.1)).normalize();
                    let col = c(mix([0.21, 0.34, 0.17], [0.40, 0.52, 0.24], young * 0.5 + u * u * 0.7));
                    let b = across * 0.0042;
                    let nrm = (Vec3::Y + across * a.cos() * 0.5).normalize();
                    let v = [s.put(o - b, nrm, col, 0.18), s.put(o + b, nrm, col, 0.18), s.put(o + w * 0.036, nrm, col, 0.18)];
                    s.i.extend(v);
                }
            }
        }
    }
}

fn pendulum(s: &mut Shapes, t: f32, clock: f32) {
    let m = vec3(-0.12, 2.12, room::BACK + 0.05);
    let round = |s: &mut Shapes, m: Vec3, r: f32, c: Rgb, shine: f32| {
        let k = s.put(m, Vec3::Z, c, shine);
        for i in 0..=28 { let a = TAU * i as f32 / 28.0; s.put(m + vec3(a.sin(), a.cos(), 0.0) * r, Vec3::Z, c, shine); }
        for i in 0..28 { s.i.extend([k, k + i + 1, k + i + 2]); }
    };
    let wood = [0.42, 0.27, 0.18];
    let bar = |s: &mut Shapes, a: Vec3, b: Vec3, w: f32, c: Rgb| {
        let d = (b - a).normalize();
        let o = vec3(-d.y, d.x, 0.0) * w;
        s.quad([a - o, a + o, b + o, b - o], c, 0.05);
    };
    // Case, pendulum, face and hands.
    for (x, y, hw, hh) in [(0.0, -0.14, 0.105, 0.33)] { s.quad([m + vec3(x - hw, y - hh, -0.03), m + vec3(x + hw, y - hh, -0.03), m + vec3(x + hw, y + hh, -0.03), m + vec3(x - hw, y + hh, -0.03)], [0.24, 0.15, 0.10], 0.0); }
    for x in [-0.105, 0.105] { bar(s, m + vec3(x, -0.47, 0.0), m + vec3(x, 0.19, 0.0), 0.011, wood); }
    for y in [-0.47, 0.19] { bar(s, m + vec3(-0.116, y, 0.002), m + vec3(0.116, y, 0.002), 0.014, wood); }
    let a = 0.20 * (t * PI).sin();
    let end = m + vec3(a.sin() * 0.33, -a.cos() * 0.33, -0.012);
    bar(s, m + Vec3::Z * -0.014, end, 0.003, [0.80, 0.62, 0.32]);
    round(s, end + Vec3::Z * 0.003, 0.034, [0.86, 0.68, 0.36], 0.12);
    round(s, m + Vec3::Z * 0.004, 0.100, wood, 0.0);
    round(s, m + Vec3::Z * 0.008, 0.086, [0.96, 0.94, 0.88], 0.05);
    for i in 0..12 { let a = TAU * i as f32 / 12.0; let d = vec3(a.sin(), a.cos(), 0.0); bar(s, m + d * 0.068 + Vec3::Z * 0.010, m + d * 0.079 + Vec3::Z * 0.010, 0.002, [0.15, 0.12, 0.10]); }
    for (a, l, w) in [(clock / 12.0, 0.042, 0.0042), (clock, 0.066, 0.003)] { let a = a * TAU; bar(s, m + Vec3::Z * 0.012, m + vec3(a.sin(), a.cos(), 0.0) * l + Vec3::Z * 0.012, w, [0.12, 0.10, 0.09]); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cat_comes_and_goes() {
        for place in [Place::Meadow, Place::Workshop] {
            let mut l = Life::new(3);
            let (mut seen, mut gone, mut before) = (0, 0, false);
            for _ in 0..60 * 400 {
                l.step(1.0 / 60.0, place);
                let now = l.shadow(place).is_some();
                if now && !before { seen += 1 }
                if !now && before { gone += 1 }
                before = now;
            }
            assert!(seen >= 3 && gone >= 3, "{seen} {gone}");
            for sit in [false, true] {
                l.call(0.0, sit);
                l.build(place, sit, 0.3);
                assert!(l.shapes.v.len() < 60_000 && l.shapes.v.iter().all(|v| v.p.iter().all(|p| p.is_finite())));
            }
        }
    }
}
