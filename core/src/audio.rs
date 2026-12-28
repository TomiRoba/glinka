//! Music and sounds. Everything is made by a small synthesiser: slow pads, a
//! few notes of a felt piano and a kalimba in a large, soft echo, and around
//! them what one hears at the place: wind, birds, crickets, a ticking clock.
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
    Pop, Door, Out,
    /// The clock while a vase is baked, from slow to fast, and its bell.
    Tick(f32), Bell,
    Meow, Brush, Dip, Stamp, Coin, Bid(u8), Gavel, Star(u8), Win, Paper,
    /// The hall of the auction fills or empties, is astonished, claps.
    Crowd(bool), Gasp, Applause,
    /// Somebody walks over the boards, louder or softer.
    Step(f32),
    /// Fired clay bursts.
    Crack,
    /// Rain, cold and warmth outside, each 0 to 1.
    Weather(f32, f32, f32),
    /// The first moment of the game.
    Hello,
}

impl Cue {
    /// How strongly the phone should shake, 0 to 2.
    pub fn shake(self) -> u8 {
        match self {
            Cue::Pop | Cue::Gavel | Cue::Out | Cue::Win | Cue::Refuse | Cue::Dip | Cue::Stamp | Cue::Door | Cue::Bell | Cue::Crack => 2,
            Cue::Tap | Cue::Toggle | Cue::Notch(_) | Cue::Star(_) | Cue::Bid(_) | Cue::Coin | Cue::Open | Cue::Tick(_) => 1,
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
    /// Piano with felt before its strings.
    Felt,
    Pad, Bass, Sine, Noise,
    /// A cat.
    Voice,
    /// Somebody talking further away: only the vowels are left.
    Talk,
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

struct Echo { buf: Vec<f32>, i: usize, low: f32, back: f32 }

impl Echo {
    fn new(rate: f32, ms: f32) -> Echo {
        Echo { buf: vec![0.0; (rate * ms / 1000.0) as usize], i: 0, low: 0.0, back: 0.905 }
    }
    fn comb(&mut self, x: f32) -> f32 {
        let y = self.buf[self.i];
        self.low += (y - self.low) * 0.42;
        self.buf[self.i] = x + self.low * self.back;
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

struct Song { bpm: f32, chords: &'static [[i8; 5]], scale: &'static [i8] }

/// The tunes make themselves up over these chords, so they never repeat exactly.
const SONGS: [Song; 4] = [
    // Wide chords which change by one or two notes only.
    Song { bpm: 52.0, chords: &[[41, 53, 60, 64, 67], [38, 53, 60, 64, 69], [43, 55, 59, 62, 69], [36, 55, 60, 64, 71]], scale: &[60, 64, 65, 67, 69, 72, 74, 76, 79, 81] },
    Song { bpm: 48.0, chords: &[[46, 58, 62, 65, 69], [43, 58, 62, 65, 70], [39, 58, 63, 67, 70], [41, 57, 60, 65, 67]], scale: &[62, 65, 67, 69, 70, 72, 74, 77, 79, 82] },
    Song { bpm: 54.0, chords: &[[38, 57, 62, 66, 69], [35, 57, 62, 66, 73], [43, 59, 62, 66, 69], [45, 57, 61, 64, 71]], scale: &[62, 64, 66, 69, 71, 73, 74, 76, 78, 81] },
    Song { bpm: 50.0, chords: &[[40, 55, 59, 62, 66], [36, 55, 59, 64, 67], [43, 55, 59, 62, 69], [38, 54, 57, 62, 66]], scale: &[62, 64, 66, 67, 69, 71, 74, 76, 78, 79] },
];

/// Where one is, for what can be heard there.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Air { #[default] Meadow, MeadowNight, Workshop, WorkshopNight, Hall }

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
    air: Air,
    /// Wind, water, crickets, and how near they are.
    near: [f32; 3],
    clock: f32,
    bird: f32,
    beat: f32,
    /// People: whether they are there, how loud, when the next word comes, how much they clap.
    crowd: bool,
    hum: f32,
    word: f32,
    clap: f32,
    claps: [[f32; 3]; 5],
    room: [f32; 4],
    /// Rain, cold and warmth now and where they go, and the filters of the rain.
    sky: [[f32; 3]; 2],
    rain: [f32; 3],
    drop: f32,
    gain: f32,
    squish: f32,
    tick: bool,
    voice: f32,
    low: [f32; 8],
    rng: Rng,
}

impl Audio {
    pub fn new(rate: u32) -> Audio {
        let r = rate as f32;
        let make = |d: f32| [53.3, 61.7, 71.9, 79.1].iter().map(|m| Echo::new(r, m + d)).collect::<Vec<_>>();
        let pass = |d: f32| vec![Echo::new(r, 11.3 + d), Echo::new(r, 3.7 + d)];
        Audio {
            rate: r, notes: Vec::with_capacity(96), combs: [make(0.0), make(1.9)], passes: [pass(0.0), pass(0.3)], song: 0, bar: 0, wait: 1.6, motif: Vec::new(), last: 4,
            music: 0.7, sound: 0.8, air: Air::Meadow, near: [0.0; 3], clock: 0.0, bird: 2.5, beat: 0.0, crowd: false, hum: 0.0, word: 0.0, clap: 0.0, claps: [[0.0; 3]; 5], room: [0.0; 4], sky: [[0.0, 0.0, 1.0]; 2], rain: [0.0; 3], drop: 0.0, gain: 0.0, squish: 0.0, tick: false, voice: 0.6, low: [0.0; 8], rng: Rng::new(2024),
        }
    }

    pub fn set(&mut self, music: f32, sound: f32, air: Air) {
        (self.music, self.sound, self.air) = (music, sound, air);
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
            Cue::Tick(k) => {
                // The two halves of a clock's step sound different.
                self.tick = !self.tick;
                let f = if self.tick { 1.0 } else { 0.78 } * (1.0 + 0.12 * k) * r.sqrt();
                self.play(Noise, 0.0, (5200.0 * f, 2600.0 * f), 0.0006, 0.022, 0.9);
                self.play(Sine, 0.0, (2350.0 * f, 2100.0 * f), 0.0006, 0.030, 0.17);
                self.play(Sine, 0.0, (840.0 * f, 700.0 * f), 0.001, 0.045, 0.24);
            }
            Cue::Bell => for (n, v, l) in [(88.0, 0.20, 2.4), (100.0, 0.09, 1.6), (95.1, 0.06, 1.2), (107.4, 0.04, 0.7)] { self.play(Kalimba, 0.0, (pitch(n), pitch(n)), 0.001, l, v); },
            Cue::Meow => { let f = self.rng.range(430.0, 560.0); self.play(Voice, 0.0, (f, f), 0.07, self.voice, 0.10); self.voice = self.rng.range(0.42, 0.8); }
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
            Cue::Crowd(on) => { self.crowd = on; if on { self.word = 0.2; } else { self.clap = self.clap.min(0.4); } }
            Cue::Crack => for (t, f, v) in [(0.0, 3400.0, 0.9), (0.035, 2300.0, 0.7), (0.09, 4100.0, 0.5), (0.16, 2900.0, 0.35)] {
                self.play(Noise, t, (f * r, f * 0.4), 0.0006, 0.035, v);
                self.play(Sine, t, (f * 0.42, f * 0.36), 0.0006, 0.05, v * 0.22);
            },
            Cue::Weather(a, b, c) => self.sky[1] = [a, b, c],
            Cue::Step(v) => { self.play(Sine, 0.0, (120.0 * r, 62.0), 0.003, 0.07, 0.20 * v); self.play(Noise, 0.0, (620.0 * r, 260.0), 0.002, 0.045, 0.16 * v) }
            // Many say "ooh", each at their own height.
            Cue::Gasp => for _ in 0..7 {
                let f = self.rng.range(150.0, 330.0);
                let (at, len) = (self.rng.range(0.02, 0.22), self.rng.range(0.5, 0.9));
                self.speak(at, (f * 0.94, f * 1.10), len, 0.036, 430.0);
            },
            Cue::Applause => {
                self.clap = 3.6;
                for _ in 0..5 { let f = self.rng.range(180.0, 360.0); let at = self.rng.range(0.05, 0.6); self.speak(at, (f, f * 1.25), 0.55, 0.036, 700.0); }
            }
            Cue::Hello => {
                for (t, f) in [(0.12, 150.0), (0.52, 190.0), (0.86, 240.0)] { self.play(Squash, t, (f, f * 2.1), 0.02, 0.2, 0.4); self.play(Noise, t, (700.0, 300.0), 0.02, 0.14, 0.18) }
                self.tune(Mallet, &[(1.15, 65.0), (1.27, 69.0), (1.39, 72.0), (1.55, 76.0), (1.8, 84.0)], 1.6, 0.22);
            }
        }
    }

    /// A vowel of somebody in the hall; `vowel` is where it rings.
    fn speak(&mut self, at: f32, f: (f32, f32), len: f32, vol: f32, vowel: f32) {
        if self.notes.len() < 84 {
            let pan = self.rng.range(-0.95, 0.95);
            self.notes.push(Note { wave: Wave::Talk, f0: f.0, f1: f.1, at: -at, attack: 0.05, len, vol, pan, phase: 0.0, low: vowel, band: 0.0, music: false });
        }
    }

    /// Voices of the public: short sentences of a few vowels, never a word one could understand.
    fn chatter(&mut self, dt: f32) {
        self.hum += (f32::from(u8::from(self.crowd)) - self.hum) * (dt * 1.4).min(1.0);
        if !self.crowd { return }
        self.word -= dt;
        if self.word > 0.0 { return }
        self.word = self.rng.range(0.10, 0.42);
        let base = if self.rng.chance(0.5) { self.rng.range(95.0, 145.0) } else { self.rng.range(170.0, 250.0) };
        let vol = self.rng.range(0.013, 0.031);
        let mut at = 0.0;
        for _ in 0..2 + self.rng.below(5) {
            let f = base * self.rng.range(0.88, 1.16);
            let len = self.rng.range(0.09, 0.21);
            let vowel = self.rng.pick(&[420.0, 520.0, 640.0, 760.0, 350.0]);
            let bend = self.rng.range(0.90, 1.08);
            self.speak(at, (f, f * bend), len, vol, vowel);
            at += len * 0.92;
        }
    }

    /// The next two bars: one chord, and a few notes above it.
    fn compose(&mut self) {
        let s = &SONGS[self.song];
        let beat = 60.0 / s.bpm;
        let c = s.chords[self.bar % s.chords.len()];
        let mut add = |wave: Wave, at: f32, n: f32, len: f32, vol: f32, pan: f32, attack: f32| {
            self.notes.push(Note { wave, f0: pitch(n), f1: pitch(n), at: -at, attack, len, vol, pan, phase: 0.0, low: 0.0, band: 0.0, music: true });
        };
        let r = &mut self.rng;
        let whole = beat * 8.0;
        add(Wave::Bass, 0.0, c[0] as f32, whole * 0.95, 0.17, 0.0, 0.7);
        for (i, n) in c[1..].iter().enumerate() { add(Wave::Pad, r.range(0.0, 0.8), *n as f32, whole * 1.45, 0.050, [-0.8, 0.5, -0.3, 0.8][i], 2.6); }
        if self.bar % 2 == 1 { add(Wave::Pad, 1.5, c[4] as f32 + 12.0, whole * 1.2, 0.013, 0.2, 3.5); }
        // The chord is laid down slowly, sometimes left out.
        if self.bar > 0 && r.chance(0.8) {
            let mut at = 0.0;
            for n in &c[1..] {
                add(Wave::Felt, at + r.range(0.0, 0.03), *n as f32, 4.5, 0.060 + r.unit() * 0.02, -0.35, 0.006);
                at += beat * r.pick(&[0.5, 0.5, 1.0]);
            }
        }
        // A motif of a few notes which returns, changed a little.
        if self.bar % 4 == 1 || self.motif.is_empty() {
            self.motif.clear();
            let mut at = r.pick(&[1.0, 1.5, 2.0]);
            while at < 6.5 {
                let step = r.pick(&[-2i32, -1, -1, 1, 1, 2, 3]);
                self.last = (self.last as i32 + step).clamp(1, s.scale.len() as i32 - 1) as usize;
                self.motif.push((at, self.last));
                at += r.pick(&[0.5, 1.0, 1.0, 1.5, 2.0]);
            }
        }
        if self.bar >= 1 && self.bar % 4 != 0 {
            let shift = [0i32, 0, 1, -1][self.bar % 4];
            let lead = if self.song % 2 == 0 { Wave::Felt } else { Wave::Kalimba };
            for (at, k) in self.motif.iter().copied() {
                if r.chance(0.2) { continue }
                let n = s.scale[(k as i32 + shift).clamp(0, s.scale.len() as i32 - 1) as usize] as f32;
                let up = if r.chance(0.25) { 12.0 } else { 0.0 };
                add(lead, at * beat + r.range(0.0, 0.03), n + up, 4.0, (0.085 + r.unit() * 0.03) * if up > 0.0 { 0.6 } else { 1.0 }, 0.35, 0.005);
            }
        }
        // Small bells far away.
        if r.chance(0.5) { let n = r.pick(s.scale) as f32 + 24.0; add(Wave::Kalimba, r.range(2.0, whole), n, 3.0, 0.016, r.range(-0.9, 0.9), 0.004); }
        self.bar += 1;
        self.wait += whole;
        if self.bar % 16 == 0 {
            self.song = (self.song + 1) % SONGS.len();
            self.wait += 4.0;
        }
    }

    /// Birds by day, an owl by night, the clock on the wall.
    fn around(&mut self, dt: f32) {
        // Only the public is heard in the hall.
        if self.air == Air::Hall { return }
        self.bird -= dt;
        self.clock += dt;
        let indoors = matches!(self.air, Air::Workshop | Air::WorkshopNight);
        // Single drops from the boughs, or on the window sill.
        self.drop -= dt;
        let rain = self.sky[0][0];
        let dripping = rain > 0.15 && self.drop <= 0.0;
        if dripping { self.drop = self.rng.range(0.03, 0.16) / rain; }
        let mut add = |f: (f32, f32), at: f32, attack: f32, len: f32, vol: f32, pan: f32, wave: Wave| if self.notes.len() < 70 {
            self.notes.push(Note { wave, f0: f.0, f1: f.1, at: -at, attack, len, vol, pan, phase: 0.0, low: 0.0, band: 0.0, music: false });
        };
        if dripping {
            let f = self.rng.range(700.0, 2100.0) * if indoors { 0.7 } else { 1.0 };
            let (vol, pan) = (self.rng.range(0.004, 0.022) * rain.sqrt(), self.rng.range(-0.95, 0.95));
            add((f, f * 1.5), 0.0, 0.002, 0.035, vol, pan, Wave::Sine);
        }
        if indoors && self.clock >= 1.0 {
            self.tick = !self.tick;
            let f = if self.tick { 1.0 } else { 0.8 };
            add((2600.0 * f, 1500.0 * f), 0.0, 0.001, 0.02, 0.16, -0.2, Wave::Noise);
            add((620.0 * f, 560.0 * f), 0.0, 0.001, 0.035, 0.025, -0.2, Wave::Sine);
        }
        if self.clock >= 1.0 { self.clock = (self.clock - 1.0).min(0.5); }
        if self.bird > 0.0 { return }
        let r = &mut self.rng;
        let (pan, far) = (r.range(-0.95, 0.95), r.range(0.35, 1.0) * if indoors { 0.35 } else { 1.0 });
        self.bird = r.range(1.6, 7.0);
        // In the rain they keep quiet, in the cold only few are left.
        if r.chance((rain * 1.6).max(self.sky[0][1] * 0.8).min(1.0)) { return }
        if matches!(self.air, Air::MeadowNight | Air::WorkshopNight) {
            // An owl, seldom.
            self.bird = r.range(14.0, 34.0);
            for (at, len) in [(0.0, 0.32), (0.55, 0.16), (0.78, 0.55)] { add((372.0, 352.0), at, 0.06, len, 0.045 * far, pan, Wave::Sine); }
            return;
        }
        let v = 0.034 * far;
        match r.below(5) {
            // Two falling tones like a great tit.
            0 => { let f = r.range(3300.0, 4300.0); for i in 0..2 + r.below(3) { let t = i as f32 * 0.33; add((f, f * 0.99), t, 0.02, 0.13, v, pan, Wave::Sine); add((f * 0.78, f * 0.77), t + 0.15, 0.02, 0.16, v, pan, Wave::Sine); } }
            // A trill.
            1 => { let f = r.range(3800.0, 5200.0); for i in 0..7 + r.below(7) { add((f * 1.12, f * 0.9), i as f32 * 0.062, 0.006, 0.05, v * 0.8, pan, Wave::Sine); } }
            // A blackbird thinks aloud.
            2 | 3 => { let mut t = 0.0; for _ in 0..4 + r.below(4) { let f = r.range(1700.0, 3000.0); let l = r.range(0.09, 0.24); add((f, f * r.range(0.8, 1.3)), t, 0.02, l, v * 1.15, pan, Wave::Sine); t += l * r.range(0.9, 1.5); } }
            // A cuckoo in the far wood.
            _ => for i in 0..2 + r.below(3) { let t = i as f32 * 1.35; add((700.0, 690.0), t, 0.03, 0.24, v * 0.9, pan, Wave::Sine); add((556.0, 548.0), t + 0.42, 0.03, 0.38, v * 0.9, pan, Wave::Sine); },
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
            self.around(len);
            self.chatter(len);
            self.clap = (self.clap - len).max(0.0);
            let goal = match self.air { Air::Meadow => [1.0, 1.0, 0.0], Air::MeadowNight => [0.55, 0.9, 1.0], Air::Workshop => [0.22, 0.0, 0.0], Air::WorkshopNight => [0.16, 0.0, 0.22], Air::Hall => [0.0; 3] };
            let k = (len * 0.5).min(1.0);
            for i in 0..3 { self.sky[0][i] += (self.sky[1][i] - self.sky[0][i]) * k; }
            let [rain, cold, warm] = self.sky[0];
            // Ice lies on the water, and crickets need a warm night.
            let goal = [goal[0], goal[1] * (1.0 - 0.8 * cold), goal[2] * warm * (1.0 - rain).max(0.0)];
            let wet = rain * match self.air { Air::Hall => 0.0, Air::Workshop | Air::WorkshopNight => 0.45, _ => 1.0 };
            let dull = if matches!(self.air, Air::Workshop | Air::WorkshopNight) { 0.10 } else { 0.34 };
            for (n, g) in self.near.iter_mut().zip(goal) { *n += (g - *n) * (len * 1.2).min(1.0); }
            self.beat = (self.beat + len) % 7200.0;
            let t = self.beat;
            // Gusts, and small waves at the shore.
            let gust = 0.55 + 0.28 * sine(t * 0.071) + 0.17 * sine(t * 0.187 + 0.4);
            let wave = 0.5 + 0.5 * sine(t * 0.16);
            // Two crickets which are not quite in step.
            let chirp = [(1.9f32, 0.0f32), (2.3, 0.35)].map(|(v, o)| { let k = (t * v + o).fract(); if k < 0.55 { (sine(k * 5.45) * 0.5 + 0.5) * (k * 12.0).min(1.0) } else { 0.0 } });
            self.notes.retain(|n| n.at < n.len * 1.02 + 0.02);
            for f in block.chunks_exact_mut(2) {
                self.gain += (self.music - self.gain) * dt * 3.0;
                let (mut l, mut r, mut wetness) = (0.0f32, 0.0f32, 0.0f32);
                for n in &mut self.notes {
                    n.at += dt;
                    if n.at < 0.0 { continue }
                    let k = (n.at / n.len).min(1.0);
                    let mut f = n.f0 + (n.f1 - n.f0) * k;
                    if n.wave == Wave::Pad { f *= 1.0 + 0.0022 * sine(n.at * 0.31 + n.pan); }
                    if n.wave == Wave::Voice { f *= 1.0 + 0.45 * sine((k.sqrt() * 0.5).min(0.499)); }
                    n.phase += f * dt;
                    // All overtones fit, so nothing jumps, and the pitch stays exact.
                    if n.phase >= 500.0 { n.phase -= 500.0; }
                    let p = n.phase;
                    let up = (n.at / n.attack).min(1.0);
                    let fall = 1.0 - k;
                    let v = match n.wave {
                        Wave::Mallet => { let e = fall * fall * fall; (sine(p) + 0.35 * sine(p * 3.93) * e * e + 0.12 * sine(p * 9.2) * e * e * e) * e }
                        Wave::Kalimba => { let e = fall * fall; (sine(p) + 0.25 * sine(p * 2.0) * e + 0.10 * sine(p * 5.4) * e * e * e) * e }
                        Wave::Pad => { let e = (fall * 2.2).min(1.0); (sine(p) + 0.6 * sine(p * 1.004 + 0.3) + 0.16 * sine(p * 2.002) + 0.05 * sine(p * 3.0)) * e * e }
                        Wave::Felt => { let e = (-3.6 * k).exp() * (fall * 5.0).min(1.0); (sine(p) + 0.32 * sine(p * 2.0) * e + 0.10 * sine(p * 3.002) * e * e + 0.05 * sine(p * 4.01) * e * e) * e }
                        Wave::Voice => {
                            // From "ee" over "a" to "ow".
                            let open = 2300.0 - 1700.0 * k;
                            (1..=7).map(|h| { let d = (h as f32 * f - open) / 650.0; sine(p * h as f32) * ((-d * d).exp() + 0.35 / h as f32) }).sum::<f32>() * (fall * 3.0).min(1.0)
                        }
                        Wave::Talk => {
                            // Overtones around two places where the mouth rings.
                            let (a, b) = (n.low, n.low * 2.3 + 300.0);
                            (1..=6).map(|h| { let q = h as f32 * f; let (d, e) = ((q - a) / 170.0, (q - b) / 260.0); sine(p * h as f32) * (1.0 / (1.0 + d * d) + 0.32 / (1.0 + e * e)) }).sum::<f32>() * (fall * 3.5).min(1.0)
                        }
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
                    wetness += v * if n.music { if matches!(n.wave, Wave::Bass) { 0.05 } else { 0.55 } } else { 0.22 };
                }
                let x = self.rng.unit() * 2.0 - 1.0;
                if self.near[0] > 0.002 {
                    self.low[2] += (x - self.low[2]) * (0.035 + 0.05 * gust);
                    self.low[3] += (self.low[2] - self.low[3]) * 0.03;
                    self.low[4] += (self.low[2] - self.low[3] - self.low[4]) * 0.12;
                    self.low[5] += (x - self.low[5]) * 0.25;
                    let v = (self.low[4] * 0.16 * gust + (self.low[5] - self.low[2]) * 0.0045 * gust * gust) * self.near[0] * self.sound;
                    let w = (self.low[3] * 0.10 + self.low[4] * 0.05) * wave * wave * self.near[1] * self.sound;
                    l += v * 1.1 + w * 0.7;
                    r += v * 0.8 + w * 1.2;
                }
                if wet > 0.002 {
                    // Many drops together are a soft hiss without its deep part, left and right each for itself.
                    let y = self.rng.unit() * 2.0 - 1.0;
                    self.rain[0] += (x - self.rain[0]) * dull;
                    self.rain[1] += (y - self.rain[1]) * dull;
                    self.rain[2] += ((x + y) * 0.5 - self.rain[2]) * 0.03;
                    let k = 0.034 * wet * self.sound * (0.85 + 0.25 * gust);
                    l += (self.rain[0] - self.rain[2]) * k;
                    r += (self.rain[1] - self.rain[2]) * k;
                }
                if self.near[2] > 0.002 {
                    self.low[6] = (self.low[6] + 4180.0 * dt).fract();
                    self.low[7] = (self.low[7] + 4610.0 * dt).fract();
                    let k = 0.010 * self.near[2] * self.sound;
                    l += sine(self.low[6]) * chirp[0] * k;
                    r += sine(self.low[7]) * chirp[1] * k * 0.8;
                }
                if self.hum > 0.002 {
                    // Under the voices a hall is never silent.
                    self.room[0] += (x - self.room[0]) * 0.055;
                    self.room[1] += (self.room[0] - self.room[1]) * 0.020;
                    let v = (self.room[0] - self.room[1]) * 0.030 * self.hum * self.sound * (0.8 + 0.2 * gust);
                    l += v;
                    r += v * 0.9;
                    wetness += v * 0.5;
                }
                if self.clap > 0.0 || self.claps.iter().any(|c| c[0] > 0.001) {
                    // Hands of many: each hit is a short breath of noise at its own height.
                    let many = (self.clap / 1.6).min(1.0) * 62.0;
                    if self.rng.unit() < many * dt {
                        let k = self.rng.below(5);
                        self.claps[k][0] = self.rng.range(0.35, 1.0);
                    }
                    for (k, c) in self.claps.iter_mut().enumerate() {
                        c[0] *= 1.0 - dt * 95.0;
                        let q = 0.13 + 0.035 * k as f32;
                        c[1] += q * c[2];
                        c[2] += q * (x * c[0] - c[1] - 0.8 * c[2]);
                        let v = c[2] * 0.42 * self.sound;
                        let pan = k as f32 / 2.0 - 1.0;
                        l += v * (1.0 - 0.6 * pan);
                        r += v * (1.0 + 0.6 * pan);
                        wetness += v * 0.35;
                    }
                }
                let mut side = [0.0; 2];
                for c in 0..2 {
                    let mut w = self.combs[c].iter_mut().map(|e| e.comb(wetness)).sum::<f32>() * 0.25;
                    for e in &mut self.passes[c] { w = e.pass(w); }
                    side[c] = w;
                }
                let mix = [l + side[0] * 0.8, r + side[1] * 0.8];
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
        a.set(1.0, 1.0, Air::MeadowNight);
        let mut out = vec![0i16; 32_000 * 2 * 20];
        for (i, c) in out.chunks_mut(3200).enumerate() {
            if i % 8 == 0 { a.cue([Cue::Win, Cue::Gavel, Cue::Hello, Cue::Pop, Cue::Tick(1.0), Cue::Meow, Cue::Bell][i / 8 % 7]); }
            a.fill(c);
        }
        let loud = out.iter().map(|v| v.unsigned_abs()).max().unwrap();
        assert!((4_000..32_000).contains(&loud), "{loud}");
        let mean = out.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / out.len() as f64;
        assert!(mean.sqrt() > 400.0, "{}", mean.sqrt());
    }

    #[test]
    fn rain_is_heard_and_ends() {
        let mut a = Audio::new(32_000);
        a.set(0.0, 1.0, Air::MeadowNight);
        let mut level = |c: Cue| {
            a.cue(c);
            let mut out = vec![0i16; 32_000 * 2 * 8];
            a.fill(&mut out);
            let end = &out[32_000 * 2 * 5..];
            assert!(end.iter().all(|v| v.unsigned_abs() < 16_000));
            (end.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / end.len() as f64).sqrt()
        };
        let (dry, wet, after) = (level(Cue::Weather(0.0, 0.0, 0.0)), level(Cue::Weather(1.0, 0.0, 0.0)), level(Cue::Weather(0.0, 0.0, 0.0)));
        println!("dry {dry:.0} rain {wet:.0} after {after:.0}");
        assert!(wet > dry * 1.6 && after < wet * 0.7, "{dry} {wet} {after}");
    }

    /// The public is heard, but softer than the music; applause is louder than the talk, and all ends with the auction.
    #[test]
    fn the_hall_is_alive_but_soft() {
        let level = |music: f32, cues: &[Cue]| {
            let mut a = Audio::new(32_000);
            a.set(music, 1.0, Air::Workshop);
            let mut out = vec![0i16; 32_000 * 2 * 4];
            for c in cues { a.cue(*c); a.fill(&mut out); }
            let loud = out.iter().map(|v| v.unsigned_abs()).max().unwrap();
            assert!(loud < 32_000, "{loud}");
            (out.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / out.len() as f64).sqrt()
        };
        let on = Cue::Crowd(true);
        let (music, empty) = (level(1.0, &[Cue::Crowd(false); 3]), level(0.0, &[Cue::Crowd(false); 3]));
        let (talk, gasp, claps, after) = (level(0.0, &[on, on]), level(0.0, &[on, Cue::Gasp]), level(0.0, &[on, Cue::Applause]), level(0.0, &[on, Cue::Crowd(false), Cue::Crowd(false)]));
        println!("music {music:.0} empty {empty:.0} talk {talk:.0} gasp {gasp:.0} claps {claps:.0} after {after:.0}");
        assert!(talk > empty * 2.0 && talk < music * 0.9, "{talk} {music}");
        assert!(gasp > talk * 1.1 && claps > talk * 1.5 && after < talk * 0.5, "{gasp} {claps} {after}");
    }
}
