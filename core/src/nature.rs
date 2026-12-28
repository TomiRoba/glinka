//! The sky over the meadow. The painter in `tools/bake` and the game share it.

use crate::rng::Rng;
use glam::{vec3, Vec3};
use std::f32::consts::{PI, TAU};

/// Towards the low sun, and its strength out here.
pub const SUN: Vec3 = Vec3::new(-0.78, 0.44, -0.50);
pub const SUN_COLOR: Vec3 = Vec3::new(3.9, 3.05, 2.05);
pub const MOON: Vec3 = Vec3::new(0.10, 0.235, -0.965);
pub const MOON_COLOR: Vec3 = Vec3::new(0.16, 0.20, 0.30);
/// From where the landscape was painted.
pub const EYE: Vec3 = Vec3::new(0.0, 1.36, 1.9);
/// What the picture shows: half of its width, its lower and its upper edge, in radians.
pub const WIDE: f32 = 1.12;
pub const LOW: f32 = -0.80;
pub const HIGH: f32 = 0.72;

/// Azimuth from straight ahead and height over the horizon.
pub fn angles(d: Vec3) -> (f32, f32) {
    (d.x.atan2(-d.z), d.y.clamp(-1.0, 1.0).asin())
}
pub fn direction(az: f32, el: f32) -> Vec3 {
    vec3(az.sin() * el.cos(), el.sin(), -az.cos() * el.cos())
}

/// Clear sky.
pub fn sky(d: Vec3, night: bool) -> Vec3 {
    let h = d.y.max(0.0);
    if night {
        let up = vec3(0.055, 0.085, 0.17).lerp(vec3(0.016, 0.026, 0.062), (h * 1.7).min(1.0).powf(0.6));
        let m = d.dot(MOON.normalize()).max(0.0);
        return up + vec3(0.10, 0.12, 0.17) * m.powf(24.0) + vec3(0.10, 0.11, 0.13) * m.powf(300.0);
    }
    let up = vec3(1.42, 1.34, 1.16).lerp(vec3(0.33, 0.62, 1.02), (h * 1.55).min(1.0).powf(0.55));
    let s = d.dot(SUN.normalize()).max(0.0);
    up + vec3(0.95, 0.62, 0.30) * s.powf(6.0) + vec3(1.6, 1.2, 0.8) * s.powf(48.0)
}

pub const CLOUDS: [usize; 2] = [512, 256];

/// Thickness and light of the clouds. Goes around half of the sky, up to 60 degrees.
pub fn clouds() -> Vec<[f32; 2]> {
    let [w, h] = CLOUDS;
    let mut r = Rng::new(77);
    let octaves: Vec<(usize, usize, Vec<f32>)> = (0..6).map(|o| { let (a, b) = (5 << o, 7 << o); (a, b, (0..a * b).map(|_| r.unit()).collect()) }).collect();
    let field = |u: f32, v: f32| {
        let mut sum = 0.0;
        let mut k = 0.5;
        for (a, b, g) in &octaves {
            let (x, y) = (u.rem_euclid(1.0) * *a as f32, v.clamp(0.0, 0.999) * (*b - 1) as f32);
            let (i, j) = (x as usize, y as usize);
            let s = |t: f32| t * t * (3.0 - 2.0 * t);
            let (p, q) = (s(x.fract()), s(y.fract()));
            let at = |i: usize, j: usize| g[j.min(*b - 1) * *a + i % *a];
            sum += k * ((at(i, j) * (1.0 - p) + at(i + 1, j) * p) * (1.0 - q) + (at(i, j + 1) * (1.0 - p) + at(i + 1, j + 1) * p) * q);
            k *= 0.52;
        }
        sum
    };
    let thick = |u: f32, v: f32| {
        // Flat and close together near the horizon, larger above.
        let q = v.powf(0.62);
        let f = field(u, q);
        ((f - 0.525) / 0.17).clamp(0.0, 1.0) * ((v - 0.03) / 0.10).clamp(0.0, 1.0)
    };
    (0..w * h).map(|i| {
        let (u, v) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
        let t = thick(u, v);
        let t = t * t * (3.0 - 2.0 * t);
        // The sun stands to the left and above.
        let shade = (0..4).map(|k| thick(u - 0.007 * (k + 1) as f32, v + 0.010 * (k + 1) as f32)).sum::<f32>() * 0.25;
        [t, 1.0 - 0.62 * shade]
    }).collect()
}

pub fn cloud_color(light: f32, night: bool) -> Vec3 {
    if night { vec3(0.05, 0.065, 0.10).lerp(vec3(0.13, 0.15, 0.20), light) } else { vec3(0.95, 0.95, 1.05).lerp(vec3(2.35, 2.12, 1.82), light) }
}

/// Place in the picture of the clouds.
pub fn cloud_at(d: Vec3) -> (f32, f32) {
    let (az, el) = angles(d);
    ((az / PI).rem_euclid(1.0), (el / (TAU / 6.0)).clamp(0.0, 0.999))
}

/// What the time of the year and the hour bring, each from 0 to 1.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Weather {
    pub rain: f32,
    /// Snow in the air, and snow which lies.
    pub snow: f32,
    pub cover: f32,
    /// Leaves turn and fall.
    pub gold: f32,
    /// Blossoms in the wind.
    pub petals: f32,
    /// Warm nights with fireflies, and days with butterflies.
    pub warm: f32,
}

/// Spring 0, summer 1, autumn 2, winter 3, from the seconds since 1970.
pub fn season(now: u64) -> u8 {
    // Day of the year, near enough: the length of a year is exact over centuries.
    let day = (now as f64 / 86_400.0).rem_euclid(365.2425);
    // The first of January was day 0; the seasons begin with March, June, September and December.
    match day { d if d < 59.0 => 3, d if d < 151.0 => 0, d if d < 243.0 => 1, d if d < 334.0 => 2, _ => 3 }
}

/// The weather changes every few minutes, and is the same for everybody.
pub fn weather(season: u8, now: u64) -> Weather {
    let mut r = Rng::new(now / 420 * 31 + u64::from(season));
    let (k, much) = (r.unit(), r.range(0.55, 1.0));
    let w = Weather::default();
    match season {
        0 => if k < 0.28 { Weather { rain: much, ..w } } else { Weather { petals: much, warm: 0.7, ..w } },
        1 => if k < 0.22 { Weather { rain: much, ..w } } else { Weather { warm: 1.0, ..w } },
        2 => Weather { rain: if k < 0.34 { much } else { 0.0 }, gold: 1.0, ..w },
        _ => Weather { snow: if k < 0.75 { much } else { 0.0 }, cover: 1.0, ..w },
    }
}

impl Weather {
    /// Goes on slowly to another one.
    pub fn follow(&mut self, to: Weather, k: f32) {
        for (a, b) in [(&mut self.rain, to.rain), (&mut self.snow, to.snow), (&mut self.cover, to.cover), (&mut self.gold, to.gold), (&mut self.petals, to.petals), (&mut self.warm, to.warm)] { *a += (b - *a) * k; }
    }
    /// How much the sky is covered.
    pub fn grey(&self) -> f32 {
        self.rain.max(self.snow * 0.6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_calendar_knows_the_seasons() {
        // Noon of 15 January, April, July, October and 28 December 2026.
        for (t, s) in [(1_768_478_400u64, 3), (1_776_254_400, 0), (1_784_116_800, 1), (1_792_065_600, 2), (1_798_459_200, 3)] { assert_eq!(season(t), s, "{t}"); }
        for s in 0..4 {
            let many: Vec<Weather> = (0..400).map(|i| weather(s, i * 420)).collect();
            assert!(many.iter().any(|w| w.grey() > 0.0) && many.iter().any(|w| w.grey() == 0.0));
            assert!(many.iter().all(|w| (w.cover > 0.0) == (s == 3) && (w.gold > 0.0) == (s == 2) && w.rain * w.snow == 0.0));
        }
    }
}
