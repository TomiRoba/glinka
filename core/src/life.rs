//! What moves by itself around the potter: a cat on its way, birds, butterflies,
//! falling leaves, swinging boughs, and the clock in the workshop.

use crate::audio::Cue;
use crate::nature::Weather;
use crate::rng::Rng;
use crate::room::{self, Place};
use crate::ui::Spring;
use glam::{vec2, vec3, Mat3, Vec3};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy)]
#[repr(C)]
pub struct LifeVertex { pub p: [f32; 3], /// Normal, and how much it shines by itself.
    pub n: [i8; 4], pub c: [u8; 4] }

#[derive(Default)]
pub struct Shapes { pub v: Vec<LifeVertex>, pub i: Vec<u16>,
    /// Places on the skin in metres, for what has fur, and how long it is there.
    pub skin: Vec<[f32; 2]>, pub hair: Option<f32> }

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
            c: [c[0], c[1], c[2], self.hair.unwrap_or(1.0)].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8),
        });
        self.v.len() as u16 - 1
    }
    /// Remembers where on the skin the last point is.
    fn mark(&mut self, u: f32, v: f32) {
        if self.hair.is_some() { self.skin.resize(self.v.len(), [0.0; 2]); *self.skin.last_mut().unwrap() = [u, v]; }
    }
    fn quad(&mut self, q: [Vec3; 4], c: Rgb, shine: f32) {
        let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or(Vec3::Y);
        let k = q.map(|p| self.put(p, n, c, shine));
        self.i.extend([k[0], k[1], k[2], k[0], k[2], k[3]]);
    }
    /// A body along a line; `r` gives height and width at 0 to 1, `c` the colour there and around.
    pub fn tube(&mut self, way: &[Vec3], n: usize, r: impl Fn(f32) -> [f32; 2], c: impl Fn(f32, f32) -> Rgb) {
        let first = self.v.len() as u16;
        let l = way.len();
        let mut run = 0.0;
        // Carried along the line, so that it never flips where the line stands upright.
        let mut side = Vec3::ZERO;
        for (j, q) in way.iter().enumerate() {
            let t = j as f32 / (l - 1) as f32;
            let d = (way[(j + 1).min(l - 1)] - way[j.saturating_sub(1)]).normalize_or(Vec3::X);
            let old = if j > 0 { side } else if d.y.abs() > 0.98 { Vec3::Z } else { d.cross(Vec3::Y) };
            side = (old - d * d.dot(old)).normalize_or(Vec3::Z);
            let up = side.cross(d);
            let [h, w] = r(t);
            if j > 0 { run += (*q - way[j - 1]).length(); }
            for i in 0..=n {
                let a = TAU * i as f32 / n as f32;
                let m = up * a.cos() / h.max(1e-4) + side * a.sin() / w.max(1e-4);
                self.put(*q + up * a.cos() * h + side * a.sin() * w, m.normalize_or(Vec3::Y), c(t, a.cos()), 0.0);
                self.mark(run, (a - PI) * 0.045);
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
            self.mark(0.7 + d.x * r.x + d.y * 0.013, d.y * r.y + d.z * r.z);
        } }
        for j in 0..h { for i in 0..n { let k = first + j * (n + 1) + i; self.i.extend([k, k + 1, k + n + 2, k, k + n + 2, k + n + 1]); } }
    }
    /// An ear: it opens towards `out`.
    fn cone(&mut self, base: Vec3, tip: Vec3, side: Vec3, out: Vec3, w: f32, thick: f32, c: Rgb, inner: Rgb) {
        let q = [base + side * w, base + out * thick * 0.2, base - side * w, base - out * thick];
        for k in 0..4 {
            let n = ((q[(k + 1) % 4] - q[k]).cross(tip - q[k])).normalize_or(Vec3::Y);
            let n = if n.dot(out) * if k < 2 { 1.0 } else { -1.0 } < 0.0 { -n } else { n };
            let c = if k < 2 { inner } else { c };
            let a = [self.put(q[k], n, c, 0.0), self.put(q[(k + 1) % 4], n, c, 0.0), self.put(tip, n, c, 0.0)];
            self.i.extend(a);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mood { Away, Walk, Stand, Sit, Groom, Stretch, Stalk }

/// A paw stands still on the ground until the body has moved on, then it steps ahead.
#[derive(Clone, Copy, Default)]
struct Paw { /// Along the way of the cat, and above the ground.
    u: f32, up: f32, from: f32, air: bool,
    /// The moment of the step at which it left the ground.
    left: f32,
    /// How far the step has come, and whether this turn of the paw is over.
    k: f32, done: bool,
    /// Angle of the bones above the toes to the ground, and of the toes themselves, in degrees.
    lean: f32, toes: f32 }

pub struct Cat {
    mood: Mood,
    /// Where the way began, its direction, how far it has come, and how fast.
    start: f32,
    dir: f32,
    way: f32,
    speed: f32,
    /// Speed it likes today.
    pace: f32,
    phase: f32,
    paws: [Paw; 4],
    /// How much it sits, washes, stretches; each from 0 to 1.
    sit: f32,
    groom: f32,
    stretch: f32,
    /// Low over the ground, before it dashes off.
    crouch: f32,
    /// Whether it is in a hurry.
    run: bool,
    /// How far the body has turned to the player, and how far it likes to turn while it sits.
    turn: Spring,
    face: f32,
    /// A cat in a good mood carries its tail upright.
    proud: bool,
    /// The next place where it stops, and how long things take.
    stop: f32,
    wait: f32,
    /// Where it looks: around and up. The eyes jump, the head follows.
    look: [Spring; 2],
    aim: [f32; 2],
    glance: f32,
    /// The ears turn by themselves.
    ears: [Spring; 2],
    /// The end of the tail follows its root late.
    tail: [Spring; 3],
    coat: usize,
}

impl Cat {
    fn x(&self) -> f32 { self.start + self.dir * self.way }
    /// 0 walks, 1 leaps along.
    fn leap(&self) -> f32 { smooth(0.55, 1.05, self.speed) }
    /// How far it comes with each round of the paws, and the share of it a paw rests.
    fn stride(&self) -> f32 { STRIDE + (LEAP - STRIDE) * self.leap() }
    fn stance(&self) -> f32 { STANCE + (0.32 - STANCE) * self.leap() }
    fn order(&self, i: usize) -> f32 { TURN[i] + (LEAPS[i] - TURN[i]) * self.leap() }
    /// From its way to the room: it turns around its fore paws.
    fn heading(&self) -> f32 { self.turn.x }

    /// How a paw is bent now: on the ground the heel rises slowly over the toes, in the air the paw first hangs
    /// down and then opens for the landing. After angles measured on walking cats (J Neurosci 2011, 31:4636).
    fn bent(&self, i: usize) -> (f32, f32) {
        let (p, front) = (&self.paws[i], i < 2);
        if p.air { return (table(if front { &[98.0, 136.0, 128.0, 82.0, 58.0] } else { &[96.0, 104.0, 82.0, 54.0, 42.0] }, p.k), table(&[-28.0, -62.0, -44.0, -6.0, 6.0], p.k)) }
        let s = ((HOME[i] - p.u + self.way) / (self.stride() * self.stance()) + 0.5).clamp(0.0, 1.0);
        (table(if front { &[58.0, 66.0, 74.0, 84.0, 98.0] } else { &[42.0, 50.0, 60.0, 74.0, 96.0] }, s), -28.0 * smooth(0.82, 1.0, s))
    }

    /// All paws under the body, or in the middle of a walk.
    fn place(&mut self) {
        let step = if self.speed > 0.0 { self.stride() } else { 0.0 };
        let stance = self.stance();
        for i in 0..4 {
            let q = (self.phase + self.order(i)).fract();
            let air = step > 0.0 && q > stance;
            let u = self.way + HOME[i] + step * (stance * 0.5 - q.min(stance));
            self.paws[i] = Paw { u, from: u, air, left: stance, up: 0.0, k: if air { (q - stance) / (1.0 - stance) } else { 0.0 }, done: false, lean: 0.0, toes: 0.0 };
            (self.paws[i].lean, self.paws[i].toes) = self.bent(i);
        }
    }
}

pub struct Life { pub shapes: Shapes, /// The cat has a picture of its own, because it has fur.
    pub body: Shapes, pub cat: Cat, time: f32, rng: Rng, birds: f32, pub calls: Vec<Cue>,
    pub weather: Weather,
    /// A paw which reaches for the vase: where it touches, and how far it has come.
    pub reach: Option<(Vec3, f32)>, pub leg: Shapes }

/// How far the cat comes while each paw steps once, and the share of that time a paw stands.
const STRIDE: f32 = 0.36;
/// And in a gallop: both hind paws push off, it flies, and lands on one fore paw after the other.
const LEAP: f32 = 0.86;
const LEAPS: [f32; 4] = [0.40, 0.52, 0.91, 1.0];
const STANCE: f32 = 0.66;
/// Paws of a standing cat before and behind its middle: right and left in front, right and left behind.
const HOME: [f32; 4] = [0.112, 0.112, -0.155, -0.155];
/// A cat walks hind left, fore left, hind right, fore right.
const TURN: [f32; 4] = [0.22, 0.72, 0.47, 0.97];
/// Bones of a fore leg from the shoulder to the toes, and of a hind leg from the hip.
const ARM: [f32; 3] = [0.074, 0.090, 0.032];
const LEG: [f32; 3] = [0.092, 0.098, 0.066];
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
        Life { shapes: Shapes::default(), body: Shapes::default(), cat: Cat { mood: Mood::Away, start: 0.0, dir: 1.0, way: 0.0, speed: 0.0, pace: 0.42, phase: 0.0, paws: Default::default(), sit: 0.0, groom: 0.0, stretch: 0.0, crouch: 0.0, run: false, turn: Spring::default(), face: 0.7, proud: false, stop: 99.0, wait, look: Default::default(), aim: [0.0; 2], glance: 0.0, ears: Default::default(), tail: Default::default(), coat: rng.below(4) }, time: rng.range(0.0, 50.0), rng, birds: 4.0, calls: Vec::new(), weather: Weather::default(), reach: None, leg: Shapes::default() }
    }

    /// Path of the cat: height and depth.
    fn path(place: Place) -> (f32, f32, f32) {
        match place { Place::Meadow => (room::LOG[0], room::LOG[1], 3.0), _ => (0.0, -1.75, 3.2) }
    }

    /// Lets the cat come now, for pictures.
    pub fn call(&mut self, x: f32, what: &str) {
        let c = &mut self.cat;
        let (sit, wash, bow) = (what.contains("sits") || what.contains("washes"), what.contains("washes"), what.contains("stretches"));
        (c.mood, c.start, c.dir, c.way, c.speed) = (if wash { Mood::Groom } else if sit { Mood::Sit } else if bow { Mood::Stretch } else { Mood::Walk }, x, 1.0, 0.0, if sit || bow { 0.0 } else { c.pace });
        (c.sit, c.groom, c.stretch, c.stop, c.wait, c.coat) = (f32::from(u8::from(sit)), 0.0, 0.0, 99.0, 99.0, 0);
        (c.crouch, c.run, c.proud, c.face) = (0.0, what.contains("runs"), what.contains("proud"), 0.8);
        c.turn = Spring { x: if sit { 0.8 } else { 0.0 }, v: 0.0 };
        if c.run { c.speed = 1.6; c.pace = 0.47; }
        if what.contains("stalks") { (c.mood, c.speed, c.wait) = (Mood::Stalk, 0.0, 1.6); }
        c.place();
    }

    pub fn step(&mut self, dt: f32, place: Place) {
        self.time += dt;
        self.birds -= dt;
        if self.birds < -26.0 { self.birds = self.rng.range(9.0, 30.0); }
        let far = Life::path(place).2;
        let (c, r) = (&mut self.cat, &mut self.rng);
        c.wait -= dt;
        match c.mood {
            Mood::Away => {
                if c.wait > 0.0 { return }
                c.dir = if r.chance(0.5) { 1.0 } else { -1.0 };
                (c.start, c.way, c.mood) = (-far * c.dir, 0.0, Mood::Walk);
                c.pace = r.range(0.36, 0.52);
                // Some days it is in a hurry.
                (c.run, c.proud, c.face) = (r.chance(0.45), r.chance(0.5), r.range(0.35, 1.05));
                c.speed = if c.run { c.pace * 3.4 } else { c.pace };
                (c.crouch, c.turn) = (0.0, Spring::default());
                // Often it stops to have a look.
                c.stop = if r.chance(0.8) { far + if place == Place::Workshop { r.range(0.80, 0.90) * if r.chance(0.5) { 1.0 } else { -1.0 } } else { r.range(-0.62, 0.62) } } else { 99.0 };
                c.coat = r.below(COATS.len());
                c.place();
            }
            Mood::Walk => {
                // Slows down before it stops.
                if c.run && c.way > c.stop - 0.95 { c.run = false; }
                if c.way > c.stop - c.speed * 0.45 {
                    c.stop = 99.0;
                    (c.mood, c.wait) = (Mood::Stand, r.range(0.9, 2.2));
                    if r.chance(0.5) { self.calls.push(Cue::Meow); }
                }
                if c.way > far * 2.0 { (c.mood, c.wait) = (Mood::Away, r.range(24.0, 60.0)); }
            }
            // After each thing it thinks of the next.
            Mood::Stand => if c.wait <= 0.0 {
                (c.mood, c.wait) = match r.below(10) { _ if c.stretch > 0.01 => (Mood::Walk, 0.0), 0 | 1 => (Mood::Walk, 0.0), 2..=4 => (Mood::Stalk, r.range(1.3, 2.4)), _ => (Mood::Sit, r.range(3.0, 7.0)) };
            },
            Mood::Sit => if c.wait <= 0.0 {
                (c.mood, c.wait) = match r.below(5) { 0..=2 if c.groom < 0.01 => (Mood::Groom, r.range(3.0, 5.5)), 3 => (Mood::Sit, r.range(2.0, 5.0)), _ => if r.chance(0.45) { (Mood::Stalk, r.range(1.4, 2.4)) } else if r.chance(0.6) { (Mood::Stretch, r.range(1.7, 2.4)) } else { (Mood::Walk, 0.0) } };
            },
            Mood::Groom => if c.wait <= 0.0 { (c.mood, c.wait) = (Mood::Sit, r.range(1.5, 4.0)); },
            Mood::Stretch => if c.wait <= 0.0 { c.mood = Mood::Walk; },
            // It has seen something, and off it goes.
            Mood::Stalk => if c.wait <= 0.0 { (c.mood, c.run) = (Mood::Walk, true); },
        }
        let near = |v: &mut f32, to: f32, up: f32, down: f32| { let k = if to > *v { up } else { down }; *v += (to - *v).clamp(-k * dt, k * dt); };
        near(&mut c.sit, if matches!(c.mood, Mood::Sit | Mood::Groom) { 1.0 } else { 0.0 }, 1.25, 1.5);
        near(&mut c.groom, if c.mood == Mood::Groom && c.sit > 0.95 { 1.0 } else { 0.0 }, 1.9, 2.4);
        near(&mut c.stretch, if c.mood == Mood::Stretch && c.sit < 0.05 { 1.0 } else { 0.0 }, 1.4, 1.5);
        near(&mut c.crouch, if c.mood == Mood::Stalk && c.sit < 0.05 { 1.0 } else { 0.0 }, 2.2, 4.5);
        // It turns to the player while it sits down, not like a picture from the side.
        c.turn.step(if matches!(c.mood, Mood::Sit | Mood::Groom) { c.face } else { 0.0 }, 26.0, 9.5, dt);
        // It walks only when it stands on all paws.
        let free = c.sit < 0.12 && c.stretch < 0.12 && c.turn.x.abs() < 0.12;
        // Nobody walks like a clock.
        let whim = 1.0 + 0.10 * (self.time * 0.83).sin() + 0.06 * (self.time * 1.9 + 1.0).sin();
        let to = if c.mood == Mood::Walk && free { c.pace * if c.run { 3.4 } else { whim } } else { 0.0 };
        let down = if c.speed > 0.6 { 1.9 } else { 0.85 };
        near(&mut c.speed, to, if c.run { 3.4 } else { 0.45 }, down);
        c.way += c.speed * dt;
        // The steps: a paw in the air always comes down, also when the cat has stopped.
        let walking = c.speed > 0.02;
        let late = c.paws.iter().any(|p| p.air) || (c.sit < 0.02 && c.paws.iter().enumerate().any(|(i, p)| (p.u - c.way - HOME[i]).abs() > 0.05));
        let rate = (c.speed / c.stride()).max(1.05);
        if walking || late { c.phase = (c.phase + dt * rate).fract(); }
        let (stance, stride) = (c.stance(), c.stride());
        let turns: [f32; 4] = std::array::from_fn(|i| c.order(i));
        for (i, p) in c.paws.iter_mut().enumerate() {
            let q = (c.phase + turns[i]).fract();
            // Too late for this step, it waits for the next. Once in the air, it stays there until its time to land.
            if q < stance { p.done = false; }
            // One which was left behind while the gait changed hurries after the others.
            let lost = walking && p.u - c.way - HOME[i] < -(stride * stance * 0.5 + 0.06);
            let up = if p.air { p.k < 1.0 } else { lost || !p.done && q > stance && q < stance + 0.20 && (walking || (p.u - c.way - HOME[i]).abs() > 0.03) };
            if up {
                if !p.air { (p.air, p.from, p.left, p.k) = (true, p.u, q.clamp(stance, stance + 0.20), 0.0); }
                // It has its own time, also when the gait changes meanwhile.
                p.k = (p.k + dt * rate / (1.0 - p.left)).min(1.0);
                let k = p.k;
                // It comes down so far ahead that the body is above it in the middle of its rest.
                let to = c.way + HOME[i] + c.speed / rate * ((1.0 - k) * (1.0 - p.left) + stance * 0.5);
                p.u = p.from + (to - p.from) * smooth(0.0, 1.0, k);
                p.up = (k.powf(0.8) * PI).sin();
            } else {
                p.done |= p.air;
                (p.air, p.up) = (false, 0.0);
            }
        }
        for i in 0..4 {
            let (lean, toes) = c.bent(i);
            let soft = 1.0 - (-dt * 30.0).exp();
            c.paws[i].lean += (lean - c.paws[i].lean) * soft;
            c.paws[i].toes += (toes - c.paws[i].toes) * soft;
        }
        // The look jumps from one thing to the next and rests there.
        c.glance -= dt;
        if c.glance < 0.0 {
            c.glance = r.range(0.7, 3.4);
            c.aim = if c.mood == Mood::Walk { [r.range(-0.18, 0.30), r.range(-0.10, 0.08)] } else if r.chance(0.5) { [r.range(0.75, 1.05), r.range(-0.05, 0.12)] } else { [r.range(-0.5, 1.0), r.range(-0.25, 0.35)] };
            c.ears[r.below(2)].v += r.range(3.0, 7.0);
        }
        let aim = if c.groom > 0.3 { [0.25, -0.2] } else if c.stretch > 0.3 { [0.0, 0.35] } else if c.crouch > 0.3 || c.speed > 0.8 { [0.0, 0.04] } else { c.aim };
        for (s, a) in c.look.iter_mut().zip(aim) { s.step(a, 75.0, 14.0, dt); }
        for e in &mut c.ears { e.step(0.0, 90.0, 9.0, dt); }
        // The root of the tail goes with the hips; each part follows the one before.
        let hips = 0.10 * (c.phase * TAU).sin() * (c.speed / 0.4).min(1.0);
        let idle = if c.sit > 0.5 { 0.55 * (self.time * 0.9).sin() * smooth(0.55, 0.9, (self.time * 0.13).sin().abs()) } else { 0.25 * (self.time * 0.8).sin() };
        // Only the end twitches when it lies in wait.
        let idle = idle * (1.0 - c.leap()) + 1.1 * c.crouch * (self.time * 7.0).sin() * (self.time * 1.7).sin();
        let mut to = hips * (1.0 - c.leap()) + idle * 0.5;
        for (k, s) in c.tail.iter_mut().enumerate() { s.step(to * 1.25, 34.0 - 8.0 * k as f32, 5.5, dt); to = s.x; }
    }

    /// The way the fur lies: back and down.
    pub fn comb(&self) -> Vec3 {
        let (y, x) = self.cat.heading().sin_cos();
        vec3(-0.95 * self.cat.dir * x, -0.55, -0.95 * y)
    }

    /// Where the cat throws its shadow.
    pub fn shadow(&self, place: Place) -> Option<Vec3> {
        let (y, z, _) = Life::path(place);
        (self.cat.mood != Mood::Away).then(|| vec3(self.cat.x(), y, z))
    }

    /// Builds everything anew for this moment.
    pub fn build(&mut self, place: Place, night: bool, clock: f32) {
        self.leg.v.clear();
        self.leg.i.clear();
        self.leg.skin.clear();
        if let Some((at, k)) = self.reach { leg(&mut self.leg, at, k, self.time, COATS[self.cat.coat % 4]); }
        let w = self.weather;
        let s = &mut self.shapes;
        s.v.clear();
        s.i.clear();
        let t = self.time;
        self.body.v.clear();
        self.body.i.clear();
        self.body.skin.clear();
        self.body.hair = Some(0.0);
        if self.cat.mood != Mood::Away && place != Place::Hall {
            let (y, z, _) = Life::path(place);
            cat(&mut self.body, &self.cat, vec3(self.cat.x(), y, z), t, night);
        }
        match place {
            Place::Meadow => {
                boughs(s, t, night);
                if !night {
                    if self.birds < 0.0 && w.grey() < 0.3 { birds(s, -self.birds, t); }
                    if w.warm > 0.5 && w.rain < 0.2 { for k in 0..3 { butterfly(s, k, t); } }
                }
                leaves(s, t, night, &w);
            }
            Place::Workshop => {
                pendulum(s, t, clock);
                if !night && self.birds < 0.0 { birds(s, -self.birds, t); }
            }
            Place::Hall => {}
        }
    }
}

/// Where two bones of these lengths between `a` and `b` meet, the joint towards `bend`.
fn joint(a: Vec3, b: Vec3, l: [f32; 2], bend: Vec3) -> Vec3 {
    let d = b - a;
    let far = d.length().max(1e-4);
    let along = ((l[0] * l[0] - l[1] * l[1] + far * far) / (2.0 * far)).clamp(-l[0], l[0]);
    // Overstretched, both bones share what is missing.
    let along = if far > l[0] + l[1] { far * l[0] / (l[0] + l[1]) } else { along };
    a + d / far * along + (bend - d * bend.dot(d) / (far * far)).normalize_or(Vec3::X) * (l[0] * l[0] - along * along).max(0.0).sqrt()
}

/// A leg from its upper end to the toes: the joint in its middle and the heel or wrist, which stands over the toes.
fn bones(top: Vec3, foot: Vec3, lean: f32, l: [f32; 3], bend: Vec3) -> [Vec3; 4] {
    let (y, x) = lean.to_radians().sin_cos();
    let low = foot + vec3(-x, y, 0.0) * l[2];
    [top, joint(top, low, [l[0], l[1]], bend), low, foot]
}

/// Straight bones with joints which show under the skin: one point at each end, one in each bone, three at each joint.
fn limb(j: &[Vec3]) -> Vec<Vec3> {
    let mut l = vec![j[0]];
    for i in 1..j.len() {
        l.push((j[i - 1] + j[i]) * 0.5);
        if i + 1 == j.len() { l.push(j[i]); break }
        let (a, b) = (j[i].lerp(j[i - 1], 0.22), j[i].lerp(j[i + 1], 0.22));
        l.extend([a, j[i] * 0.6 + (a + b) * 0.2, b]);
    }
    l
}

/// A smooth line through some points.
fn through(key: &[Vec3], t: f32) -> Vec3 {
    let x = t * (key.len() - 1) as f32;
    let i = (x as usize).min(key.len() - 2);
    let f = x - i as f32;
    let g = |j: isize| key[(i as isize + j).clamp(0, key.len() as isize - 1) as usize];
    let (a, b, c, d) = (g(-1), g(0), g(1), g(2));
    0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (3.0 * b - a - 3.0 * c + d) * f * f * f)
}
fn table(q: &[f32], t: f32) -> f32 {
    let x = t * (q.len() - 1) as f32;
    let i = (x as usize).min(q.len() - 2);
    q[i] + (q[i + 1] - q[i]) * smooth(0.0, 1.0, x - i as f32)
}

fn cat(s: &mut Shapes, c: &Cat, at: Vec3, t: f32, night: bool) {
    let coat = COATS[c.coat % 4];
    let fur = move |x: f32, up: f32| {
        let stripe = smooth(0.30, 0.80, (x * 62.0 + up * 1.2 + 0.6 * (up * 5.0 + x * 20.0).sin()).sin());
        let back = mix(coat[0], coat[1], stripe * 0.75 * smooth(-0.35, 0.2, up));
        // Darker along the spine, light below.
        let back = mix(back, coat[1], 0.35 * smooth(0.75, 1.0, up));
        mix(back, coat[2], smooth(-0.35, -0.85, up))
    };
    // From the way of the cat to the world: x forward, y up, z to its right.
    let (ys, yc) = c.heading().sin_cos();
    let w = |p: Vec3| { let x = p.x - 0.05; at + vec3((0.05 + x * yc - p.z * ys) * c.dir, p.y, x * ys + p.z * yc) };
    let ease = |v: f32| v * v * (3.0 - 2.0 * v);
    let (k, g, e) = (ease(c.sit), ease(c.groom), ease(c.stretch));
    let leap = c.leap();
    let go = (c.speed / 0.42).min(1.0) * (1.0 - leap);
    let a = c.phase * TAU;
    // In a gallop the spine bends like a bow: all paws below it, then stretched out in flight.
    let bow = (a - 0.92 * TAU).cos() * leap;
    let fly = 0.017 * (2.0 * (a - 0.42 * TAU)).cos() * leap;
    let rock = 0.020 * (a - 0.36 * TAU).cos() * leap;
    // Lying in wait: low, the hind part treads from side to side.
    let low_wait = ease(c.crouch);
    let tread = 0.011 * (t * 13.0).sin() * smooth(0.6, 1.0, c.crouch) * smooth(-0.3, 0.4, (t * 2.3).sin());
    // Hips and shoulders sink and rise in turn, and the spine swings from side to side.
    let (hip, shoulder) = (0.0055 * (2.0 * a + 0.9).sin() * go, 0.0050 * (2.0 * a - 1.2).sin() * go);
    let (hz, cz) = (0.009 * a.sin() * go, -0.007 * (a + 0.5).sin() * go);
    let breathe = 0.0022 * (t * 2.1).sin();
    let sit = |stand: Vec3, sits: Vec3| stand.lerp(sits, k);
    // Sitting down, the hips go first: they sink behind while the chest hardly moves.
    let low = vec3(0.0, -0.030 * (c.sit * PI).sin(), 0.0);
    let rump = sit(vec3(-0.178, 0.214 + hip, hz), vec3(-0.105, 0.078, 0.0)) + low + vec3(-0.035, 0.022, 0.0) * e + vec3(0.040 * bow, fly - rock - 0.014 * bow, 0.0) + vec3(0.0, -0.050, 0.0) * low_wait + Vec3::Z * tread;
    let loin = sit(vec3(-0.095, 0.226 + hip * 0.6, hz * 0.6), vec3(-0.098, 0.130, 0.0)) + low * 0.7 + vec3(-0.030, 0.012, 0.0) * e + vec3(0.022 * bow, fly - rock * 0.5 + 0.018 * bow, 0.0) + vec3(0.0, -0.062, 0.0) * low_wait + Vec3::Z * tread * 0.6;
    let back = sit(vec3(0.000, 0.218, 0.0), vec3(-0.052, 0.190 + breathe, 0.0)) + vec3(-0.030, -0.040, 0.0) * e + vec3(0.0, fly + 0.030 * bow, 0.0) + vec3(0.0, -0.078, 0.0) * low_wait;
    let chest = sit(vec3(0.095, 0.212 + shoulder, cz), vec3(0.012, 0.222 + breathe, 0.0)) + vec3(-0.035, -0.090, 0.0) * e + vec3(-0.024 * bow, fly + rock, 0.0) + vec3(0.004, -0.092, 0.0) * low_wait;
    let neck = sit(vec3(0.165, 0.248 + shoulder * 0.7, cz * 0.6), vec3(0.036, 0.285 + breathe, 0.0)) + vec3(-0.030, -0.070, 0.0) * e + vec3(0.014 * leap - 0.020 * bow, fly + rock * 0.9 - 0.020 * leap, 0.0) + vec3(0.018, -0.112, 0.0) * low_wait;
    // The head stays level while the body moves under it, and nods a little with the steps.
    let lick = (t * 8.5).sin() * g * smooth(-0.2, 0.3, (t * 0.9).sin());
    let head = sit(vec3(0.222 + 0.005 * (2.0 * a).sin() * go, 0.288 + shoulder * 0.25, 0.0), vec3(0.060, 0.345 + breathe * 0.6, 0.0))
        + vec3(0.026 * leap - 0.014 * bow, (fly + rock) * 0.5 - 0.034 * leap, 0.0) + vec3(0.030, -0.128, 0.0) * low_wait
        + vec3(-0.022, -0.040, 0.0) * e + vec3(0.030, -0.040 + 0.009 * lick, 0.016) * g;
    let key = [rump, loin, back, chest, neck, head];
    let way: Vec<Vec3> = (0..=20).map(|i| w(through(&key, i as f32 / 20.0))).collect();
    let r = |u: f32| {
        // A deep chest, a narrow waist, a slim neck.
        let h = table(&[0.030, 0.062, 0.064, 0.057, 0.060, 0.071, 0.070, 0.056, 0.046, 0.042, 0.034], u);
        let side = table(&[0.026, 0.048, 0.050, 0.049, 0.052, 0.055, 0.052, 0.044, 0.040, 0.038, 0.032], u);
        // Sitting makes it round below.
        let v = 1.0 + 0.30 * k * (1.0 - smooth(0.2, 0.6, u));
        [h * v, side * v * (1.0 + 0.10 * k)]
    };
    s.hair = Some(0.62);
    s.tube(&way, 16, r, |u, up| fur(u * 0.42, up));
    s.ball(w(rump + vec3(0.012, -0.004, 0.0)), vec3(0.050, 0.056, 0.046) * (1.0 + 0.22 * k), Mat3::IDENTITY, |d| fur(0.02, d.y), 0.0);
    // Legs.
    for i in 0..4 {
        s.hair = Some(0.36);
        let (front, side) = (i < 2, if i % 2 == 0 { 1.0 } else { -1.0 });
        let p = c.paws[i];
        let local = p.u - c.way;
        let lift = p.up * if front { 0.022 + 0.045 * leap } else { 0.019 + 0.042 * leap };
        if front {
            // The shoulder blade glides along the ribs with the leg, which makes its step longer.
            let glide = (local - HOME[i]) * 0.42;
            let top = vec3(chest.x + 0.026 + glide * (1.0 - k), chest.y - 0.022 + 0.004 * p.up, chest.z + 0.031 * side);
            let blade = vec3(chest.x - 0.016 - glide * 0.35, chest.y + 0.034 + 0.005 * p.up, chest.z + 0.022 * side);
            let ground = vec3(local + 0.120 * e, 0.012 + lift, 0.022 * side);
            let mut foot = ground.lerp(vec3(chest.x + 0.044, 0.012, 0.023 * side), k);
            // Washing, one paw goes to the mouth.
            let wash = if i == 0 { g } else { 0.0 };
            foot = foot.lerp(head + vec3(0.046, -0.050 + 0.012 * lick, 0.004), wash);
            let lean = p.lean + (76.0 - p.lean) * k + 58.0 * wash;
            let [top, elbow, wrist, foot] = bones(top, foot, lean, ARM, vec3(-1.0, 0.0, 0.10 * side).lerp(vec3(0.25, -1.0, 0.5), wash));
            let way: Vec<Vec3> = limb(&[blade, top, elbow, wrist, foot]).into_iter().map(w).collect();
            s.tube(&way, 10, |u| { let v = table(&[0.010, 0.027, 0.033, 0.035, 0.033, 0.030, 0.0255, 0.0235, 0.0210, 0.0172, 0.0142, 0.0140, 0.0132, 0.0128, 0.0125], u); [v, v * 0.84] }, |u, up| mix(fur(0.265 + u * 0.10, 0.3 + 0.3 * up), coat[2], smooth(0.78, 0.92, u) * 0.8));
            paw(s, &w, foot, (p.toes * (1.0 - k) - 66.0 * wash).to_radians(), side, c.dir, coat[2]);
        } else {
            let glide = (local - HOME[i]) * 0.05;
            let top = vec3(rump.x + 0.028 + glide, rump.y - 0.006, rump.z + (0.030 + 0.018 * k) * side);
            let ground = vec3(local, 0.012 + lift, 0.025 * side);
            // Sitting, the whole foot lies on the ground, before the hips.
            let foot = ground.lerp(vec3(0.004, 0.011, 0.056 * side), k);
            let j = bones(top, foot, p.lean + (4.0 - p.lean) * k, LEG, vec3(1.0, 0.9 * k, 0.10 * side + 0.12 * k * side));
            let way: Vec<Vec3> = limb(&j).into_iter().map(w).collect();
            s.tube(&way, 10, |u| { let v = table(&[0.034, 0.045, 0.037, 0.0315, 0.0270, 0.0215, 0.0150, 0.0150, 0.0135, 0.0126, 0.0125], u) * (1.0 + 0.16 * k * (1.0 - u)); [v, v * (0.76 + 0.10 * u)] }, |u, up| mix(fur(0.05 + u * 0.12, 0.3 + 0.3 * up), coat[2], smooth(0.84, 0.97, u) * 0.8));
            paw(s, &w, foot, (p.toes * (1.0 - k)).to_radians(), side, c.dir, coat[2]);
        }
    }
    s.hair = Some(1.0);
    // The tail: a chain whose end comes late.
    let tail: Vec<Vec3> = (0..=16).map(|i| {
        let u = i as f32 / 16.0;
        let swing = table(&[0.0, c.tail[0].x * 0.35, c.tail[1].x, c.tail[2].x * 1.7], u);
        // Carried in a long low bow with its tip up.
        let up = rump + vec3(-0.036 - 0.235 * u + 0.045 * u * u, 0.012 - 0.150 * u + 0.330 * u * u + 0.02 * swing, 0.13 * swing * u);
        // Upright with a hook at its end, or straight behind in a hurry.
        let high = rump + vec3(-0.030 - 0.060 * u - 0.050 * (u - 0.80).max(0.0) * 5.0 * (1.0 + swing), 0.018 + 0.250 * u - 0.12 * (u - 0.86).max(0.0), 0.10 * swing * u);
        let behind = rump + vec3(-0.036 - 0.255 * u, 0.010 + 0.050 * u + (0.05 * bow - rock) * u * u, 0.05 * swing * u);
        let up = up.lerp(high, if c.proud { smooth(0.0, 0.3, c.speed) * (1.0 - leap) } else { 0.0 }).lerp(behind, (leap + 0.8 * low_wait).min(1.0));
        // Sitting, it lies around the paws, and only its end moves.
        let q = 0.30 + 2.9 * u;
        let lie = vec3(-0.160 * q.cos() - 0.008, 0.019 + 0.045 * swing.abs() * u * u, 0.120 * q.sin() + 0.03 * swing * u * u);
        w(up.lerp(lie, k))
    }).collect();
    s.tube(&tail, 9, |u| { let v = table(&[0.019, 0.018, 0.0175, 0.017, 0.016, 0.013, 0.004], u); [v, v] }, |u, up| mix(fur(u * 0.55, up.max(0.0)), coat[if c.coat == 2 { 2 } else { 1 }], smooth(0.80, 0.88, u)));
    // The head looks to the player, who is at +z.
    let yaw = c.heading() + c.look[0].x * PI * 0.40 * (1.0 - c.heading() * 0.55);
    let pitch = c.look[1].x - 0.35 * g + 0.06 * lick;
    let fwd = vec3(yaw.cos() * pitch.cos() * c.dir, pitch.sin(), yaw.sin() * pitch.cos());
    let right = vec3(-yaw.sin() * c.dir, 0.0, yaw.cos());
    let up = right.cross(fwd).normalize() * c.dir;
    let turn = Mat3::from_cols(fwd, up, right);
    let h = w(head);
    let q = |p: Vec3| h + turn * p * 1.12;
    s.hair = Some(0.36);
    s.ball(h, vec3(0.054, 0.048, 0.054), turn, |d| mix(fur(0.40 + d.z * 0.05, 0.3 + d.y), coat[2], smooth(0.45, 0.85, d.x) * smooth(0.25, -0.25, d.y)), 0.0);
    // Cheeks, muzzle, chin.
    s.hair = Some(0.30);
    for z in [-1.0, 1.0] { s.ball(q(vec3(0.012, -0.014, 0.026 * z)), vec3(0.030, 0.024, 0.022), turn, |d| mix(fur(0.42, 0.2 + d.y), coat[2], smooth(0.2, -0.5, d.y)), 0.0); s.hair = Some(0.12); s.ball(q(vec3(0.040, -0.013, 0.0085 * z)), vec3(0.019, 0.0120, 0.0135), turn, |_| coat[2], 0.0); }
    s.ball(q(vec3(0.040, -0.024, 0.0)), vec3(0.014, 0.009, 0.011), turn, |_| coat[2], 0.0);
    s.hair = Some(0.0);
    s.ball(q(vec3(0.0595, -0.004, 0.0)), vec3(0.0055, 0.0042, 0.0062), turn, |_| [0.80, 0.46, 0.42], 0.0);
    if g > 0.5 && lick > 0.0 { s.ball(q(vec3(0.058, -0.022, 0.0)), vec3(0.012, 0.003, 0.006), turn, |_| [0.88, 0.48, 0.48], 0.0); }
    for (j, z) in [-1.0f32, 1.0].into_iter().enumerate() {
        // Ears listen each for itself; washing lays them back.
        let ear = (c.ears[j].x * 0.9).clamp(-0.5, 0.6) + 0.25 * g + 0.2 * e + 0.35 * leap;
        let base = q(vec3(-0.004, 0.024, 0.026 * z));
        let tip = q(vec3(-0.008 - 0.030 * ear, 0.069 - 0.013 * ear.abs(), (0.039 + 0.020 * ear) * z));
        let (wide, front) = (turn * vec3(-0.55 * z, 0.0, 1.0).normalize(), turn * vec3(1.0, 0.0, 0.55 * z).normalize());
        s.cone(base, tip, wide, front, 0.031, 0.013, fur(0.41, 0.8), mix(coat[0], [0.85, 0.60, 0.55], 0.6));
        // A cat closes its eyes slowly when it is content.
        let b = (t * 0.17).fract();
        let open = 1.0 - 0.9 * smooth(0.0, 0.03, b) * (1.0 - smooth(0.05, 0.09, b));
        let open = open * (1.0 - 0.75 * g) * (1.0 - 0.6 * e);
        let m = vec3(0.041, 0.009, 0.020 * z);
        let glow = if night { 0.75 } else { 0.15 };
        s.ball(q(m), vec3(0.0075, 0.0088 * open.max(0.10), 0.0090), turn, |_| if c.coat == 3 { [0.45, 0.70, 0.90] } else { [0.72, 0.78, 0.25] }, glow);
        s.ball(q(m + vec3(0.0050, 0.0, 0.0010 * z)), vec3(0.0036, 0.0070 * open.max(0.10), if night { 0.0050 } else { 0.0028 }), turn, |_| [0.03, 0.03, 0.03], 0.0);
        for j in 0..4 {
            let a = q(vec3(0.052, -0.011 + 0.003 * j as f32, 0.015 * z));
            let b = q(vec3(0.040, -0.026 + 0.013 * j as f32 + 0.003 * (t * 3.0 + j as f32).sin(), 0.078 * z));
            s.quad([a, b, b + Vec3::Y * 0.0006, a + Vec3::Y * 0.0013], [0.95, 0.94, 0.92], 0.0);
        }
    }
}

/// Toes and pad, lifted or hanging by an angle.
fn paw(s: &mut Shapes, w: &impl Fn(Vec3) -> Vec3, foot: Vec3, pitch: f32, side: f32, dir: f32, c: Rgb) {
    s.hair = Some(0.14);
    let turn = Mat3::from_rotation_z(pitch * dir);
    let d = Mat3::from_rotation_z(pitch);
    s.ball(w(foot + d * vec3(0.006, 0.000, 0.0)), vec3(0.021, 0.0135, 0.0165), turn, |_| c, 0.0);
    for z in [-1.0f32, 0.0, 1.0] { s.ball(w(foot + d * vec3(0.021 - 0.003 * z.abs(), -0.003, 0.0090 * z + 0.001 * side)), vec3(0.0095, 0.0080, 0.0062), turn, |_| mix(c, [0.8, 0.7, 0.65], 0.12), 0.0); }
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

/// The furry leg of a cat which sits beside the table, and wants to know what turns there.
fn leg(s: &mut Shapes, at: Vec3, k: f32, t: f32, coat: [Rgb; 3]) {
    let k = smooth(0.0, 1.0, k);
    let away = vec3(at.x + 0.52, at.y - 0.10, at.z + 0.12);
    let foot = away.lerp(at + vec3(0.018, 0.0, 0.020), k) + Vec3::Y * (0.07 * (k * PI).sin() + 0.002 * (t * 7.0).sin());
    let top = foot.lerp(vec3(0.86, at.y - 0.20, at.z + 0.30), 0.98) + vec3(0.30 * (1.0 - k), 0.0, 0.0);
    let line = [top, top.lerp(foot, 0.42) + vec3(0.0, 0.045, 0.0), top.lerp(foot, 0.80) + vec3(0.0, 0.028, 0.0), foot];
    let way: Vec<Vec3> = (0..=22).map(|j| through(&line, j as f32 / 22.0)).collect();
    s.hair = Some(0.75);
    s.tube(&way, 14, |u| { let v = table(&[0.062, 0.058, 0.050, 0.042, 0.036, 0.034, 0.033], u); [v, v] }, |u, up| {
        let stripe = smooth(0.25, 0.8, (u * 26.0 + up * 0.7).sin());
        mix(mix(coat[0], coat[1], stripe * 0.7), coat[2], smooth(0.70, 0.86, u))
    });
    s.hair = Some(0.42);
    let d = (foot - way[18]).normalize_or(-Vec3::X);
    let side = d.cross(Vec3::Y).normalize_or(Vec3::Z);
    let up = side.cross(d);
    s.ball(foot, vec3(0.039, 0.036, 0.039), Mat3::IDENTITY, |_| coat[2], 0.0);
    s.hair = Some(0.30);
    for (a, b) in [(-0.026f32, 0.004f32), (-0.009, 0.014), (0.009, 0.014), (0.026, 0.004)] { s.ball(foot + d * 0.026 + side * a + up * b, Vec3::splat(0.0155), Mat3::IDENTITY, |_| coat[2], 0.0); }
}

/// Leaves and needles on their way down: many in autumn, blossoms in spring, nothing in winter.
fn leaves(s: &mut Shapes, t: f32, night: bool, w: &Weather) {
    let mut r = Rng::new(31);
    let n = if w.cover > 0.5 { 0 } else { 6 + (26.0 * w.gold + 30.0 * w.petals) as usize };
    for _ in 0..n {
        let (a, b, c, v, h) = (r.unit(), r.unit(), r.unit(), r.range(0.8, 1.3), r.unit());
        let k = (t * 0.052 * v + a).fract();
        let p = vec3(-3.0 + 6.6 * b + k * 1.4 + 0.22 * (t * 0.9 * v + a * 9.0).sin(), 3.4 - 3.6 * k, -2.2 - 3.0 * c);
        let (x, y) = (t * 1.7 * v + a * 20.0, t * 1.1 * v + b * 20.0);
        let m = Mat3::from_rotation_y(y) * Mat3::from_rotation_x(x);
        let col = mix(mix([0.80, 0.72, 0.22], [0.86, 0.50, 0.18], h), [0.98, 0.80 + 0.12 * h, 0.86], if w.petals > 0.1 { 1.0 } else { 0.0 });
        let col = if w.gold > 0.5 && h > 0.6 { [0.76, 0.24, 0.14] } else { col };
        let size = 1.0 - 0.45 * w.petals.min(1.0);
        let col = if night { mix(col, [0.2, 0.25, 0.35], 0.55) } else { col };
        s.quad([m * vec3(0.045, 0.0, 0.0), m * vec3(0.0, 0.006, 0.024), m * vec3(-0.045, 0.0, 0.0), m * vec3(0.0, 0.006, -0.024)].map(|q| p + q * size), col, 0.25);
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
            for what in ["walks", "sits", "washes", "stretches", "runs", "stalks"] {
                l.call(0.0, what);
                for _ in 0..90 { l.step(1.0 / 60.0, place); }
                l.build(place, what == "sits", 0.3);
                assert!(l.body.v.len() > 1000 && l.shapes.v.len() < 60_000 && l.shapes.v.iter().chain(&l.body.v).all(|v| v.p.iter().all(|p| p.is_finite())));
            }
        }
    }

    /// The joints of a walking cat bend as far as those of a living one, and its bones keep their length.
    #[test]
    fn legs_bend_like_those_of_a_cat() {
        let mut l = Life::new(5);
        l.call(0.0, "walks");
        let angle = |a: Vec3, b: Vec3, c: Vec3| (a - b).angle_between(c - b).to_degrees();
        let mut seen = [[180.0f32, 0.0f32]; 4];
        let mut old: Option<[[Vec3; 4]; 4]> = None;
        for n in 0..400 {
            l.step(1.0 / 60.0, Place::Meadow);
            if n < 90 { continue }
            let now: [[Vec3; 4]; 4] = std::array::from_fn(|i| {
                let (p, front) = (l.cat.paws[i], i < 2);
                let at = p.u - l.cat.way;
                let swing = at - HOME[i];
                let (top, lift) = if front { (vec3(0.121 + swing * 0.42, 0.190, 0.0), 0.022) } else { (vec3(-0.150 + swing * 0.05, 0.208, 0.0), 0.019) };
                let b = if front { ARM } else { LEG };
                let j = bones(top, vec3(at, 0.012 + lift * p.up, 0.0), p.lean, b, if front { -Vec3::X } else { Vec3::X });
                for k in 0..3 { assert!(((j[k + 1] - j[k]).length() - b[k]).abs() < 0.004, "{i} {k} {}", (j[k + 1] - j[k]).length()); }
                for (s, a) in seen[if front { 0 } else { 2 }..].iter_mut().zip([angle(j[0], j[1], j[2]), angle(j[1], j[2], j[3])]) { *s = [s[0].min(a), s[1].max(a)]; }
                j
            });
            if let Some(o) = old { for (a, b) in o.iter().flatten().zip(now.iter().flatten()) { assert!((*a - *b).length() < 0.035, "jumps {}", (*a - *b).length()); } }
            old = Some(now);
        }
        let [elbow, _, knee, heel] = seen;
        assert!(elbow[0] > 95.0 && elbow[1] > 140.0 && knee[0] > 65.0 && knee[1] > 105.0 && knee[1] < 145.0 && heel[0] > 80.0 && heel[1] < 142.0, "{seen:?}");
    }

    /// What makes a walk look real: paws rest on the ground, and nothing jumps.
    #[test]
    fn paws_do_not_slide() {
        let mut l = Life::new(5);
        let (mut moods, mut rest, mut hurry) = (Vec::new(), 0, 0);
        for _ in 0..60 * 1800 {
            let (old, way, mood) = (l.cat.paws, l.cat.way, l.cat.mood);
            l.step(1.0 / 60.0, Place::Meadow);
            let c = &l.cat;
            hurry += usize::from(c.leap() > 0.9);
            if !moods.contains(&c.mood) { moods.push(c.mood); }
            if c.mood == Mood::Away || mood == Mood::Away { continue }
            for (a, b) in old.iter().zip(&c.paws) {
                if !a.air && !b.air { assert_eq!(a.u, b.u); rest += 1; }
                assert!((a.u - b.u).abs() < 0.12 && (a.up - b.up).abs() < 0.5, "{} {} {:?}", a.u - b.u, a.up - b.up, c.mood);
                assert!((b.u - c.way).abs() < 0.46, "{}", b.u - c.way);
            }
            // Walking, two paws are always on the ground; only in a leap it may fly.
            assert!(c.way >= way && (c.speed > 0.55 || c.paws.iter().filter(|p| !p.air).count() >= 1));
        }
        assert!(moods.len() == 7 && hurry > 60 && rest > 1000, "{moods:?}");
    }
}
