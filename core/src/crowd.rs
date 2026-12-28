//! The public of the auction: ten customers in three rows. They look around,
//! blink, nod to each other, raise a paddle to bid, and cheer when it is over.

use crate::life::Shapes;
use crate::order::PEOPLE;
use crate::rng::Rng;
use crate::room::Place;
use crate::ui::Spring;
use glam::{vec3, Vec3};

/// Pixels of one portrait, and how many are in a row of the picture.
pub const CELL: usize = 256;
pub const ACROSS: usize = 8;
/// The side of a portrait in its own units, and the height of its upper edge.
pub const SIDE: f32 = 3.0;
pub const UPPER: f32 = 1.6;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood { Calm, Blink, Happy, Arm }

/// Where a portrait is in the picture: left, top, right, bottom.
pub fn cell(who: usize, mood: Mood) -> [f32; 4] {
    let k = who % PEOPLE * 4 + mood as usize;
    let (w, h) = (ACROSS as f32, (PEOPLE * 4 / ACROSS) as f32);
    let (x, y) = ((k % ACROSS) as f32, (k / ACROSS) as f32);
    let e = 1.0 / CELL as f32;
    [(x + e) / w, (y + e) / h, (x + 1.0 - e) / w, (y + 1.0 - e) / h]
}

/// Everybody blinks on their own time.
pub fn blinks(who: usize, t: f32) -> bool {
    let k = (t * (0.21 + 0.017 * who as f32) + who as f32 * 0.37).fract();
    k < 0.030 || (who % 3 == 0 && (0.055..0.080).contains(&k))
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct FolkVertex { pub p: [f32; 3], pub u: [f32; 2], pub c: [u8; 4] }

#[derive(Clone, Copy, Default)]
struct Seat { row: usize, x: f32, up: Spring, hop: Spring, arm: Spring, lean: Spring, to: f32, turn: f32, glad: f32, bid: u32 }

/// A number on a paddle, for the interface to write.
pub struct Sign { pub at: Vec3, pub price: u32, pub size: f32 }

pub struct Crowd {
    seats: [Seat; PEOPLE],
    /// From nobody to all being there.
    show: f32,
    time: f32,
    leader: Option<usize>,
    rng: Rng,
    /// The three rows, from the back: people, and what they sit behind.
    pub folk: [Vec<FolkVertex>; 3],
    pub rails: [Shapes; 3],
    pub signs: Vec<Sign>,
}

/// Depth, height of the rail and size for the rows, from the back.
const ROWS: [[f32; 3]; 3] = [[-3.05, 1.46, 0.262], [-2.45, 1.00, 0.255], [-1.90, 0.56, 0.250]];
/// Row and place of everybody, from -1 to 1. The middle belongs to the vase.
const PLACES: [(usize, f32); PEOPLE] = [(1, -0.42), (0, 0.33), (2, 0.92), (0, -1.0), (1, 0.45), (0, 1.0), (1, 1.0), (1, -1.0), (2, -0.92), (0, -0.33)];

impl Crowd {
    pub fn new(seed: u64) -> Crowd {
        let mut seats = [Seat::default(); PEOPLE];
        for (s, (row, x)) in seats.iter_mut().zip(PLACES) { (s.row, s.x) = (row, x); }
        Crowd { seats, show: 0.0, time: 0.0, leader: None, rng: Rng::new(seed ^ 0xC0D), folk: Default::default(), rails: Default::default(), signs: Vec::new() }
    }

    pub fn here(&self) -> bool {
        self.show > 0.002
    }

    /// A new vase, a new sale.
    pub fn begin(&mut self) {
        self.leader = None;
        self.time = 0.0;
        for s in &mut self.seats { *s = Seat { row: s.row, x: s.x, turn: self.rng.range(0.2, 3.0), ..Default::default() }; }
    }

    /// Somebody raises the paddle, and the others turn their heads.
    pub fn bid(&mut self, who: usize, price: u32) {
        self.leader = Some(who);
        let me = self.seats[who];
        for (k, s) in self.seats.iter_mut().enumerate() {
            if k == who {
                s.hop.v += 2.6;
                s.glad = 1.6;
                s.bid = price;
            } else {
                // Some are quicker than others.
                s.to = (me.x - s.x).clamp(-1.0, 1.0) * 0.13;
                s.turn = self.rng.range(0.7, 1.9);
                if self.rng.chance(0.25) { s.hop.v += 0.8; }
            }
        }
    }

    pub fn cheer(&mut self) {
        for s in &mut self.seats {
            s.glad = self.rng.range(2.4, 4.2);
            s.hop.v += self.rng.range(1.2, 3.2);
        }
    }

    pub fn step(&mut self, dt: f32, here: bool) {
        self.show += (f32::from(u8::from(here)) - self.show) * (1.0 - (-dt * if here { 3.6 } else { 6.0 }).exp());
        if !self.here() { return }
        self.time += dt;
        for (k, s) in self.seats.iter_mut().enumerate() {
            // They take their seats one after another.
            let there = here && self.time > 0.25 + 0.09 * ((k * 7) % PEOPLE) as f32;
            s.up.step(if there { 1.0 } else { 0.0 }, 120.0, 13.0, dt);
            s.hop.step(0.0, 190.0, 9.0, dt);
            s.arm.step(if self.leader == Some(k) { 1.0 } else { 0.0 }, 150.0, 15.0, dt);
            s.turn -= dt;
            s.glad -= dt;
            if s.turn < 0.0 {
                // A word to a neighbour, or back to the vase.
                s.turn = self.rng.range(1.2, 4.5);
                s.to = if self.rng.chance(0.45) { self.rng.range(-0.11, 0.11) } else { 0.0 };
            }
            s.lean.step(s.to, 38.0, 8.5, dt);
            // Joy does not sit still.
            if s.glad > 2.0 && s.hop.x.abs() < 0.02 && self.rng.chance(dt * 5.0) { s.hop.v += self.rng.range(1.0, 2.6); }
        }
    }

    /// Builds the rows for this moment. `wide` is half of what can be seen one metre away.
    pub fn build(&mut self, place: Place, eye: Vec3, at: Vec3, wide: f32, light: Vec3) {
        self.signs.clear();
        let t = self.time;
        let k = self.show * self.show * (3.0 - 2.0 * self.show);
        for (r, [z, y, size]) in ROWS.into_iter().enumerate() {
            let rail = y - (1.0 - k) * (1.5 + 0.3 * r as f32);
            let half = (wide * (eye.z - z)).min(2.3);
            // The middle of the picture at this depth.
            let mid = eye.x + (at.x - eye.x) * (eye.z - z) / (eye.z - at.z);
            let v = &mut self.folk[r];
            v.clear();
            for (who, s) in self.seats.iter().enumerate().filter(|(_, s)| s.row == r) {
                let x = mid + s.x * (half - size * 0.95);
                // The breast ends behind the rail.
                let base = vec3(x, rail + size * (1.12 - 2.6 * (1.0 - s.up.x) + s.hop.x * 0.9), z);
                let f = who as f32;
                let breath = 1.0 + 0.008 * (t * 1.7 + f * 1.9).sin() + s.hop.v.clamp(-3.0, 3.0) * 0.018;
                let lean = s.lean.x + 0.018 * (t * (0.7 + 0.05 * f) + f * 2.0).sin();
                let far = 1.0 - 0.10 * (2 - r) as f32;
                let c = (light * far).to_array().map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
                let c = [c[0], c[1], c[2], 255];
                let mut put = |mood: Mood, m: Vec3, foot: f32, turn: f32, tall: f32| {
                    let uv = cell(who, mood);
                    let (sn, cs) = turn.sin_cos();
                    for (i, j) in [(0, 1), (1, 1), (1, 0), (0, 0)] {
                        let (a, b) = ((i as f32 - 0.5) * SIDE * size, (UPPER - j as f32 * SIDE - foot) * size * tall);
                        v.push(FolkVertex { p: [m.x + a * cs + b * sn, m.y + foot * size + b * cs - a * sn, m.z], u: [uv[i * 2], uv[j * 2 + 1]], c });
                    }
                };
                if s.arm.x > 0.02 {
                    // The arm comes from behind the head, on the side with more room.
                    let side = if s.x > 0.0 { -1.0 } else { 1.0 };
                    let turn = side * (0.10 + 0.07 * (t * 5.0).sin() * (s.glad * 0.7).clamp(0.0, 1.0)) + lean;
                    let m = base + vec3(side * 0.42 * size, (0.68 + (s.arm.x - 1.0) * 3.2) * size, -0.004);
                    put(Mood::Arm, m, -1.4, turn, 1.0);
                    if s.arm.x > 0.9 {
                        let l = (0.72 + 1.4) * size;
                        self.signs.push(Sign { at: vec3(m.x + l * turn.sin(), m.y - 1.4 * size + l * turn.cos(), m.z), price: s.bid, size: size * 1.2 });
                    }
                }
                let mood = if s.glad > 0.0 { Mood::Happy } else if blinks(who, t + 3.0) { Mood::Blink } else { Mood::Calm };
                put(mood, base, -1.4, lean, breath);
            }
            rows(&mut self.rails[r], place, z + 0.13, rail, mid, half + 0.3, r);
        }
    }
}

/// Trunks on top of each other in the wood, boards in the workshop.
fn rows(s: &mut Shapes, place: Place, z: f32, y: f32, mid: f32, half: f32, r: usize) {
    s.v.clear();
    s.i.clear();
    let n = 26;
    let bark = place == Place::Meadow;
    let thick = if bark { 0.088 } else { 0.078 };
    for k in 0..4 {
        let own = r as f32 * 2.1 + k as f32 * 1.3;
        let wob = |x: f32, q: f32| if bark { (x * q + own).sin() } else { 0.0 };
        let (h, fore) = (y - thick - k as f32 * thick * 1.93, if bark { 0.012 * k as f32 } else { 0.0 });
        let way: Vec<Vec3> = (0..=n).map(|i| { let x = -half + 2.0 * half * i as f32 / n as f32; vec3(mid + x, h + 0.006 * wob(x, 2.3), z + fore + 0.008 * wob(x, 3.1)) }).collect();
        s.tube(&way, 14, |t| { let q = 1.0 + 0.05 * wob(t * 7.0, 3.0); [thick * q, if bark { thick * q } else { 0.030 }] }, |t, up| {
            let x = t * half * 2.0;
            if bark {
                // Furrows, and a little moss where the rain falls.
                let line = ((x * 9.0 + up * 17.0 + own).sin() * (x * 23.0 - up * 31.0).sin()).abs();
                let moss = if k == 0 { ((up - 0.62) * 2.6 + 0.55 * (x * 4.0 + own).sin()).clamp(0.0, 0.8) } else { 0.0 };
                let w = (0.70 + 0.16 * line) * (0.62 + 0.38 * (up * 0.5 + 0.5));
                [w * (1.0 - moss) + 0.50 * moss, w * 0.84 * (1.0 - moss) + 0.58 * moss, w * 0.68 * (1.0 - moss) + 0.28 * moss]
            } else {
                let g = 0.03 * (x * 3.0 + up * 26.0 + own).sin() + 0.02 * (up * 71.0 + x).sin();
                let d = 0.80 + 0.20 * (up + 0.6).clamp(0.0, 1.0);
                [(0.66 + g) * d, (0.47 + g) * d, (0.33 + g) * d]
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_a_seat_and_room() {
        let mut c = Crowd::new(1);
        c.begin();
        for _ in 0..240 { c.step(1.0 / 60.0, true); }
        c.bid(4, 55);
        for _ in 0..60 { c.step(1.0 / 60.0, true); }
        c.build(Place::Meadow, vec3(0.0, 1.4, 2.9), vec3(0.0, 1.3, -0.8), 0.25, Vec3::ONE);
        assert_eq!(c.folk.iter().map(|f| f.len()).sum::<usize>(), 11 * 4);
        assert!(c.signs.len() == 1 && c.signs[0].price == 55);
        for f in &c.folk { assert!(f.iter().all(|v| v.p.iter().all(|p| p.is_finite()))); }
        c.cheer();
        for _ in 0..300 { c.step(1.0 / 60.0, false); }
        assert!(!c.here());
    }
}
