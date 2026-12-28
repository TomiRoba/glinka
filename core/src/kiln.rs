//! What a kiln and a cat do to a vase: cracks which are mended with gold, and the print of a paw.

use crate::rng::Rng;
use crate::vase::Vase;
use std::f32::consts::TAU;

/// A jagged line over the wall: places around and up, and one bit for each piece filled with gold.
#[derive(Clone, PartialEq, Debug)]
pub struct Crack { pub points: Vec<[f32; 2]>, pub gold: u32 }

pub const LONGEST: usize = 24;

impl Crack {
    pub fn pieces(&self) -> usize {
        self.points.len().saturating_sub(1)
    }
    pub fn has(&self, i: usize) -> bool {
        self.gold >> i & 1 == 1
    }
}

/// Metres around the vase at a height.
fn round(v: &Vase, h: f32) -> f32 {
    TAU * v.wide(h.clamp(0.0, 1.0)).max(0.01)
}

/// Breaks a vase from the rim down, with two branches. `front` is the side which faces the player.
pub fn split(v: &Vase, front: f32, rng: &mut Rng) -> Vec<Crack> {
    let walk = |from: [f32; 2], dir: f32, n: usize, rng: &mut Rng| {
        let mut p = vec![from];
        for i in 0..n {
            let [u, h] = *p.last().unwrap();
            // Sideways in turns, so that it looks broken and not drawn.
            let side = dir + if i % 2 == 0 { 1.0 } else { -1.0 } * rng.range(0.25, 1.0);
            let next = h - rng.range(0.020, 0.036) / v.height;
            if next < 0.06 { break }
            p.push([u + side * rng.range(0.012, 0.026) / round(v, next), next]);
        }
        p
    };
    let main = walk([front, 1.0], rng.range(-0.25, 0.25), 15, rng);
    let mut out = Vec::new();
    for (k, dir) in [(3usize, -1.1f32), (7, 1.1)] {
        let k = k.min(main.len() - 1);
        out.push(walk(main[k], dir, 7, rng));
    }
    out.insert(0, main);
    out.into_iter().filter(|p| p.len() > 1).map(|points| Crack { points, gold: 0 }).collect()
}

/// The part which is mended, 0 to 1.
pub fn mended(c: &[Crack]) -> f32 {
    let all: usize = c.iter().map(Crack::pieces).sum();
    if all == 0 { return 1.0 }
    c.iter().map(|c| (0..c.pieces()).filter(|i| c.has(*i)).count()).sum::<usize>() as f32 / all as f32
}

/// The next piece without gold.
pub fn open(c: &[Crack]) -> Option<(usize, usize)> {
    c.iter().enumerate().find_map(|(k, c)| (0..c.pieces()).find(|i| !c.has(*i)).map(|i| (k, i)))
}

/// Pours gold into every piece near a place. Returns how many there were.
pub fn pour(v: &mut Vase, at: [f32; 2], reach: f32) -> usize {
    let (tall, wide) = (v.height, round(v, at[1]));
    let mut n = 0;
    for c in &mut v.cracks {
        for i in 0..c.pieces() {
            if c.has(i) { continue }
            let m = [0, 1].map(|k| (c.points[i][k] + c.points[i + 1][k]) * 0.5);
            let du = m[0] - at[0];
            if ((du - du.round()) * wide).hypot((m[1] - at[1]) * tall) < reach { c.gold |= 1 << i; n += 1; }
        }
    }
    n
}

/// How deep a paw goes into the clay, 0 to 1; places in units of its size.
pub fn paw(x: f32, y: f32) -> f32 {
    let pad = |mx: f32, my: f32, a: f32, b: f32| { let d = 1.0 - ((x - mx) / a).powi(2) - ((y - my) / b).powi(2); (d * 1.6).clamp(0.0, 1.0) };
    let ball = pad(0.0, -0.34, 0.56, 0.42).max(pad(-0.30, -0.52, 0.26, 0.24)).max(pad(0.30, -0.52, 0.26, 0.24));
    [(-0.68, 0.18), (-0.25, 0.56), (0.25, 0.56), (0.68, 0.18)].into_iter().fold(ball, |k, (a, b)| k.max(pad(a, b, 0.20, 0.27)))
}

/// Half the width of a print in metres.
pub const PAW: f32 = 0.048;

/// A height with room for a paw: wide, and with nothing on it.
pub fn room(v: &Vase) -> f32 {
    let free = |h: f32| {
        let near = |at: f32, w: f32| if (at - h).abs() < w { 0.06 } else { 0.0 };
        v.wide(h) - if v.parts[1] > 0 { near(v.band_at, 0.16) } else { 0.0 } - v.carve.iter().map(|c| near(c.at, c.width * 0.5 + 0.08)).sum::<f32>()
    };
    (0..=8).map(|i| 0.28 + 0.055 * i as f32).max_by(|a, b| free(*a).total_cmp(&free(*b))).unwrap_or(0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_crack_can_be_mended() {
        let mut rng = Rng::new(3);
        for i in 0..200 {
            let mut v = Vase::lump();
            v.form(i % 16);
            v.cracks = split(&v, 0.95, &mut rng);
            assert!(v.cracks.len() >= 2 && v.cracks.iter().all(|c| c.points.len() <= LONGEST && c.points.iter().all(|p| (0.0..=1.0).contains(&p[1]))));
            assert_eq!(mended(&v.cracks), 0.0);
            let mut last = 0.0;
            while let Some((k, i)) = open(&v.cracks) {
                let p = v.cracks[k].points[i];
                // A finger counts laps in its own way.
                assert!(pour(&mut v, [p[0] - 1.0, p[1]], 0.05) > 0);
                assert!(mended(&v.cracks) > last);
                last = mended(&v.cracks);
            }
            assert_eq!(last, 1.0);
        }
    }
}
