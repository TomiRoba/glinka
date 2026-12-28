//! Music and sounds. Everything is made by a small synthesiser: soft mallets
//! and round basses, as if the instruments were made of plasticine, playing in
//! the echo of the old bath.
//!
//! `Audio::fill` runs on the sound thread of the platform.

use crate::rng::Rng;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Tap, Open, Close, Toggle, Refuse,
    /// Clay under the fingers, with the speed of the hand.
    Squish(f32),
    /// Steps of a slider, with its place.
    Notch(f32),
    Pop, Door, Heat, Ready, Out, Brush, Dip, Stamp, Coin, Bid(u8), Gavel, Star(u8), Win, Paper,
    /// The first moment of the game.
    Hello,
}

impl Cue {
    /// How strongly the phone should shake, 0 to 2.
    pub fn shake(self) -> u8 {
        match self {
            Cue::Pop | Cue::Gavel | Cue::Out | Cue::Win | Cue::Refuse | Cue::Dip | Cue::Stamp | Cue::Door | Cue::Ready => 2,
            Cue::Tap | Cue::Toggle | Cue::Notch(_) | Cue::Star(_) | Cue::Bid(_) | Cue::Coin | Cue::Open => 1,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Wave {
    /// Wooden bar hit with a soft mallet.
    Mallet,
    /// Plucked tongue of metal, very soft.
    Kalimba,
    Pad, Bass, Sine, Noise,
    /// Sine with a wet vowel to it.
    Squash,
}

#[derive(Clone, Copy)]
struct Note { wave: Wave, f0: f32, f1: f32, at: f32, attack: f32, len: f32, vol: f32, pan: f32, phase: f32, low: f32, band: f32, music: bool }

fn pitch(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
}

fn sine(p: f32) -> f32 {
    let x = p - p.floor() - 0.5;
    let y = x * (8.0 - 16.0 * x.abs());
    -(0.225 * (y * y.abs() - y) + y)
}

struct Echo { buf: Vec<f32>, i: usize, low: f32 }

impl Echo {
    fn new(rate: f32, ms: f32) -> Echo {
        Echo { buf: vec![0.0; (rate * ms / 1000.0) as usize], i: 0, low: 0.0 }
    }
    fn comb(&mut self, x: f32) -> f32 {
        let y = self.buf[self.i];
        self.low += (y - self.low) * 0.42;
        self.buf[self.i] = x + self.low * 0.86;
        self.i = (self.i + 1) % self.buf.len();
        y
    }
    fn pass(&mut self, x: f32) -> f32 {
        let y = self.buf[self.i];
        self.buf[self.i] = x + y * 0.5;
        self.i = (self.i + 1) % self.buf.len();
        y - x * 0.5
    }
}

struct Song { bpm: f32, chords: &'static [[i8; 4]], scale: &'static [i8], lead: Wave }

/// The tunes make themselves up over these chords, so they never repeat exactly.
const SONGS: [Song; 3] = [
    Song { bpm: 72.0, chords: &[[41, 57, 60, 64], [40, 55, 59, 62], [38, 57, 60, 65], [43, 55, 59, 65], [41, 57, 60, 67], [45, 55, 60, 64], [38, 53, 57, 60], [43, 53, 57, 62]], scale: &[60, 62, 64, 67, 69, 72, 74, 76, 79], lead: Wave::Mallet },
    Song { bpm: 64.0, chords: &[[46, 58, 62, 65], [43, 58, 62, 67], [39, 58, 62, 67], [41, 57, 60, 63], [46, 57, 62, 65], [38, 57, 60, 65], [39, 55, 58, 62], [41, 55, 60, 65]], scale: &[62, 65, 67, 70, 72, 74, 77, 79, 82], lead: Wave::Kalimba },
    Song { bpm: 80.0, chords: &[[43, 59, 62, 66], [40, 59, 62, 67], [36, 59, 64, 67], [38, 57, 60, 66], [43, 57, 62, 66], [47, 57, 62, 66], [36, 55, 59, 64], [38, 55, 60, 64]], scale: &[62, 64, 67, 69, 71, 74, 76, 79, 81], lead: Wave::Mallet },
];

pub struct Audio {
    rate: f32,
    notes: Vec<Note>,
    combs: [Vec<Echo>; 2],
    passes: [Vec<Echo>; 2],
    song: usize,
    bar: usize,
    wait: f32,
    /// The motif which comes back.
    motif: Vec<(f32, usize)>,
    last: usize,
    music: f32,
    sound: f32,
    fire: f32,
    fire_now: f32,
    gain: f32,
    squish: f32,
    low: [f32; 4],
    rng: Rng,
}

impl Audio {
    pub fn new(rate: u32) -> Audio {
        let r = rate as f32;
        let make = |d: f32| [31.7, 38.3, 43.1, 47.9].iter().map(|m| Echo::new(r, m + d)).collect::<Vec<_>>();
        let pass = |d: f32| vec![Echo::new(r, 5.1 + d), Echo::new(r, 1.7 + d)];
        Audio {
            rate: r, notes: Vec::with_capacity(72), combs: [make(0.0), make(0.9)], passes: [pass(0.0), pass(0.3)], song: 0, bar: 0, wait: 1.6, motif: Vec::new(), last: 4,
            music: 0.7, sound: 0.8, fire: 0.0, fire_now: 0.0, gain: 0.0, squish: 0.0, low: [0.0; 4], rng: Rng::new(2024),
        }
    }

    /// `fire` is how loud the kiln burns.
    pub fn set(&mut self, music: f32, sound: f32, fire: f32) {
        (self.music, self.sound, self.fire) = (music, sound, fire);
    }

    fn play(&mut self, wave: Wave, at: f32, f: (f32, f32), attack: f32, len: f32, vol: f32) {
        if self.notes.len() < 64 {
            let pan = self.rng.range(-0.2, 0.2);
            self.notes.push(Note { wave, f0: f.0, f1: f.1, at: -at, attack, len, vol, pan, phase: 0.0, low: 0.0, band: 0.0, music: false });
        }
    }
    fn tune(&mut self, wave: Wave, notes: &[(f32, f32)], len: f32, vol: f32) {
        for (at, n) in notes { self.play(wave, *at, (pitch(*n), pitch(*n)), 0.004, len, vol); }
    }

    pub fn cue(&mut self, c: Cue) {
        use Wave::*;
        let r = self.rng.range(0.93, 1.07);
        match c {
            Cue::Tap => { self.play(Squash, 0.0, (330.0 * r, 210.0 * r), 0.003, 0.08, 0.32); self.play(Noise, 0.0, (900.0, 400.0), 0.002, 0.03, 0.12) }
            Cue::Open => { self.play(Squash, 0.0, (170.0, 420.0), 0.012, 0.16, 0.22); self.tune(Mallet, &[(0.05, 72.0)], 0.4, 0.10) }
            Cue::Close => self.play(Squash, 0.0, (380.0, 160.0), 0.008, 0.13, 0.22),
            Cue::Toggle => { self.play(Squash, 0.0, (260.0, 480.0), 0.003, 0.09, 0.3); self.tune(Kalimba, &[(0.03, 79.0)], 0.4, 0.12) }
            Cue::Refuse => { self.play(Squash, 0.0, (190.0, 140.0), 0.004, 0.1, 0.4); self.play(Squash, 0.11, (150.0, 105.0), 0.004, 0.14, 0.4) }
            Cue::Squish(v) => {
                if self.squish > 0.0 { return }
                self.squish = 0.09;
                let v = v.clamp(0.0, 1.0);
                let f = self.rng.range(130.0, 260.0);
                let up = if self.rng.chance(0.5) { 1.5 } else { 0.65 };
                self.play(Squash, 0.0, (f, f * up), 0.03, 0.13, 0.05 + 0.10 * v);
                self.play(Noise, 0.0, (500.0 + 700.0 * v, 260.0), 0.03, 0.12, 0.05 + 0.12 * v);
            }
            Cue::Notch(t) => { let f = pitch(60.0 + (t * 24.0).round()); self.play(Mallet, 0.0, (f, f), 0.002, 0.12, 0.11) }
            Cue::Pop => { self.play(Squash, 0.0, (240.0, 760.0), 0.003, 0.09, 0.42); self.tune(Mallet, &[(0.04, 76.0)], 0.35, 0.14) }
            Cue::Door => { self.play(Noise, 0.0, (240.0, 120.0), 0.02, 0.4, 0.5); self.play(Sine, 0.02, (95.0, 55.0), 0.004, 0.3, 0.6) }
            Cue::Heat => self.play(Noise, 0.0, (300.0, 1400.0), 0.3, 0.9, 0.35),
            Cue::Ready => self.tune(Kalimba, &[(0.0, 84.0), (0.14, 88.0), (0.28, 84.0), (0.42, 88.0)], 0.7, 0.24),
            Cue::Out => { self.play(Noise, 0.0, (1800.0, 300.0), 0.02, 0.5, 0.3); self.tune(Mallet, &[(0.1, 67.0), (0.2, 72.0), (0.3, 76.0)], 0.9, 0.26) }
            Cue::Brush => { let f = 1500.0 * r; self.play(Noise, 0.0, (f, f * 0.7), 0.04, 0.12, 0.07) }
            Cue::Dip => { for i in 0..4 { let f = self.rng.range(300.0, 620.0); self.play(Sine, 0.05 * i as f32, (f, f * 1.7), 0.004, 0.07, 0.22) } self.play(Noise, 0.0, (700.0, 300.0), 0.02, 0.25, 0.2) }
            Cue::Stamp => { self.play(Sine, 0.0, (170.0, 80.0), 0.002, 0.12, 0.6); self.play(Noise, 0.0, (1200.0, 400.0), 0.001, 0.05, 0.3); self.tune(Mallet, &[(0.03, 74.0)], 0.4, 0.14) }
            Cue::Coin => self.tune(Kalimba, &[(0.0, 88.0 + (r - 1.0) * 20.0), (0.05, 93.0)], 0.45, 0.16),
            Cue::Bid(n) => { let k = 64.0 + (n as f32 * 2.0).min(22.0); self.tune(Mallet, &[(0.0, k), (0.07, k + 5.0)], 0.4, 0.28) }
            Cue::Gavel => { for t in [0.0, 0.22] { self.play(Noise, t, (2600.0, 500.0), 0.001, 0.05, 0.7); self.play(Sine, t, (260.0, 120.0), 0.001, 0.12, 0.8) } }
            Cue::Star(n) => { let k = [67.0, 71.0, 74.0, 79.0, 83.0][n as usize % 5]; self.tune(Kalimba, &[(0.0, k), (0.02, k + 12.0)], 0.9, 0.26); self.play(Squash, 0.0, (300.0, 700.0), 0.003, 0.07, 0.25) }
            Cue::Win => self.tune(Mallet, &[(0.0, 60.0), (0.0, 67.0), (0.12, 72.0), (0.24, 76.0), (0.36, 79.0), (0.55, 84.0)], 1.6, 0.24),
            Cue::Paper => { for t in [0.0, 0.05, 0.11] { let f = self.rng.range(2400.0, 4200.0); self.play(Noise, t, (f, f * 0.6), 0.01, 0.07, 0.16) } }
            Cue::Hello => {
                for (t, f) in [(0.12, 150.0), (0.52, 190.0), (0.86, 240.0)] { self.play(Squash, t, (f, f * 2.1), 0.02, 0.2, 0.4); self.play(Noise, t, (700.0, 300.0), 0.02, 0.14, 0.18) }
                self.tune(Mallet, &[(1.15, 65.0), (1.27, 69.0), (1.39, 72.0), (1.55, 76.0), (1.8, 84.0)], 1.6, 0.22);
            }
        }
    }

    fn compose(&mut self) {
        let s = &SONGS[self.song];
        let beat = 60.0 / s.bpm;
        let c = s.chords[self.bar % s.chords.len()];
        let mut add = |wave: Wave, at: f32, n: f32, len: f32, vol: f32, pan: f32, attack: f32| {
            self.notes.push(Note { wave, f0: pitch(n), f1: pitch(n), at: -at, attack, len, vol, pan, phase: 0.0, low: 0.0, band: 0.0, music: true });
        };
        let r = &mut self.rng;
        add(Wave::Bass, 0.0, c[0] as f32, beat * 2.2, 0.34, 0.0, 0.02);
        if r.chance(0.7) { add(Wave::Bass, beat * 2.5, c[0] as f32 + if r.chance(0.3) { 7.0 } else { 0.0 }, beat * 1.3, 0.24, 0.0, 0.02); }
        for (i, n) in c[1..].iter().enumerate() { add(Wave::Pad, 0.0, *n as f32, beat * 4.6, 0.055, [-0.6, 0.0, 0.6][i], 0.9); }
        // Rolling accompaniment.
        for i in 0..8 {
            if i % 2 == 1 && r.chance(0.45) { continue }
            let n = c[1 + [0, 1, 2, 1, 0, 2, 1, 2][i]] as f32;
            let late = if i % 2 == 1 { beat * 0.08 } else { 0.0 };
            add(Wave::Mallet, beat * 0.5 * i as f32 + late + r.range(0.0, 0.012), n, 0.55, 0.085 + r.unit() * 0.03, -0.35, 0.004);
        }
        // Every phrase of four bars takes up the motif, answers it and rests.
        if self.bar % 4 == 0 && (self.bar % 8 == 0 || self.motif.is_empty()) {
            self.motif.clear();
            let mut at = if r.chance(0.5) { 0.0 } else { 0.5 };
            while at < 3.5 {
                let step = r.pick(&[-2i32, -1, -1, 1, 1, 2]);
                self.last = (self.last as i32 + step).clamp(0, s.scale.len() as i32 - 1) as usize;
                self.motif.push((at, self.last));
                at += r.pick(&[0.5, 0.5, 1.0, 1.0, 1.5]);
            }
        }
        if self.bar >= 2 && self.bar % 4 != 3 {
            let shift = [0i32, 1, -1][self.bar % 4 % 3];
            for (at, k) in self.motif.iter().copied() {
                if self.bar % 4 == 2 && at > 2.0 { break }
                let k = (k as i32 + shift).clamp(0, s.scale.len() as i32 - 1) as usize;
                let n = s.scale[k] as f32 + if s.lead == Wave::Kalimba { 0.0 } else { 12.0 };
                add(s.lead, at * beat + r.range(0.0, 0.015), n, 1.3, 0.15 + r.unit() * 0.03, 0.3, 0.004);
            }
        }
        // A drop of water now and then.
        if r.chance(0.35) {
            let at = r.range(0.0, beat * 4.0);
            let f = r.range(900.0, 1700.0);
            self.notes.push(Note { wave: Wave::Sine, f0: f, f1: f * 1.6, at: -at, attack: 0.002, len: 0.06, vol: 0.06, pan: r.range(-0.8, 0.8), phase: 0.0, low: 0.0, band: 0.0, music: true });
        }
        self.bar += 1;
        self.wait += beat * 4.0;
        if self.bar % 32 == 0 {
            self.song = (self.song + 1) % SONGS.len();
            self.wait += 3.0;
        }
    }

    /// Interleaved stereo.
    pub fn fill(&mut self, out: &mut [i16]) {
        let dt = 1.0 / self.rate;
        for block in out.chunks_mut(128) {
            let len = block.len() as f32 * 0.5 * dt;
            self.wait -= len;
            self.squish -= len;
            if self.wait <= 0.0 { self.compose(); }
            self.notes.retain(|n| n.at < n.len * 1.02 + 0.02);
            for f in block.chunks_exact_mut(2) {
                self.gain += (self.music - self.gain) * dt * 3.0;
                self.fire_now += (self.fire - self.fire_now) * dt * 2.0;
                let (mut l, mut r, mut wet) = (0.0f32, 0.0f32, 0.0f32);
                for n in &mut self.notes {
                    n.at += dt;
                    if n.at < 0.0 { continue }
                    let k = (n.at / n.len).min(1.0);
                    let f = n.f0 + (n.f1 - n.f0) * k;
                    n.phase += f * dt;
                    let p = n.phase;
                    let up = (n.at / n.attack).min(1.0);
                    let fall = 1.0 - k;
                    let v = match n.wave {
                        Wave::Mallet => { let e = fall * fall * fall; (sine(p) + 0.35 * sine(p * 3.93) * e * e + 0.12 * sine(p * 9.2) * e * e * e) * e }
                        Wave::Kalimba => { let e = fall * fall; (sine(p) + 0.25 * sine(p * 2.0) * e + 0.10 * sine(p * 5.4) * e * e * e) * e }
                        Wave::Pad => { let w = 1.0 + 0.0025 * sine(n.at * 0.21); (sine(p * w) + 0.4 * sine(p * 1.004 + 0.3) + 0.2 * sine(p * 2.002)) * (fall * 3.0).min(1.0) }
                        Wave::Bass => (sine(p) + 0.28 * sine(p * 2.0) * fall + 0.1 * sine(p * 3.0) * fall * fall) * fall.sqrt() * (fall * 6.0).min(1.0),
                        Wave::Sine => sine(p) * fall * fall,
                        Wave::Squash => { let m = 1.0 + 0.9 * sine(p * 0.5) * fall; sine(p + 0.22 * m * sine(p * 2.0)) * fall * fall }
                        Wave::Noise => {
                            let x = self.rng.unit() * 2.0 - 1.0;
                            let c = (TAU * f * dt).min(0.9);
                            n.low += c * n.band;
                            n.band += c * (x - n.low - 0.9 * n.band);
                            n.band * fall * fall
                        }
                    } * up * n.vol * if n.music { self.gain } else { self.sound };
                    l += v * (1.0 - n.pan * 0.7);
                    r += v * (1.0 + n.pan * 0.7);
                    wet += v * if n.music { 0.32 } else { 0.22 };
                }
                if self.fire_now > 0.002 {
                    // Rumble and crackling of the kiln.
                    let x = self.rng.unit() * 2.0 - 1.0;
                    self.low[2] += (x - self.low[2]) * 0.02;
                    self.low[3] += (self.low[2] - self.low[3]) * 0.05;
                    let v = (self.low[2] - self.low[3]) * 2.2 * self.fire_now * self.sound;
                    l += v;
                    r += v;
                    if self.rng.chance(dt * 9.0 * self.fire_now) && self.notes.len() < 60 {
                        let f = self.rng.range(1800.0, 5200.0);
                        let (vol, pan) = (self.rng.range(0.08, 0.35), self.rng.range(-0.6, 0.6));
                        self.notes.push(Note { wave: Wave::Noise, f0: f, f1: f * 0.5, at: 0.0, attack: 0.0008, len: 0.02, vol, pan, phase: 0.0, low: 0.0, band: 0.0, music: false });
                    }
                }
                let mut side = [0.0; 2];
                for c in 0..2 {
                    let mut w = self.combs[c].iter_mut().map(|e| e.comb(wet)).sum::<f32>() * 0.25;
                    for e in &mut self.passes[c] { w = e.pass(w); }
                    side[c] = w;
                }
                let mix = [l + side[0] * 0.9, r + side[1] * 0.9];
                for c in 0..2 {
                    // Rounds off the highest tones like clay would.
                    self.low[c] += (mix[c] - self.low[c]) * 0.6;
                    let v = self.low[c];
                    f[c] = ((v / (1.0 + v.abs() * 0.5)) * 27_000.0).clamp(-32_000.0, 32_000.0) as i16;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plays_without_clipping() {
        let mut a = Audio::new(32_000);
        a.set(1.0, 1.0, 1.0);
        let mut out = vec![0i16; 32_000 * 2 * 20];
        for (i, c) in out.chunks_mut(3200).enumerate() {
            if i % 8 == 0 { a.cue([Cue::Win, Cue::Gavel, Cue::Hello, Cue::Pop][i / 8 % 4]); }
            a.fill(c);
        }
        let loud = out.iter().map(|v| v.unsigned_abs()).max().unwrap();
        assert!((4_000..32_000).contains(&loud), "{loud}");
        let mean = out.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / out.len() as f64;
        assert!(mean.sqrt() > 400.0, "{}", mean.sqrt());
    }
}
