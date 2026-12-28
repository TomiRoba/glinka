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
