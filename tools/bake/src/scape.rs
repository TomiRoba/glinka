//! Paints the spruce forest around the potter, from the sky between the crowns to
//! the nearest fern, as seen from one place. A million strokes, each lit by the sun.

use glinka_core::glam::{vec2, vec3, Vec2, Vec3};
use glinka_core::nature::*;
use glinka_core::rng::Rng;
use std::f32::consts::{PI, TAU};

pub const W: usize = 4096;
pub const H: usize = 2048;

pub struct Scape {
    /// Colour times cover, and cover.
    pub px: Vec<[f32; 4]>,
    /// How much a place moves in the wind.
    pub sway: Vec<f32>,
    pub water: Vec<f32>,
    pub sky: Vec<Vec3>,
    night: bool,
}

fn hash(x: i32, y: i32) -> f32 {
    Rng::new((x as u32 as u64) << 32 | y as u32 as u64).unit()
}
fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (a, b) = (s(x - x.floor()), s(y - y.floor()));
    (hash(i, j) * (1.0 - a) + hash(i + 1, j) * a) * (1.0 - b) + (hash(i, j + 1) * (1.0 - a) + hash(i + 1, j + 1) * a) * b
}
fn fbm(x: f32, y: f32, n: usize) -> f32 {
    let (mut s, mut k, mut f) = (0.0, 0.5, 1.0);
    for o in 0..n { s += k * noise(x * f + o as f32 * 17.3, y * f - o as f32 * 9.1); k *= 0.5; f *= 2.03; }
    s
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn place(d: Vec3) -> Vec2 {
    let (az, el) = angles(d);
    vec2((az / TAU + 0.5) * W as f32, (0.5 - el / PI) * H as f32)
}
fn ray(x: usize, y: usize) -> (f32, f32) {
    (((x as f32 + 0.5) / W as f32 - 0.5) * TAU, (0.5 - (y as f32 + 0.5) / H as f32) * PI)
}

/// The floor of the forest: even where the potter sits, with humps and hollows around.
fn ground(x: f32, z: f32) -> f32 {
    let d = vec2(x - EYE.x, z - EYE.z).length();
    1.0 * (fbm(x * 0.22 + 40.0, z * 0.22, 3) - 0.45) * smooth(4.0, 8.5, d) - 0.2 * smooth(6.0, 16.0, d) + 1.8 * smooth(20.0, 75.0, d)
}

impl Scape {
    pub fn new(night: bool) -> Scape {
        let c = clouds();
        let sky = (0..W * H).map(|i| {
            let (az, el) = ray(i % W, i / W);
            let d = direction(az, el);
            let (u, v) = cloud_at(d);
            let q = c[(v * CLOUDS[1] as f32) as usize * CLOUDS[0] + (u * CLOUDS[0] as f32) as usize % CLOUDS[0]];
            sky(d, night).lerp(cloud_color(q[1], night), q[0] * 0.9)
        }).collect();
        Scape { px: vec![[0.0; 4]; W * H], sway: vec![0.0; W * H], water: vec![0.0; W * H], sky, night }
    }

    /// Light of the sun or the moon, and of the sky.
    fn lights(&self) -> (Vec3, Vec3) {
        if self.night { (MOON_COLOR * 1.5, vec3(0.085, 0.115, 0.18)) } else { (SUN_COLOR, vec3(0.98, 1.18, 1.34)) }
    }
    fn towards(&self) -> Vec3 {
        if self.night { MOON.normalize() } else { SUN.normalize() }
    }
    /// Damp air between the trees, golden towards the light.
    fn haze(&self, c: Vec3, far: f32, d: Vec3) -> Vec3 {
        let k = 1.0 - (-(far - 4.0).max(0.0) / 58.0).exp();
        c.lerp(self.air(d), k)
    }
    fn air(&self, d: Vec3) -> Vec3 {
        let s = d.dot(self.towards()).max(0.0);
        let up = smooth(-0.1, 0.5, d.y);
        if self.night { vec3(0.022, 0.038, 0.062) + vec3(0.055, 0.075, 0.11) * s.powf(9.0) + vec3(0.012, 0.02, 0.035) * up }
        else { vec3(0.30, 0.40, 0.33) + vec3(1.30, 1.05, 0.56) * s.powf(4.0) + vec3(0.20, 0.25, 0.22) * up }
    }

    fn put(&mut self, x: i32, y: i32, c: Vec3, a: f32, sway: f32) {
        if y < 0 || y >= H as i32 || a <= 0.0 { return }
        let k = y as usize * W + x.rem_euclid(W as i32) as usize;
        let q = &mut self.px[k];
        for i in 0..3 { q[i] = q[i] * (1.0 - a) + c[i] * a; }
        q[3] = q[3] * (1.0 - a) + a;
        self.sway[k] += (sway - self.sway[k]) * a;
        self.water[k] *= 1.0 - a;
    }

    /// A small flat ellipse, for leaves and petals.
    fn leaf(&mut self, p: Vec3, r: f32, flat: f32, turn: f32, c: Vec3, sway: f32) {
        let v = p - EYE;
        let far = v.length();
        let m = place(v / far);
        let s = r / far * W as f32 / TAU;
        let stretch = 1.0 / vec2(v.x, v.z).length().max(0.01) * far;
        let c = self.haze(c, far, v / far);
        let (ca, sa) = (turn.cos(), turn.sin());
        // Very small ones become fainter instead of smaller.
        let (sx, a0) = if s < 0.6 { (0.6, (s / 0.6).powi(2)) } else { (s, 1.0) };
        let b = (sx * stretch).ceil() as i32 + 1;
        for y in (m.y - sx - 1.0) as i32..=(m.y + sx + 1.0) as i32 {
            for x in m.x as i32 - b..=m.x as i32 + b {
                let (dx, dy) = ((x as f32 + 0.5 - m.x) / stretch, y as f32 + 0.5 - m.y);
                let (u, w) = (dx * ca + dy * sa, (dy * ca - dx * sa) / flat);
                let d = (u * u + w * w).sqrt() - sx;
                self.put(x, y, c, (0.5 - d * flat.max(0.5)).clamp(0.0, 1.0) * a0, sway);
            }
        }
    }

    /// A line which becomes thinner, for grass and branches.
    fn blade(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, ca: Vec3, cb: Vec3, sway: f32) {
        let (va, vb) = (a - EYE, b - EYE);
        let (fa, fb) = (va.length(), vb.length());
        let (pa, mut pb) = (place(va / fa), place(vb / fb));
        if (pb.x - pa.x).abs() > W as f32 * 0.5 { pb.x += if pb.x < pa.x { W as f32 } else { -(W as f32) }; }
        let k = W as f32 / TAU;
        let (wa, wb) = (ra / fa * k, rb / fb * k);
        let (ca, cb) = (self.haze(ca, fa, va / fa), self.haze(cb, fb, vb / fb));
        let grow = wa.max(wb).max(0.5) + 1.0;
        let (lo, hi) = (pa.min(pb) - grow, pa.max(pb) + grow);
        let l = pb - pa;
        for y in lo.y as i32..=hi.y as i32 {
            for x in lo.x.floor() as i32..=hi.x as i32 {
                let q = vec2(x as f32 + 0.5, y as f32 + 0.5) - pa;
                let t = (q.dot(l) / l.length_squared().max(1e-6)).clamp(0.0, 1.0);
                let w = wa + (wb - wa) * t;
                let e = (0.5 - ((q - l * t).length() - w.max(0.35))).clamp(0.0, 1.0) * (w / 0.35).min(1.0);
                if e > 0.0 { self.put(x, y, ca.lerp(cb, t), e, sway * t.max(0.25)); }
            }
        }
    }

    pub fn paint(night: bool) -> Scape {
        let mut s = Scape::new(night);
        let (sun, amb) = s.lights();
        let to = s.towards();
        let mut r = Rng::new(12);
        enum Thing { Trunk(Vec3, f32, f32, u64), Bough(Vec3, f32, f32, f32), Grass(Vec3), Herb(Vec3), Fern(Vec3, f32), Stone(Vec3, f32), Mushroom(Vec3, f32), Beams }
        let mut all: Vec<(f32, Thing)> = vec![(24.0, Thing::Beams), (13.0, Thing::Beams), (7.6, Thing::Beams)];
        let at = |az: f32, far: f32| { let mut p = EYE + direction(az, 0.0) * far; p.y = ground(p.x, p.z); p };
        // Old spruces stand on all sides, some an arm's length behind the wheel.
        let giants = [
            (-0.27f32, 5.6f32, 0.40f32), (0.33, 6.2, 0.44), (-0.62, 5.4, 0.46), (0.74, 5.0, 0.42), (0.05, 9.4, 0.42), (-0.43, 8.6, 0.38), (0.52, 9.2, 0.45), (-0.13, 12.0, 0.46), (0.21, 13.4, 0.42),
            (-0.95, 7.0, 0.48), (1.05, 7.4, 0.45), (-0.78, 11.0, 0.44), (0.88, 11.5, 0.46), (-0.31, 15.0, 0.48), (0.40, 16.5, 0.46), (-0.02, 17.5, 0.44), (-1.35, 5.5, 0.45), (1.45, 5.6, 0.44),
            (1.95, 6.5, 0.45), (-1.85, 6.2, 0.46), (2.45, 5.8, 0.44), (-2.35, 6.8, 0.46), (3.05, 6.0, 0.44), (-2.80, 8.5, 0.45),
        ];
        // Foot, thickness, height, where the living boughs begin, distance.
        let mut stems: Vec<(Vec3, f32, f32, f32, f32)> = giants.iter().map(|(az, far, k)| (at(*az, *far), *k, 24.0 + 16.0 * k, r.range(3.0, 4.3), *far)).collect();
        for _ in 0..430 {
            let far = 11.0 + 62.0 * r.unit().powf(0.85);
            let k = r.range(0.14, 0.40);
            stems.push((at(r.range(-PI, PI), far), k, 9.0 + 45.0 * k, r.range(1.5, 5.5), far));
        }
        // Young ones, green down to the moss.
        for i in 0..90 {
            let far = if i < 14 { r.range(5.2, 8.0) } else { r.range(7.0, 30.0) };
            let az = r.range(-PI, PI);
            if far < 8.0 && az.abs() < 0.30 { continue }
            let tall = r.range(1.2, 5.5);
            stems.push((at(az, far), 0.012 * tall, tall, 0.12, far));
        }
        for (i, (p, k, tall, from, far)) in stems.iter().enumerate() {
            all.push((*far, Thing::Trunk(*p, *k, *tall, i as u64)));
            let young = *tall < 6.0;
            let widest = if young { 0.36 * tall } else { 1.6 + 3.6 * k };
            let step = if young { 0.17 } else { 0.42 + 0.004 * far };
            let mut h = *from;
            while h < tall - 0.1 {
                let t = (h - from) / (tall - from);
                // What stands almost overhead is not worth much work.
                if (h - 1.36) / far > 2.6 { break }
                let long = widest * (1.0 - t).powf(0.8) * if young { 1.0 } else { 0.70 + 0.30 * smooth(0.0, 0.12, t) } + 0.12;
                let n = if *far > 26.0 { 4 } else { 6 };
                let first = r.range(0.0, TAU);
                for j in 0..n {
                    let a = first + TAU * j as f32 / n as f32 + r.range(-0.3, 0.3);
                    let o = *p + vec3(a.cos(), 0.0, a.sin()) * k * 0.6 + Vec3::Y * (h + r.range(-0.15, 0.15) * step / 0.4);
                    let m = o + vec3(a.cos(), 0.0, a.sin()) * long * 0.6;
                    let d = vec2(m.x - EYE.x, m.z - EYE.z).length();
                    if d < 3.0 { continue }
                    all.push((d, Thing::Bough(o, a, long * r.range(0.75, 1.1), if young { 0.34 } else { 0.10 - 0.25 * (1.0 - t) + 0.45 * t })));
                }
                h += step * r.range(0.8, 1.2);
            }
        }
        // Ground under everything: needles, moss and the shade at the foot of the trees.
        let feet: Vec<(Vec3, f32)> = stems.iter().filter(|q| q.4 < 20.0).map(|q| (q.0, q.1)).collect();
        for y in H * 9 / 20..H {
            for x in 0..W {
                let (az, el) = ray(x, y);
                let d = direction(az, el);
                let mut t = 1.3;
                let mut hit = None;
                while t < 110.0 {
                    let p = EYE + d * t;
                    let over = p.y - ground(p.x, p.z);
                    if over < 0.002 { hit = Some(p); break }
                    t += (over * 0.6).max(0.004 * t);
                }
                let Some(p) = hit else { continue };
                let c = s.floor(p, t);
                let near = if t < 24.0 { feet.iter().map(|(q, k)| { let l = vec2(q.x - p.x, q.z - p.z).length() / (k * 3.2 + 0.25); smooth(0.25, 1.0, l) }).fold(1.0f32, f32::min) } else { 1.0 };
                let c = s.haze(c * (0.35 + 0.65 * near), t, d);
                s.put(x as i32, y as i32, c, 1.0, 0.0);
            }
        }
        let moss = |p: Vec3| fbm(p.x * 0.55 + 7.0, p.z * 0.55, 3);
        for _ in 0..210_000 {
            let far = 1.25 + 24.0 * r.unit().powf(1.6);
            let p = at(r.range(-PI, PI), far);
            if moss(p) > r.range(0.38, 0.52) { all.push((far, Thing::Grass(p))); }
        }
        for _ in 0..26_000 {
            let far = 1.5 + 13.0 * r.unit().powf(1.3);
            let p = at(r.range(-PI, PI), far);
            if fbm(p.x * 0.8 + 60.0, p.z * 0.8, 3) > 0.47 { all.push((far, Thing::Herb(p))); }
        }
        for _ in 0..520 {
            let far = 4.0 + 20.0 * r.unit().powf(1.2);
            let p = at(r.range(-PI, PI), far);
            if fbm(p.x * 0.35 + 60.0, p.z * 0.35, 2) > 0.36 { all.push((far, Thing::Fern(p, r.range(0.45, 0.95)))); }
        }
        for _ in 0..50 { let far = r.range(5.0, 22.0); all.push((far, Thing::Stone(at(r.range(-PI, PI), far), r.range(0.15, 0.55)))); }
        for _ in 0..46 { let far = r.range(3.2, 9.0); let p = at(r.range(-PI, PI), far); for _ in 0..r.below(4) + 1 { let q = p + vec3(r.range(-0.12, 0.12), 0.0, r.range(-0.12, 0.12)); all.push((far, Thing::Mushroom(q, r.range(0.05, 0.12)))); } }
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (far, thing) in all {
            match thing {
                Thing::Beams => s.beams(far),
                Thing::Trunk(p, k, tall, seed) => s.trunk(p, k, tall, seed),
                Thing::Bough(o, a, long, up) => s.bough(o, a, long, up, &mut r),
                Thing::Grass(p) => {
                    // Cushions of moss, and thin grass farther away.
                    let v = moss(p);
                    let open = shade(p.x * 0.33, p.z * 0.33);
                    let tall = r.range(0.018, 0.045) + if far > 3.4 { 0.16 * r.unit().powi(4) * smooth(3.4, 5.5, far) } else { 0.0 };
                    let lean = vec3(r.range(-0.6, 0.6), 0.0, r.range(-0.6, 0.6)) * tall;
                    let green = vec3(0.050, 0.095, 0.018).lerp(vec3(0.120, 0.150, 0.026), (v * 1.4 - 0.35 + r.range(-0.2, 0.3)).clamp(0.0, 1.0)) * r.range(0.65, 1.25);
                    let toward = (p - EYE).normalize().dot(to).max(0.0);
                    let root = green * (sun * 0.08 + amb * 0.25);
                    let tip = green * (sun * (0.10 + (0.65 + 0.9 * toward * toward) * open) + amb * 0.65);
                    let w = r.range(0.0022, 0.0045) * (1.0 + far * 0.13);
                    s.blade(p, p + Vec3::Y * tall + lean, w, w * 0.3, root, tip, if tall > 0.08 { 0.6 } else { 0.0 });
                }
                Thing::Herb(p) => {
                    // Wood sorrel and bilberry: small leaves in threes.
                    let open = 0.25 + 0.75 * shade(p.x * 0.33, p.z * 0.33);
                    let tall = r.range(0.04, 0.10) * (0.6 + 0.4 * smooth(2.0, 4.0, far));
                    let top = p + vec3(r.range(-0.02, 0.02), tall, r.range(-0.02, 0.02));
                    s.blade(p, top, 0.0016, 0.0012, vec3(0.06, 0.06, 0.03) * amb * 0.4, vec3(0.07, 0.10, 0.03) * amb * 0.8, 0.2);
                    let first = r.range(0.0, TAU);
                    let green = vec3(0.060, 0.135, 0.030).lerp(vec3(0.115, 0.175, 0.040), r.unit());
                    for k in 0..3 {
                        let a = first + TAU * k as f32 / 3.0;
                        s.leaf(top + vec3(a.cos(), 0.0, a.sin()) * 0.013, r.range(0.010, 0.015), r.range(0.45, 0.75), a, green * (sun * open * r.range(0.4, 0.9) + amb * 0.75), 0.2);
                    }
                    if r.chance(0.05) { for k in 0..5 { let a = TAU * k as f32 / 5.0; s.leaf(top + vec3(a.cos() * 0.006, 0.02, a.sin() * 0.006), 0.006, 0.8, a, vec3(0.80, 0.80, 0.80) * (sun * 0.45 * open + amb * 0.7), 0.3); } }
                }
                Thing::Mushroom(p, k) => {
                    let open = 0.3 + 0.7 * shade(p.x * 0.33, p.z * 0.33);
                    let light = sun * 0.55 * open + amb * 0.6;
                    s.blade(p, p + Vec3::Y * k, k * 0.17, k * 0.13, vec3(0.45, 0.40, 0.32) * light * 0.6, vec3(0.62, 0.56, 0.46) * light, 0.0);
                    for i in 0..26 { let t = i as f32 / 25.0; s.leaf(p + Vec3::Y * k * (0.92 + 0.36 * t), k * 0.52 * (1.0 - t * t).sqrt().max(0.1), 0.34, 0.0, vec3(0.30, 0.13, 0.055).lerp(vec3(0.42, 0.21, 0.10), t) * light * (0.45 + 0.75 * t), 0.0); }
                }
                Thing::Fern(p, k) => {
                    let open = 0.25 + 0.75 * shade(p.x * 0.33, p.z * 0.33);
                    let toward = (p - EYE).normalize().dot(to).max(0.0);
                    let n = 9;
                    for i in 0..n {
                        let a = TAU * i as f32 / n as f32 + r.range(-0.25, 0.25);
                        let out = vec3(a.cos(), 0.0, a.sin());
                        let side = vec3(-out.z, 0.0, out.x);
                        let long = k * r.range(0.75, 1.1);
                        let curve = |t: f32| p + (out * (0.85 * t) + Vec3::Y * (1.05 * t - 0.95 * t * t)) * long;
                        let steps = if far < 14.0 { 24 } else { 11 };
                        for j in 1..=steps {
                            let t = j as f32 / steps as f32;
                            let (q, q0) = (curve(t), curve(t - 1.0 / steps as f32));
                            let c = vec3(0.060, 0.135, 0.028) * r.range(0.75, 1.2) * (sun * open * (0.35 + 0.35 * t + 1.1 * toward * toward) + amb * (0.3 + 0.4 * t));
                            s.blade(q0, q, 0.004, 0.003, c * 0.6, c * 0.6, 0.3 + 0.4 * t);
                            let w = 0.19 * long * (t * 3.6).min(1.0) * (1.02 - t).powf(0.8);
                            for e in [-1.0, 1.0] {
                                let tip = q + side * e * w + out * w * 0.35 - Vec3::Y * w * 0.22;
                                s.blade(q, tip, 0.010 * long * (1.0 + far * 0.03), 0.002, c * 0.8, c, 0.4 + 0.4 * t);
                            }
                        }
                    }
                }
                Thing::Stone(p, k) => {
                    // Under moss, which likes the upper side.
                    for _ in 0..2600 {
                        let d = vec3(r.range(-1.0, 1.0), r.range(-0.1, 1.0), r.range(-0.2, 1.0)).normalize_or(Vec3::Y);
                        let q = d * vec3(1.25, 0.66, 1.0) * k * (0.8 + 0.4 * fbm(d.x * 1.7 + p.x, d.y * 1.7 + d.z, 3));
                        let n = fbm(q.x * 9.0 + p.x, q.y * 9.0 + q.z * 5.0, 3);
                        let c = vec3(0.13, 0.125, 0.115).lerp(vec3(0.060, 0.095, 0.020), smooth(0.05, 0.45, d.y + (n - 0.5) * 0.9));
                        let lit = d.dot(to).max(0.0) * shade(p.x * 0.33, p.z * 0.33);
                        s.leaf(p + q, k * 0.075, 0.8, r.range(0.0, PI), c * (0.6 + 0.8 * n) * (sun * lit + amb * (0.35 + 0.4 * d.y.max(0.0))), 0.0);
                    }
                }
            }
        }
        s
    }

    /// Fallen needles, soil and flat moss at a point.
    fn floor(&self, p: Vec3, t: f32) -> Vec3 {
        let (sun, amb) = self.lights();
        let moss = smooth(0.36, 0.50, fbm(p.x * 0.55 + 7.0, p.z * 0.55, 3) + 0.10 * (fbm(p.x * 5.0, p.z * 5.0, 3) - 0.45));
        let n = fbm(p.x * 2.1, p.z * 2.1, 4);
        let mut litter = vec3(0.090, 0.050, 0.026) * (0.6 + 0.9 * n);
        if t < 12.0 {
            // Single needles in all directions.
            let mut k = 0.0f32;
            for o in 0..3 {
                let a = o as f32 * 1.1 + 2.0 * noise(p.x * 5.0 + o as f32 * 9.0, p.z * 5.0);
                let (u, v) = (p.x * a.cos() + p.z * a.sin(), p.z * a.cos() - p.x * a.sin());
                k = k.max(smooth(0.66, 0.9, noise(u * 300.0 + o as f32 * 31.0, v * 42.0)));
            }
            let fade = smooth(12.0, 5.0, t);
            litter = litter * (1.0 - 0.35 * fade) + vec3(0.165, 0.095, 0.045) * k * 0.55 * fade;
        }
        let green = vec3(0.050, 0.088, 0.018) * (0.45 + 1.1 * fbm(p.x * 14.0, p.z * 14.0, 3));
        litter.lerp(green, moss) * (sun * 0.62 * shade(p.x * 0.33, p.z * 0.33) + amb * 0.55)
    }

    /// A drooping bough of a spruce: twigs on both sides, covered with needles.
    fn bough(&mut self, o: Vec3, a: f32, long: f32, up: f32, r: &mut Rng) {
        let (sun, amb) = self.lights();
        let to = self.towards();
        let out = vec3(a.cos(), 0.0, a.sin());
        let side = vec3(-a.sin(), 0.0, a.cos());
        let mid = o + out * long * 0.6;
        let far = (mid - EYE).length();
        let px = W as f32 / TAU / far;
        let axis = |t: f32| o + out * long * 0.95 * t + Vec3::Y * long * (up * t - 0.52 * t * t + 0.24 * t * t * t);
        // Whole boughs hang in the light or in the shade of others.
        let open = 0.06 + 0.94 * smooth(0.45, 0.58, fbm(mid.x * 0.26 + mid.y * 0.09, mid.z * 0.26 + mid.y * 0.17, 3));
        let toward = (mid - EYE).normalize().dot(to).max(0.0);
        let light = sun * open * (0.62 + 1.25 * toward * toward) + amb * 0.50;
        let bark = vec3(0.060, 0.042, 0.030) * (amb * 0.6 + sun * 0.2 * open);
        let seg = if px * long > 60.0 { 9 } else { 4 };
        for i in 0..seg {
            let (t0, t1) = (i as f32 / seg as f32, (i + 1) as f32 / seg as f32);
            self.blade(axis(t0), axis(t1), 0.011 * long * (1.05 - t0), 0.011 * long * (1.05 - t1), bark, bark, 0.3 + 0.5 * t1);
        }
        let old = vec3(0.026, 0.058, 0.026) * r.range(0.8, 1.2);
        let new = vec3(0.070, 0.120, 0.036) * r.range(0.8, 1.2);
        let n = ((long * px * 0.075) as usize).clamp(6, 30);
        let fine = 0.017 * px > 1.6;
        for i in 0..=n {
            let t = 0.10 + 0.90 * i as f32 / n as f32;
            let p = axis(t);
            let sway = 0.45 + 0.5 * t;
            for e in [-1.0f32, 1.0] {
                let l = (long * 0.36 * (1.12 - t) * (t * 4.0).min(1.0) + 0.05) * r.range(0.75, 1.15);
                let d = (out * r.range(0.55, 0.85) + side * e * 0.8 - Vec3::Y * r.range(0.25, 0.75)).normalize();
                let green = old.lerp(new, (0.15 + 0.7 * t * r.unit()).min(1.0));
                if fine {
                    self.sprig(p, d, l, green, new, light, sway, 0, r);
                } else {
                    let end = p + d * l - Vec3::Y * l * 0.15;
                    let c = green * light * r.range(0.55, 1.35);
                    let w = (0.055 * l + 0.012).max(0.35 / px);
                    self.blade(p, end, w, w * 0.35, c * 0.55, c, sway);
                    // Ragged edges.
                    for _ in 0..((l * px * 0.5) as usize).min(14) {
                        let q = p.lerp(end, r.range(0.1, 1.0));
                        let m = (d + vec3(r.range(-0.8, 0.8), r.range(-1.3, 0.1), r.range(-0.8, 0.8))).normalize();
                        let c = green.lerp(new, 0.3 * r.unit()) * light * r.range(0.6, 1.5);
                        self.blade(q, q + m * r.range(0.04, 0.10), 0.010, 0.004, c * 0.8, c, sway);
                    }
                }
            }
        }
    }

    /// A twig with single needles.
    fn sprig(&mut self, p: Vec3, d: Vec3, l: f32, green: Vec3, tip: Vec3, light: Vec3, sway: f32, deep: usize, r: &mut Rng) {
        let px = W as f32 / TAU / (p - EYE).length();
        let way = |t: f32| p + d * l * t - Vec3::Y * l * 0.22 * t * t;
        let side = d.cross(Vec3::Y).normalize_or(Vec3::X);
        if deep == 0 && l > 0.13 {
            let n = (l / 0.075) as usize;
            for i in 1..n {
                let t = i as f32 / n as f32;
                let e = if i % 2 == 0 { 1.0 } else { -1.0 };
                self.sprig(way(t), (d * 0.75 + side * e * 0.62 - Vec3::Y * 0.25).normalize(), l * 0.42 * (1.15 - t), green, tip, light * r.range(0.65, 1.2), sway, 1, r);
            }
        }
        let wood = vec3(0.075, 0.050, 0.030) * light * 0.6;
        self.blade(way(0.0), way(0.5), 0.0026, 0.0022, wood, wood, sway);
        self.blade(way(0.5), way(1.0), 0.0022, 0.0014, wood, wood, sway);
        // Fewer but thicker needles far away.
        let gap = (0.0034f32).max(0.75 / px * 0.5);
        for i in 0..(l / gap) as usize {
            let t = i as f32 * gap / l;
            let q = way(t);
            let a = i as f32 * 2.4;
            let m = (d * 0.72 + side * a.cos() * 0.75 + Vec3::Y * (a.sin() * 0.55 + 0.12)).normalize();
            let c = green.lerp(tip, smooth(0.55, 1.0, t) * 0.8) * light * (0.62 + 0.45 * a.sin().max(-0.6)) * r.range(0.75, 1.3);
            self.blade(q, q + m * r.range(0.013, 0.019), 0.0012f32.max(gap * 0.32), 0.0006, c * 0.75, c, sway);
        }
    }

    /// Light which falls through the crowns into the damp air.
    fn beams(&mut self, far: f32) {
        let (a0, e0) = angles(self.towards());
        let warm = if self.night { vec3(0.13, 0.17, 0.25) } else { vec3(2.3, 1.95, 1.10) };
        for y in 0..H { for x in 0..W {
            let (az, el) = ray(x, y);
            if el < -0.25 { continue }
            let (dx, dy) = (az - a0, el - e0 - 0.35);
            let l = dx.hypot(dy);
            if l > 2.2 { continue }
            let a = dy.atan2(dx);
            let ray = smooth(0.50, 0.72, fbm(a * 9.0 + far, 3.0, 3)) * 0.7 + smooth(0.52, 0.66, fbm(a * 26.0 + far, 8.0, 2)) * 0.3;
            let k = ray * smooth(2.2, 0.5, l) * smooth(0.02, 0.25, l) * smooth(-0.25, 0.0, el) * smooth(0.9, 0.35, el);
            if k > 0.004 { let s = self.sway[y * W + x]; self.put(x as i32, y as i32, warm, k * 0.26, s); }
        } }
    }

    /// A stem with furrowed bark, roots and moss.
    fn trunk(&mut self, foot: Vec3, thick: f32, tall: f32, seed: u64) {
        let (sun, amb) = self.lights();
        let to = self.towards();
        let v = foot - EYE;
        let far = vec2(v.x, v.z).length();
        let az0 = v.x.atan2(-v.z);
        let px = TAU / W as f32;
        let sd = seed as f32 * 13.7;
        let lean = (hash(seed as i32, 5) - 0.5) * 0.07;
        let base = vec3(0.150, 0.098, 0.070).lerp(vec3(0.125, 0.110, 0.094), hash(seed as i32, 9));
        let lo = ((0.5 - ((tall + v.y) / far).atan() / PI) * H as f32) as i32;
        let hi = ((0.5 - ((v.y - 0.45) / far).atan() / PI) * H as f32) as i32;
        let detail = far < 34.0;
        for y in lo.max(0)..=hi.min(H as i32 - 1) {
            let el = ray(0, y as usize).1;
            let h = EYE.y + far * el.tan() - foot.y;
            let up = (h / tall).clamp(0.0, 1.0);
            let bend = lean * h + 0.02 * thick * (h * 0.7 + sd).sin();
            let r0 = thick * (1.0 - 0.72 * up);
            let widest = r0 * (1.0 + 1.5 * (-(h.max(0.0)) / (1.1 * thick)).exp());
            let mid = az0 + (bend / far).atan();
            let half = (widest / far).atan();
            for x in ((mid - half) / px) as i32 - 1..=((mid + half) / px) as i32 + 1 {
                let u = (x as f32 * px - mid) / half;
                if u.abs() > 1.02 { continue }
                // Roots stand out like buttresses.
                let a = u.clamp(-1.0, 1.0).asin();
                let root = (-(h.max(0.0)) / (1.1 * thick)).exp();
                let edge = (widest - r0) * (0.55 + 0.45 * (a * 5.0 + sd).sin()) + r0;
                let k = ((edge / widest - u.abs()) * half / px + 0.5).clamp(0.0, 1.0);
                // Where the ground hides it, lower in front than at the sides.
                let k = k * smooth(-0.03, 0.03, h + widest / far * EYE.y * (1.0 - u * u).max(0.0).sqrt() + 0.10 * (noise(x as f32 * 0.21, 3.0) - 0.3));
                if k <= 0.0 { continue }
                let (mut tone, mut slope) = (0.9, 0.0);
                let mut moss = 0.0;
                if detail {
                    // Round scales which overlap and peel off.
                    let q = a * thick;
                    let f = |d: f32| {
                        let (x, y) = (q * 26.0 + d + 1.3 * noise(q * 8.0 + sd, h * 6.0), h * 10.0 + 1.6 * noise(q * 9.0, h * 7.0 + sd));
                        let (i, j) = (x.floor(), y.floor());
                        let mut e = (9.0f32, 9.0f32);
                        for m in -1..=1 { for n in -1..=1 {
                            let (u, v) = (i as i32 + m, j as i32 + n);
                            let l = vec2(u as f32 + hash(u + seed as i32 * 7, v) - x, v as f32 + hash(v, u + 91) - y).length();
                            if l < e.0 { e = (l, e.0) } else if l < e.1 { e.1 = l }
                        } }
                        smooth(0.02, 0.30, e.1 - e.0) * (0.7 + 0.3 * (y - j))
                    };
                    let g = f(0.0);
                    let n = 1.0 - g;
                    tone = (0.50 + 0.52 * g) * (0.62 + 0.8 * fbm(q * 40.0 + sd, h * 30.0, 3)) * (0.75 + 0.5 * fbm(q * 2.0 + sd, h * 1.5, 2));
                    slope = (g - f(0.25)) * 0.55;
                    moss = smooth(0.56, 0.72, fbm(a * 1.6 + sd, h * 0.9, 4) + 0.24 * (-h.max(0.0) * 1.3).exp() + 0.12 * root) * (1.0 - n * 0.5);
                }
                // The surface looks towards the eye in its middle.
                let (ca, sa) = (mid.cos(), mid.sin());
                let n2 = vec2((a + slope).sin(), (a + slope).cos());
                let n = vec3(ca * n2.x - sa * n2.y, 0.0, sa * n2.x + ca * n2.y);
                let spots = shade(h * 0.45 + sd, a * 0.8 + h * 0.3);
                let lit = (n.dot(to) + 0.08).max(0.0) * (0.25 + 0.85 * spots);
                let rim = smooth(0.80, 1.0, u.abs()) * (direction(mid, 0.0).dot(to)).max(0.0) * f32::from(u8::from(u * (angles(to).0 - mid).sin() > 0.0));
                let c = base.lerp(vec3(0.055, 0.105, 0.018), moss) * tone;
                let c = c * (sun * (lit + rim * 1.3) + amb * (0.40 + 0.25 * n2.y));
                let c = self.haze(c, far, direction(mid, el));
                self.put(x + W as i32 / 2, y, c, k, 0.10 * up);
            }
        }
        if !detail || thick < 0.1 { return }
        // Dead twigs on the bare part of the stem.
        let mut r = Rng::new(4000 + seed);
        for _ in 0..34 {
            let h = r.range(1.0, 5.5);
            let a = r.range(0.0, TAU);
            let mut p = foot + Vec3::Y * h + vec3(a.cos(), 0.0, a.sin()) * thick * 0.85;
            let mut d = vec3(a.cos(), r.range(-0.35, 0.05), a.sin()).normalize();
            let mut w = r.range(0.006, 0.014);
            for _ in 0..r.below(6) + 2 {
                let q = p + d * r.range(0.08, 0.20);
                if vec2(q.x - EYE.x, q.z - EYE.z).length() < 3.0 { break }
                let c = vec3(0.12, 0.105, 0.09) * (amb * 0.45 + sun * 0.25 * r.unit());
                self.blade(p, q, w, w * 0.8, c, c, 0.12);
                p = q;
                w *= 0.8;
                d = (d + vec3(r.range(-0.35, 0.35), r.range(-0.35, 0.15), r.range(-0.35, 0.35))).normalize();
            }
        }
    }

    /// Brightness in a direction, for the light below the trees.
    pub fn look(&self, d: Vec3) -> Vec3 {
        let m = place(d);
        let k = (m.y as usize).min(H - 1) * W + (m.x as usize).min(W - 1);
        let q = self.px[k];
        vec3(q[0], q[1], q[2]) + self.sky[k] * (1.0 - q[3])
    }

    /// The part the player sees: colours and, as red, green and blue, cover, wind and water.
    pub fn crop(&self, w: usize, h: usize) -> (Vec<Vec3>, Vec<Vec3>) {
        let mut a = Vec::new();
        let mut b = Vec::new();
        let sub = 3;
        for y in 0..h { for x in 0..w {
            let mut sum = [0.0f32; 4];
            let (mut sway, mut water) = (0.0, 0.0);
            for s in 0..sub * sub {
                let u = (x as f32 + ((s % sub) as f32 + 0.5) / sub as f32) / w as f32;
                let v = (y as f32 + ((s / sub) as f32 + 0.5) / sub as f32) / h as f32;
                let (az, el) = ((u * 2.0 - 1.0) * WIDE, HIGH + (LOW - HIGH) * v);
                let k = (((0.5 - el / PI) * H as f32) as usize).min(H - 1) * W + (((az / TAU + 0.5) * W as f32) as usize).min(W - 1);
                for i in 0..4 { sum[i] += self.px[k][i] / (sub * sub) as f32; }
                sway += self.sway[k] / (sub * sub) as f32;
                water += self.water[k] / (sub * sub) as f32;
            }
            a.push(if sum[3] > 0.004 { vec3(sum[0], sum[1], sum[2]) / sum[3] } else { vec3(-1.0, 0.0, 0.0) });
            b.push(vec3(sum[3], sway, water));
        } }
        // Colours reach a little over their edge, or a pale line would show.
        for _ in 0..6 {
            let old = a.clone();
            for y in 0..h { for x in 0..w {
                if old[y * w + x].x >= 0.0 { continue }
                let mut sum = (Vec3::ZERO, 0.0);
                for (dx, dy) in [(0isize, 1isize), (1, 0), (-1, 0), (0, -1)] {
                    let (i, j) = (x as isize + dx, y as isize + dy);
                    if i < 0 || j < 0 || i >= w as isize || j >= h as isize { continue }
                    let q = old[j as usize * w + i as usize];
                    if q.x >= 0.0 { sum = (sum.0 + q, sum.1 + 1.0); }
                }
                if sum.1 > 0.0 { a[y * w + x] = sum.0 / sum.1; }
            } }
        }
        for c in &mut a { if c.x < 0.0 { *c = Vec3::splat(if self.night { 0.05 } else { 0.8 }); } }
        (a, b)
    }
}

/// Spots of light under a tree, 0 to 1.
pub fn shade(x: f32, y: f32) -> f32 {
    smooth(0.40, 0.56, fbm(x, y, 4))
}
