//! Computes the light of the workshop: `cargo run --profile try -p bake -- <folder> [samples]`,
//! then `python tools/pack_light.py <folder>` puts the pictures into the game.
//!
//! It paints the landscape for day and night, and for both places to work at it
//! writes a light map and what a glazed vase and the floor see around them.

mod faces;
mod scape;

use glinka_core::glam::{vec3, Vec3};
use glinka_core::rng::Rng;
use glinka_core::room::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

struct Tri { a: Vec3, e1: Vec3, e2: Vec3, patch: u32, uv: [(f32, f32); 3] }
struct Node { lo: Vec3, hi: Vec3, first: u32, count: u32 }
struct Hit { t: f32, patch: usize, u: f32, v: f32 }

struct World<'a> { scape: &'a scape::Scape, sky: Vec<Vec3>, place: Place, sun: (Vec3, Vec3), room: Room, tris: Vec<Tri>, nodes: Vec<Node>, aimed: Vec<(usize, f32)> }

fn split(tris: &mut Vec<Option<Tri>>, order: &mut [usize], start: usize, nodes: &mut Vec<Node>) -> usize {
    let mut lo = Vec3::splat(1e9);
    let mut hi = -lo;
    let mid = |t: &Tri| t.a + (t.e1 + t.e2) / 3.0;
    let (mut clo, mut chi) = (lo, hi);
    for &i in order.iter() {
        let t = tris[i].as_ref().unwrap();
        for p in [t.a, t.a + t.e1, t.a + t.e2] { lo = lo.min(p); hi = hi.max(p); }
        clo = clo.min(mid(t)); chi = chi.max(mid(t));
    }
    let id = nodes.len();
    nodes.push(Node { lo: lo - 1e-4, hi: hi + 1e-4, first: start as u32, count: order.len() as u32 });
    if order.len() > 4 {
        let s = chi - clo;
        let ax = if s.x > s.y && s.x > s.z { 0 } else if s.y > s.z { 1 } else { 2 };
        let m = order.len() / 2;
        order.sort_by(|&a, &b| mid(tris[a].as_ref().unwrap())[ax].total_cmp(&mid(tris[b].as_ref().unwrap())[ax]));
        let (l, r) = order.split_at_mut(m);
        split(tris, l, start, nodes);
        let right = split(tris, r, start + m, nodes);
        nodes[id].count = 0;
        nodes[id].first = right as u32;
    }
    id
}

/// The surroundings for scattered light, without details which would only be noise.
const ROUGH: [usize; 2] = [128, 64];

impl World<'_> {
    fn new(place: Place, night: bool, scape: &scape::Scape) -> World<'_> {
        let room = Room::new(place);
        let sky = (0..ROUGH[0] * ROUGH[1]).map(|i| {
            let (x, y) = (i % ROUGH[0], i / ROUGH[0]);
            let k = 8;
            (0..k * k).map(|s| {
                let (u, v) = ((x as f32 + (s % k) as f32 / k as f32) / ROUGH[0] as f32, (y as f32 + ((s / k) as f32 + 0.5) / k as f32) / ROUGH[1] as f32);
                scape.look(glinka_core::nature::direction((u - 0.5) * std::f32::consts::TAU, (0.5 - v) * std::f32::consts::PI)).min(Vec3::splat(3.0))
            }).sum::<Vec3>() / (k * k) as f32
        }).collect();
        let sun = match (place, night) { (_, true) => (glinka_core::nature::MOON, glinka_core::nature::MOON_COLOR), (Place::Meadow, _) => (glinka_core::nature::SUN, glinka_core::nature::SUN_COLOR), _ => (SUN, SUN_COLOR) };
        let mut tris = Vec::new();
        let mut aimed = Vec::new();
        for (k, p) in room.patches.iter().enumerate() {
            let w = p.nu + 1;
            let mut area = 0.0;
            for j in 0..p.nv { for i in 0..p.nu {
                let q = |x: usize, y: usize| (p.p[(j + y) * w + i + x], ((i + x) as f32 / p.nu as f32, (j + y) as f32 / p.nv as f32));
                for c in [[q(0, 0), q(1, 0), q(1, 1)], [q(0, 0), q(1, 1), q(0, 1)]] {
                    let (e1, e2) = (c[1].0 - c[0].0, c[2].0 - c[0].0);
                    area += e1.cross(e2).length() * 0.5;
                    tris.push(Some(Tri { a: c[0].0, e1, e2, patch: k as u32, uv: [c[0].1, c[1].1, c[2].1] }));
                }
            } }
            if p.mat.aimed() { aimed.push((k, area)); }
        }
        let mut order: Vec<usize> = (0..tris.len()).collect();
        let mut nodes = Vec::new();
        split(&mut tris, &mut order, 0, &mut nodes);
        let tris = order.iter().map(|&i| tris[i].take().unwrap()).collect();
        World { scape, sky, place, sun, room, tris, nodes, aimed }
    }

    fn around(&self, d: Vec3) -> Vec3 {
        let (az, el) = glinka_core::nature::angles(d);
        let (x, y) = (((az / std::f32::consts::TAU + 0.5) * ROUGH[0] as f32) as usize, ((0.5 - el / std::f32::consts::PI) * ROUGH[1] as f32) as usize);
        self.sky[y.min(ROUGH[1] - 1) * ROUGH[0] + x.min(ROUGH[0] - 1)]
    }

    /// How much sun gets through the boughs overhead.
    fn leaves(&self, p: Vec3) -> f32 {
        if self.place != Place::Meadow { return 1.0 }
        let d = self.sun.0.normalize();
        let q = p - d * (p.y / d.y);
        let n = scape::shade(q.x * 1.5 + 3.0, q.z * 1.5);
        0.22 + 0.78 * n
    }

    /// Whether the sun reaches a point.
    fn lit(&self, p: Vec3, d: Vec3) -> bool {
        self.cast(p, d, 1e9).is_none_or(|h| self.room.patches[h.patch].mat == Mat::Window)
    }

    fn cast(&self, o: Vec3, d: Vec3, far: f32) -> Option<Hit> {
        let inv = d.recip();
        let mut best = Hit { t: far, patch: usize::MAX, u: 0.0, v: 0.0 };
        let mut stack = [0u32; 48];
        let mut n = 1;
        while n > 0 {
            n -= 1;
            let id = stack[n] as usize;
            let b = &self.nodes[id];
            let (t0, t1) = ((b.lo - o) * inv, (b.hi - o) * inv);
            let (a, z) = (t0.min(t1).max_element().max(0.0), t0.max(t1).min_element().min(best.t));
            if a > z { continue }
            if b.count == 0 {
                stack[n] = b.first; stack[n + 1] = id as u32 + 1; n += 2;
                continue;
            }
            for t in &self.tris[b.first as usize..(b.first + b.count) as usize] {
                let p = d.cross(t.e2);
                let det = t.e1.dot(p);
                if det.abs() < 1e-10 { continue }
                let f = 1.0 / det;
                let s = o - t.a;
                let u = s.dot(p) * f;
                if !(-1e-5..=1.00001).contains(&u) { continue }
                let q = s.cross(t.e1);
                let v = d.dot(q) * f;
                if v < -1e-5 || u + v > 1.00001 { continue }
                let r = t.e2.dot(q) * f;
                if r > 1e-4 && r < best.t {
                    let w = 1.0 - u - v;
                    best = Hit { t: r, patch: t.patch as usize, u: t.uv[0].0 * w + t.uv[1].0 * u + t.uv[2].0 * v, v: t.uv[0].1 * w + t.uv[1].1 * u + t.uv[2].1 * v };
                }
            }
        }
        (best.patch != usize::MAX).then_some(best)
    }

    /// Light of the sun and the small sources which reaches a point.
    fn direct(&self, p: Vec3, n: Vec3, l: Light, rng: &mut Rng, sun: bool) -> Vec3 {
        let mut sum = Vec3::ZERO;
        if sun {
            let d = (self.sun.0.normalize() + sphere(rng) * 0.012).normalize();
            let c = n.dot(d);
            if c > 0.0 && self.lit(p, d) { sum += self.sun.1 * c * self.leaves(p); }
        }
        {
            // One of the lamps, more likely a near one.
            let mut total = 0.0;
            let mut pick = None;
            for &(k, area) in &self.aimed {
                let q = &self.room.patches[k];
                let e = q.mat.emission(l);
                if e == Vec3::ZERO { continue }
                let w = 1.0 / (q.p[q.p.len() / 2].distance_squared(p) + 0.05);
                total += w;
                if rng.unit() * total < w { pick = Some((k, area, e, w)); }
            }
            if let Some((k, area, e, w)) = pick {
                let q = &self.room.patches[k];
                let (s, m, _) = q.at(rng.unit(), rng.unit());
                let d = s - p;
                let r = d.length();
                let d = d / r;
                let (c, o) = (n.dot(d), -m.dot(d));
                if c > 0.0 && o > 0.0 && self.cast(p, d, r - 0.004).is_none() {
                    sum += e * (c * o * area / (r * r).max(0.004) * total / w / std::f32::consts::PI).min(6.0);
                }
            }
        }
        sum
    }

    /// Light arriving at a point, as brightness of a white surface.
    fn gather(&self, mut p: Vec3, mut n: Vec3, l: Light, rng: &mut Rng) -> Vec3 {
        let mut sum = Vec3::ZERO;
        let mut k = Vec3::ONE;
        for bounce in 0..6 {
            sum += k * self.direct(p, n, l, rng, bounce > 0);
            let d = (n + sphere(rng)).normalize_or(n);
            let Some(h) = self.cast(p, d, 1e9) else { sum += k * self.around(d); break };
            let q = &self.room.patches[h.patch];
            let (s, m, _) = q.at(h.u, h.v);
            let m = if m.dot(d) > 0.0 { -m } else { m };
            if !q.mat.aimed() { sum += k * q.mat.emission(l); }
            k *= q.mat.albedo();
            if bounce > 1 {
                let keep = k.max_element().min(0.95);
                if rng.unit() > keep { break }
                k /= keep;
            }
            p = s + m * 0.002;
            n = m;
        }
        sum
    }
}

fn sphere(r: &mut Rng) -> Vec3 {
    let z = r.range(-1.0, 1.0);
    let a = r.range(0.0, std::f32::consts::TAU);
    let s = (1.0 - z * z).sqrt();
    vec3(s * a.cos(), s * a.sin(), z)
}

fn parallel<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let out = Mutex::new((0..n).map(|_| None).collect::<Vec<Option<T>>>());
    // Leaves some of the computer to its user.
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().saturating_sub(4).max(1));
    std::thread::scope(|s| for _ in 0..threads {
        s.spawn(|| loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= n { break }
            let r = f(i);
            out.lock().unwrap()[i] = Some(r);
        });
    });
    out.into_inner().unwrap().into_iter().flatten().collect()
}

fn save(path: &str, w: usize, h: usize, px: &[Vec3]) {
    let mut rng = Rng::new(5);
    let data: Vec<u8> = px.iter().flat_map(|c| {
        let d = rng.unit();
        c.to_array().map(|v| ((v / RANGE).clamp(0.0, 1.0).sqrt() * 255.0 + d) as u8)
    }).collect();
    let mut e = png::Encoder::new(std::fs::File::create(path).unwrap(), w as u32, h as u32);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&data).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (dir, samples) = (args.first().map_or("build/light", |s| s), args.get(1).and_then(|s| s.parse::<usize>().ok()).unwrap_or(64));
    std::fs::create_dir_all(dir).unwrap();
    if args.iter().any(|a| a == "guests") { return faces::paint_guests(dir, samples.clamp(1, 5)) }
    if args.iter().any(|a| a == "faces") { return faces::paint(dir, samples.clamp(1, 5), None) }
    if args.iter().any(|a| a == "scape") {
        for (night, name) in [(false, "day"), (true, "night")] {
            if args.iter().any(|a| a == if night { "day" } else { "night" }) { continue }
            let start = std::time::Instant::now();
            let s = scape::Scape::paint(night);
            // As the game would show it.
            let (w, h) = (1280, 868);
            let (a, m) = s.crop(w, h);
            let e = if night { 1.05 } else { 0.62 };
            let px: Vec<u8> = (0..w * h).flat_map(|i| {
                let (u, v) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
                let d = glinka_core::nature::direction((u * 2.0 - 1.0) * glinka_core::nature::WIDE, glinka_core::nature::HIGH + (glinka_core::nature::LOW - glinka_core::nature::HIGH) * v);
                let _ = &a; let _ = &m;
                (s.look(d) * e).to_array().map(|c| (((c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14)).clamp(0.0, 1.0).sqrt() * 255.0) as u8)
            }).collect();
            let mut e = png::Encoder::new(std::fs::File::create(format!("{dir}/look_{name}.png")).unwrap(), w as u32, h as u32);
            e.set_color(png::ColorType::Rgb);
            e.write_header().unwrap().write_image_data(&px).unwrap();
            println!("{name}: {:.0} s", start.elapsed().as_secs_f32());
        }
        return;
    }
    // Any of these words limits the work to a part of it.
    let only = |a: &str, b: &str| { let has = |s: &str| args.iter().skip(2).any(|x| x == s); (has(a) || !has(b)) && (!has("none")) };
    for (light, time) in [(Light::Day, "day"), (Light::Night, "night")] {
        if !only(time, if time == "day" { "night" } else { "day" }) { continue }
        let scape = scape::Scape::paint(light == Light::Night);
        let (cw, ch) = (1536, 1040);
        let (color, mask) = scape.crop(cw, ch);
        save(&format!("{dir}/{time}_view.png"), cw, ch, &color);
        save(&format!("{dir}/{time}_mask.png"), cw, ch, &mask.iter().map(|c| *c * *c * RANGE).collect::<Vec<_>>());
    for (place, name) in [(Place::Meadow, "meadow"), (Place::Workshop, "workshop"), (Place::Hall, "hall")] {
        let asked = |s: &str| args.iter().skip(2).any(|x| x == s);
        if asked("none") || !asked(name) && ["meadow", "workshop", "hall"].into_iter().any(asked) { continue }
        let start = std::time::Instant::now();
        let w = World::new(place, light == Light::Night, &scape);
        let name = format!("{name}_{time}");
        let used: usize = w.room.patches.iter().map(|p| p.map[2] * p.map[3]).sum();
        println!("{} patches, {} triangles, {}% of the light map", w.room.patches.len(), w.tris.len(), used * 100 / LIGHTMAP / LIGHTMAP);
        let maps = parallel(w.room.patches.len(), |k| {
            let p = &w.room.patches[k];
            let [_, _, tw, th] = p.map;
            let e = p.mat.emission(light);
            if e != Vec3::ZERO { return vec![e / p.mat.albedo(); tw * th] }
            let mut rng = Rng::new(k as u64 * 77 + 1);
            let n = samples;
            let mut soft = vec![Vec3::ZERO; tw * th];
            let mut hard = soft.clone();
            for y in 0..th { for x in 0..tw {
                for s in 0..n {
                    let u = (x as f32 + rng.unit() - 0.5) / (tw - 1) as f32;
                    let v = (y as f32 + rng.unit() - 0.5) / (th - 1) as f32;
                    let (q, m, _) = p.at(u, v);
                    let q = q + m * 0.003;
                    // Smooth normals let rays through the facets, a small step is enough.
                    let c = w.gather(q, m, light, &mut rng);
                    soft[y * tw + x] += c.min(Vec3::splat(12.0)) / n as f32;
                    if s < 24 {
                        let to = w.sun.0.normalize();
                        let n = to.dot(m);
                        if n > 0.0 && w.lit(q, (to + sphere(&mut rng) * 0.012).normalize()) { hard[y * tw + x] += w.sun.1 * n * w.leaves(q) / 24.0; }
                    }
                }
            } }
            // The soft part has no edges worth keeping.
            for r in [1isize, 2, 4, 8, 4, 2, 1] {
                if r > 2 && tw.min(th) < 48 { continue }
                let old = soft.clone();
                for y in 0..th as isize { for x in 0..tw as isize {
                    let mut sum = (Vec3::ZERO, 0.0);
                    let c = old[(y * tw as isize + x) as usize];
                    for (dx, dy) in [(0, 0), (-r, 0), (r, 0), (0, -r), (0, r), (-r, -r), (r, r), (-r, r), (r, -r)] {
                        let (a, b) = (x + dx, y + dy);
                        if a < 0 || b < 0 || a >= tw as isize || b >= th as isize { continue }
                        let q = old[(b * tw as isize + a) as usize];
                        let k = 1.0 / (1.0 + ((q - c).length() / (c.length().max(q.length()) + 0.02) * 2.2).powi(2)) * if dx * dy != 0 { 0.7 } else { 1.0 };
                        sum = (sum.0 + q * k, sum.1 + k);
                    }
                    soft[(y * tw as isize + x) as usize] = sum.0 / sum.1;
                } }
            }
            soft.iter().zip(&hard).map(|(a, b)| *a + *b).collect()
        });
        let mut map = vec![Vec3::ZERO; LIGHTMAP * LIGHTMAP];
        for (p, m) in w.room.patches.iter().zip(&maps) {
            let [x, y, tw, th] = p.map;
            // One texel more all around for the filter.
            for j in 0..th + 2 { for i in 0..tw + 2 {
                let c = m[j.saturating_sub(1).min(th - 1) * tw + i.saturating_sub(1).min(tw - 1)];
                let (a, b) = (x + i - 1, y + j - 1);
                if a < LIGHTMAP && b < LIGHTMAP { map[b * LIGHTMAP + a] = c }
            } }
        }
        save(&format!("{dir}/{name}.png"), LIGHTMAP, LIGHTMAP, &map);
        let look = |o: Vec3, d: Vec3| -> Vec3 {
            // The table hides itself from the vase.
            let Some(h) = w.cast(o, d, 1e9) else { return w.scape.look(d) };
            let p = &w.room.patches[h.patch];
            let t = Room::texel(p, h.u, h.v);
            map[t.y as usize * LIGHTMAP + t.x as usize] * p.mat.albedo()
        };
        {
            for (at, n, view) in [(VIEW_VASE, 128, "vase"), (VIEW_ROOM, 256, "room")] {
                let px = parallel(6 * n, |row| (0..n).map(|x| {
                    let mut rng = Rng::new((row * n + x) as u64);
                    (0..24).map(|_| look(at, face(row / n, (x as f32 + rng.unit()) / n as f32, ((row % n) as f32 + rng.unit()) / n as f32))).sum::<Vec3>() / 24.0
                }).collect::<Vec<_>>()).concat();
                save(&format!("{dir}/{name}_{view}.png"), n, 6 * n, &px);
            }
            // The same for a rough surface: light from the whole half in front.
            let n = 16;
            let px = parallel(6 * n, |row| (0..n).map(|x| {
                let mut rng = Rng::new((row * n + x) as u64);
                // Edge texels lie exactly on the edge, so that neighbouring faces agree.
                let m = face(row / n, x as f32 / (n - 1) as f32, (row % n) as f32 / (n - 1) as f32);
                (0..12000).map(|_| look(VIEW_VASE, (m + sphere(&mut rng)).normalize_or(m)).min(Vec3::splat(4.0))).sum::<Vec3>() / 12000.0
            }).collect::<Vec<_>>()).concat();
            save(&format!("{dir}/{name}_soft.png"), n, 6 * n, &px);
        }
        println!("{name}: {:.0} s", start.elapsed().as_secs_f32());
    }
    }
}

/// Direction through a point of a cube map face, in the order and orientation of OpenGL.
fn face(f: usize, u: f32, v: f32) -> Vec3 {
    let (a, b) = (u * 2.0 - 1.0, v * 2.0 - 1.0);
    match f {
        0 => vec3(1.0, -b, -a),
        1 => vec3(-1.0, -b, a),
        2 => vec3(a, 1.0, b),
        3 => vec3(a, -1.0, -b),
        4 => vec3(a, -b, 1.0),
        _ => vec3(-a, -b, -1.0),
    }.normalize()
}
