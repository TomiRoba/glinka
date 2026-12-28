//! Icons rolled out of clay: outlines are blown up to a relief, the shader
//! lights them. So they take the colours and the light of the theme.

use std::f32::consts::PI;

/// Pixels of one icon in the atlas, and icons per row.
pub const CELL: usize = 96;
pub const ROW: usize = 10;

macro_rules! icons {
    ($($name:ident = $path:expr;)*) => {
        #[derive(Clone, Copy, PartialEq, Debug)]
        #[repr(u8)]
        pub enum Icon { $($name),* }
        /// On a field of 24 by 24. F fills, E erases, a number draws a line of that width.
        const PATHS: &[&str] = &[$($path),*];
    };
}

icons! {
    Play = "F M8 4.6 C8 3 9.6 2.6 10.8 3.4 L19.6 10 C21 11 21 13 19.6 14 L10.8 20.6 C9.6 21.4 8 21 8 19.4 Z";
    Gear = "F M10.2 2 H13.8 L14.5 4.8 L16.9 6.1 L19.6 5.2 L21.5 8.4 L19.5 10.5 V13.5 L21.5 15.6 L19.6 18.8 L16.9 17.9 L14.5 19.2 L13.8 22 H10.2 L9.5 19.2 L7.1 17.9 L4.4 18.8 L2.5 15.6 L4.5 13.5 V10.5 L2.5 8.4 L4.4 5.2 L7.1 6.1 L9.5 4.8 Z|E M12 8.6 A3.4 3.4 0 1 1 11.99 8.6 Z";
    Shop = "F M4.6 8.5 H19.4 L20.6 19.6 C20.7 21 19.8 22 18.4 22 H5.6 C4.2 22 3.3 21 3.4 19.6 Z|2 M8 11 V7 C8 1.6 16 1.6 16 7 V11";
    Back = "3.4 M14.8 5 L7.8 12 L14.8 19";
    Forward = "3.4 M9.2 5 L16.2 12 L9.2 19";
    Close = "3.4 M6 6 L18 18|3.4 M18 6 L6 18";
    Check = "3.6 M4.6 12.8 L9.8 18 L19.6 6.6";
    Sun = "F M12 7 A5 5 0 1 1 11.99 7 Z|2.4 M12 2 V3.2|2.4 M12 20.8 V22|2.4 M2 12 H3.2|2.4 M20.8 12 H22|2.4 M4.9 4.9 L5.7 5.7|2.4 M18.3 18.3 L19.1 19.1|2.4 M19.1 4.9 L18.3 5.7|2.4 M5.7 18.3 L4.9 19.1";
    Moon = "F M14.5 2.6 C8 1.4 2.4 6 2.4 12.2 C2.4 17.6 6.6 21.7 11.9 21.7 C16 21.7 19.6 19.2 21.1 15.4 C14.4 17.8 9.2 10.4 14.5 2.6 Z|F M18.5 4 L19.3 6.2 L21.5 7 L19.3 7.8 L18.5 10 L17.7 7.8 L15.5 7 L17.7 6.2 Z";
    Globe = "2.1 M12 2.6 A9.4 9.4 0 1 1 11.99 2.6 Z|1.8 M12 2.6 C6.6 7.6 6.6 16.4 12 21.4|1.8 M12 2.6 C17.4 7.6 17.4 16.4 12 21.4|1.8 M3 12 H21";
    Note = "F M7 14.4 A3.4 3.2 0 1 1 6.99 14.4 Z|F M17.4 12 A3.2 3 0 1 1 17.39 12 Z|2.2 M9.4 17.4 V6 L19.6 3.6 V15|3.2 M9.6 7.4 L19.4 5";
    Sound = "F M3.4 8.6 H7 L12.4 4 C13.2 3.4 14 3.8 14 4.8 V19.2 C14 20.2 13.2 20.6 12.4 20 L7 15.4 H3.4 C2.6 15.4 2 14.8 2 14 V10 C2 9.2 2.6 8.6 3.4 8.6 Z|2.2 M17.4 8.4 C19.4 10.4 19.4 13.6 17.4 15.6|2.2 M20 5.4 C23.4 9.2 23.4 14.8 20 18.6";
    Shake = "F M8.6 3 H15.4 C16.6 3 17.2 3.6 17.2 4.8 V19.2 C17.2 20.4 16.6 21 15.4 21 H8.6 C7.4 21 6.8 20.4 6.8 19.2 V4.8 C6.8 3.6 7.4 3 8.6 3 Z|E M9 6 H15 V16 H9 Z|2 M3.8 8 V16|2 M20.2 8 V16";
    Refresh = "2.6 M19.6 9.4 C17.4 4.4 11 2.8 6.8 6.2 C2.6 9.6 3 16 7.4 19 C11.8 21.8 17.6 20 19.6 15.4|F M21.8 4 V11.4 H14.4 Z";
    Github = "F M12 .9 C5.9 .9 1 5.8 1 11.9 C1 16.8 4.2 20.9 8.5 22.3 C9.1 22.4 9.3 22.1 9.3 21.8 V19.9 C6.2 20.6 5.6 18.4 5.6 18.4 C5.1 17.1 4.4 16.8 4.4 16.8 C3.4 16.1 4.5 16.1 4.5 16.1 C5.6 16.2 6.2 17.2 6.2 17.2 C7.2 18.9 8.8 18.4 9.4 18.1 C9.5 17.4 9.8 16.9 10.1 16.6 C7.7 16.4 5.1 15.4 5.1 11.2 C5.1 10 5.5 9 6.2 8.2 C6.1 7.9 5.7 6.8 6.3 5.3 C6.3 5.3 7.3 5 9.3 6.4 C11 5.9 13 5.9 14.7 6.4 C16.7 5 17.7 5.3 17.7 5.3 C18.3 6.8 17.9 7.9 17.8 8.2 C18.5 9 18.9 10 18.9 11.2 C18.9 15.4 16.3 16.4 13.9 16.6 C14.3 17 14.7 17.6 14.7 18.7 V21.8 C14.7 22.1 14.9 22.4 15.5 22.3 C19.8 20.9 23 16.8 23 11.9 C23 5.8 18.1 .9 12 .9 Z";
    Telegram = "F M2.6 10.6 L20.2 3.6 C21.6 3 22.6 3.8 22.3 5.2 L19.4 19 C19.1 20.4 18 20.8 16.8 20 L12.4 16.8 L10 19.2 C9.4 19.8 8.8 19.6 8.7 18.8 L8.2 14.2 L2.7 12.4 C1.6 12 1.5 11.1 2.6 10.6 Z|E M9 14 L18 6.9 L10.4 14.7 L10 17 Z";
    Wheel = "F M2.4 15.2 H21.6 C22.2 15.2 22.4 18.4 21.6 18.4 H2.4 C1.6 18.4 1.8 15.2 2.4 15.2 Z|F M10 18 H14 V22 H10 Z|F M8.2 14 C5.4 11 6 7.6 8.6 6.2 L8.2 3.4 H15.8 L15.4 6.2 C18 7.6 18.6 11 15.8 14 Z";
    Hand = "2.7 M8.4 12 V5.6|2.7 M11.4 11 V3.6|2.7 M14.4 11 V4.4|2.7 M17.3 12 V7|2.7 M8 14.8 L4.6 11.6|F M7 11 H18.7 V15 C18.7 19.4 16.4 21.8 12.8 21.8 C9.6 21.8 8.2 20 7 17.4 Z";
    Smooth = "2.5 M2.6 7 C5.6 3.4 8.8 3.4 12 7 C15.2 10.6 18.4 10.6 21.4 7|2.5 M2.6 14.4 C5.6 12.2 8.8 12.2 12 14.4 C15.2 16.6 18.4 16.6 21.4 14.4|2.5 M2.8 20.4 H21.2";
    Sliders = "2.2 M3 6.4 H21|2.2 M3 12.4 H21|2.2 M3 18.4 H21|F M15.6 3.6 A2.8 2.8 0 1 1 15.59 3.6 Z|F M8 9.6 A2.8 2.8 0 1 1 7.99 9.6 Z|F M13.4 15.6 A2.8 2.8 0 1 1 13.39 15.6 Z";
    Jug = "F M7 3 H15 L14.4 6.4 C17.6 9 18 13.4 16.4 17 L15.2 21 H6.8 L5.6 17 C4 13.4 4.4 9 7.6 6.4 Z|2.2 M15 6.4 C21 4.6 22.6 12 16.8 14.6";
    Flame = "F M12.6 1.8 C13.4 6.4 19.6 8.6 19.6 14.6 C19.6 19 16.2 22 12 22 C7.8 22 4.4 19 4.4 14.8 C4.4 11.8 6 10 7 8 C7.8 9.4 8.2 10.4 9.2 11 C9 7.4 10 4 12.6 1.8 Z|E M12.2 12.8 C13 14.6 15 15.4 15 17.6 C15 19.2 13.6 20.2 12 20.2 C10.4 20.2 9 19.2 9 17.6 C9 15.6 11.4 14.8 12.2 12.8 Z";
    Drop = "F M12 2 C14.6 6.4 19.4 10.6 19.4 15 C19.4 19.2 16.2 22 12 22 C7.8 22 4.6 19.2 4.6 15 C4.6 10.6 9.4 6.4 12 2 Z";
    Pattern = "2.4 M2.6 8.4 L6.6 4.4 L10.6 8.4 L14.6 4.4 L18.6 8.4 L21.4 5.6|2.4 M2.6 14 H21.4|F M5 17.6 A2 2 0 1 1 4.99 17.6 Z|F M12 17.6 A2 2 0 1 1 11.99 17.6 Z|F M19 17.6 A2 2 0 1 1 18.99 17.6 Z";
    Brush = "3 M20.4 3.6 L12.4 12.2|F M10.6 11.2 L13.6 14 C14 18.4 10.4 21.8 3 21.4 C5.4 19.8 4.8 18 5.4 15.4 C6 12.8 8.2 11 10.6 11.2 Z";
    Sparkle = "F M10 3 C10.8 9 12.4 10.6 18 11.6 C12.4 12.6 10.8 14.2 10 20.2 C9.2 14.2 7.6 12.6 2 11.6 C7.6 10.6 9.2 9 10 3 Z|F M18.6 2 C19 4.6 19.6 5.2 22.2 5.6 C19.6 6 19 6.6 18.6 9.2 C18.2 6.6 17.6 6 15 5.6 C17.6 5.2 18.2 4.6 18.6 2 Z|F M18.4 15.4 C18.7 17.4 19.2 17.9 21.2 18.2 C19.2 18.5 18.7 19 18.4 21 C18.1 19 17.6 18.5 15.6 18.2 C17.6 17.9 18.1 17.4 18.4 15.4 Z";
    Plus = "3.6 M12 4.6 V19.4|3.6 M4.6 12 H19.4";
    Bin = "2.4 M4 6.4 H20|2.2 M9.4 5.8 V3.4 H14.6 V5.8|F M5.6 8.6 H18.4 L17.4 20 C17.3 21.4 16.6 22 15.4 22 H8.6 C7.4 22 6.7 21.4 6.6 20 Z";
    Undo = "2.8 M6 8.6 H14.4 C22 8.6 22 19.6 14.4 19.6 H8.6|F M8.6 2.6 V14.6 L1.6 8.6 Z";
    Coin = "F M12 1.8 A10.2 10.2 0 1 1 11.99 1.8 Z|E M12 5.2 A6.8 6.8 0 1 1 11.99 5.2 Z|F M12 6.2 A5.8 5.8 0 1 1 11.99 6.2 Z";
    Star = "F M12 1.8 C12.6 1.8 13.2 2.2 13.4 2.8 L15.6 7.8 L21 8.4 C22.4 8.6 22.8 10 21.8 11 L17.8 14.6 L19 20 C19.2 21.4 18 22.2 16.8 21.6 L12 18.8 L7.2 21.6 C6 22.2 4.8 21.4 5 20 L6.2 14.6 L2.2 11 C1.2 10 1.6 8.6 3 8.4 L8.4 7.8 L10.6 2.8 C10.8 2.2 11.4 1.8 12 1.8 Z";
    Gavel = "F M12.6 2.4 L20 9.8 L17 12.8 L9.6 5.4 Z|F M8.2 6.8 L15.6 14.2 L12.6 17.2 L5.2 9.8 Z|2.8 M9.6 12.8 L3.4 19|2.6 M12.6 21.4 H21.4";
    Letter = "F M3.6 4.8 H20.4 C21.6 4.8 22.2 5.4 22.2 6.6 V17.4 C22.2 18.6 21.6 19.2 20.4 19.2 H3.6 C2.4 19.2 1.8 18.6 1.8 17.4 V6.6 C1.8 5.4 2.4 4.8 3.6 4.8 Z|E M3 6 L12 13.4 L21 6 L21 8 L12 15.4 L3 8 Z";
    Heart = "F M12 21.4 C4.6 16 1.8 12.4 1.8 8.4 C1.8 2.6 9.2 1 12 6.4 C14.8 1 22.2 2.6 22.2 8.4 C22.2 12.4 19.4 16 12 21.4 Z";
    Vase = "F M8 2.4 H16 C16.8 2.4 16.8 4 16 4.4 C14.4 5.4 14.6 7 16 8.4 C19.6 12 19.4 17.4 16 20.6 C15.4 21.4 14.8 21.8 14 21.8 H10 C9.2 21.8 8.6 21.4 8 20.6 C4.6 17.4 4.4 12 8 8.4 C9.4 7 9.6 5.4 8 4.4 C7.2 4 7.2 2.4 8 2.4 Z";
    Gift = "F M3 8 H21 V12 H3 Z|F M4.4 13.2 H19.6 V20 C19.6 21.2 19 21.8 17.8 21.8 H6.2 C5 21.8 4.4 21.2 4.4 20 Z|E M11 7 H13 V22 H11 Z|2 M12 7.6 C7 7.8 5.4 2.6 8.4 2.4 C10.6 2.2 11.8 5.4 12 7.6 C12.2 5.4 13.4 2.2 15.6 2.4 C18.6 2.6 17 7.8 12 7.6";
    Finger = "F M9.4 2.4 C10.8 2.4 11.6 3.4 11.6 4.6 V10 L17.6 11.2 C19.4 11.6 20.2 12.6 20 14.4 L19.2 19 C18.8 21 17.8 22 15.8 22 H12 C10.4 22 9.4 21.4 8.4 20 L4.2 14.4 C3 12.6 5.2 11 6.6 12.4 L7.2 13 V4.6 C7.2 3.4 8 2.4 9.4 2.4 Z";
    Ball = "F M12 2 A10 10 0 1 1 11.99 2 Z";
    Hair = "F M2.6 13 C1.6 5 6.6 1.6 12 1.6 C17.4 1.6 22.4 5 21.4 13 C20.4 14.4 19.2 13.6 19 12 C18.8 9.4 17.6 8 15.6 7.4 C12 9.4 8 9.4 6.2 8.6 C5.2 9.6 5 11 5 12.6 C4.8 14.4 3.4 14.6 2.6 13 Z";
    Smile = "1.5 M8 9.6 C9.6 11.8 14.4 11.8 16 9.6";
}

pub const COUNT: usize = PATHS.len();
/// The name of the game in both alphabets follows the icons.
pub const LETTERS: &str = "GlinkaГлинка";

fn numbers(s: &str) -> Vec<(char, Vec<f32>)> {
    let mut out: Vec<(char, Vec<f32>)> = Vec::new();
    let mut n = String::new();
    let flush = |n: &mut String, out: &mut Vec<(char, Vec<f32>)>| if !n.is_empty() {
        out.last_mut().unwrap().1.push(n.parse().unwrap());
        n.clear();
    };
    for c in s.chars() {
        match c {
            '0'..='9' | '.' | '-' => n.push(c),
            c if c.is_ascii_alphabetic() => { flush(&mut n, &mut out); out.push((c, Vec::new())); }
            _ => flush(&mut n, &mut out),
        }
    }
    flush(&mut n, &mut out);
    out
}

/// Straight pieces of a path with absolute commands M L H V C A Z.
fn flatten(s: &str) -> Vec<Vec<[f32; 2]>> {
    let mut all: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut p = [0.0f32; 2];
    for (c, n) in numbers(s) {
        match c {
            'M' => { p = [n[0], n[1]]; all.push(vec![p]); }
            'L' => for q in n.chunks_exact(2) { p = [q[0], q[1]]; all.last_mut().unwrap().push(p); },
            'H' => { p[0] = n[0]; all.last_mut().unwrap().push(p); }
            'V' => { p[1] = n[0]; all.last_mut().unwrap().push(p); }
            'C' => for q in n.chunks_exact(6) {
                for i in 1..=10 {
                    let t = i as f32 / 10.0;
                    let u = 1.0 - t;
                    let f = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
                    all.last_mut().unwrap().push([f(p[0], q[0], q[2], q[4]), f(p[1], q[1], q[3], q[5])]);
                }
                p = [q[4], q[5]];
            },
            // Only whole ellipses which begin at their top.
            'A' => {
                let (rx, ry) = (n[0], n[1]);
                let c = [p[0], p[1] + ry];
                for i in 1..=40 { let a = i as f32 / 40.0 * 2.0 * PI; all.last_mut().unwrap().push([c[0] + rx * a.sin(), c[1] - ry * a.cos()]); }
            }
            _ => { let f = all.last().unwrap()[0]; all.last_mut().unwrap().push(f); p = f; }
        }
    }
    all
}

fn inside(lines: &[Vec<[f32; 2]>], x: f32, y: f32) -> bool {
    let mut w = 0;
    for l in lines {
        for i in 0..l.len() {
            let (a, b) = (l[i], l[(i + 1) % l.len()]);
            if (a[1] <= y) != (b[1] <= y) && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) { w += if b[1] > a[1] { 1 } else { -1 } }
        }
    }
    w != 0
}

fn near(lines: &[Vec<[f32; 2]>], x: f32, y: f32) -> f32 {
    let mut d = 1e9f32;
    for l in lines {
        for s in l.windows(2) {
            let (a, b) = (s[0], s[1]);
            let (px, py, bx, by) = (x - a[0], y - a[1], b[0] - a[0], b[1] - a[1]);
            let h = ((px * bx + py * by) / (bx * bx + by * by + 1e-9)).clamp(0.0, 1.0);
            d = d.min((px - bx * h).powi(2) + (py - by * h).powi(2));
        }
    }
    d.sqrt()
}

/// Blows a mask of `n` by `n` up to clay: direction of the surface, height and cover.
fn inflate(mask: &[f32], n: usize, round: f32, out: &mut [u8], stride: usize) {
    // Distance to the edge, exact enough in two sweeps.
    let mut d: Vec<f32> = mask.iter().map(|m| if *m > 0.5 { 1e9 } else { 0.0 }).collect();
    let at = |d: &[f32], x: i32, y: i32| if x < 0 || y < 0 || x >= n as i32 || y >= n as i32 { 0.0 } else { d[y as usize * n + x as usize] };
    const WAYS: [(i32, i32, f32); 8] = [(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, 1.414), (1, -1, 1.414), (-2, -1, 2.236), (2, -1, 2.236), (-1, -2, 2.236), (1, -2, 2.236)];
    for back in [false, true] {
        for i in 0..n * n {
            let i = if back { n * n - 1 - i } else { i };
            let (x, y) = ((i % n) as i32, (i / n) as i32);
            for (dx, dy, l) in WAYS {
                let s = if back { -1 } else { 1 };
                d[i] = d[i].min(at(&d, x + dx * s, y + dy * s) + l);
            }
        }
    }
    let mut h: Vec<f32> = d.iter().map(|d| { let t = 1.0 - (d / round).min(1.0); (1.0 - t * t).sqrt() * round }).collect();
    for _ in 0..3 {
        let o = h.clone();
        for i in 0..n * n { let (x, y) = ((i % n) as i32, (i / n) as i32); h[i] = (at(&o, x - 1, y) + at(&o, x + 1, y) + at(&o, x, y - 1) + at(&o, x, y + 1) + o[i] * 2.0) / 6.0; }
    }
    for i in 0..n * n {
        let (x, y) = ((i % n) as i32, (i / n) as i32);
        let g = |a: f32, b: f32| ((a - b) * 0.32 * 0.5 + 0.5).clamp(0.0, 1.0);
        let v = [g(at(&h, x - 1, y), at(&h, x + 1, y)), g(at(&h, x, y - 1), at(&h, x, y + 1)), (h[i] / round).min(1.0), mask[i]];
        for k in 0..4 { out[(y as usize * stride + x as usize) * 4 + k] = (v[k] * 255.0) as u8; }
    }
}

/// Width, height and RGBA of the picture with all icons, letters and patterns.
pub fn atlas(head: &fontdue::Font) -> (usize, usize, Vec<u8>) {
    let letters: Vec<char> = LETTERS.chars().collect();
    let total = COUNT + letters.len() + crate::paint::PATTERNS;
    let w = CELL * ROW;
    let h = CELL * total.div_ceil(ROW);
    let mut out = vec![0u8; w * h * 4];
    let threads = 4;
    let cells: Vec<(usize, Vec<u8>)> = std::thread::scope(|s| {
        let letters = &letters;
        (0..threads).map(|t| s.spawn(move || (t..total).step_by(threads).map(|k| {
            let mut mask = vec![0.0f32; CELL * CELL];
            if k < COUNT {
                let parts: Vec<(&str, Vec<Vec<[f32; 2]>>)> = PATHS[k].split('|').map(|p| p.split_once(' ').unwrap()).map(|(a, b)| (a, flatten(b))).collect();
                let unit = 24.0 / (CELL as f32 - 6.0);
                for i in 0..CELL * CELL {
                    for s in 0..4 {
                        let x = ((i % CELL) as f32 + 0.25 + 0.5 * (s % 2) as f32 - 3.0) * unit;
                        let y = ((i / CELL) as f32 + 0.25 + 0.5 * (s / 2) as f32 - 3.0) * unit;
                        let mut on = false;
                        for (kind, lines) in &parts {
                            match *kind { "F" => on |= inside(lines, x, y), "E" => on &= !inside(lines, x, y), r => on |= near(lines, x, y) < r.parse::<f32>().unwrap() * 0.5 }
                        }
                        if on { mask[i] += 0.25; }
                    }
                }
            } else if k < COUNT + letters.len() {
                let (m, px) = head.rasterize(letters[k - COUNT], CELL as f32 * 0.98);
                // All letters stand on the same line.
                let base = (CELL as f32 * 0.78) as i32;
                let (ox, oy) = ((CELL as i32 - m.width as i32) / 2, base - m.height as i32 - m.ymin);
                for y in 0..m.height as i32 { for x in 0..m.width as i32 {
                    let (a, b) = (x + ox, y + oy);
                    if a >= 0 && b >= 0 && a < CELL as i32 && b < CELL as i32 { mask[(b as usize) * CELL + a as usize] = px[y as usize * m.width + x as usize] as f32 / 255.0; }
                } }
            } else {
                let n = CELL - 12;
                let p = crate::paint::sample((k - COUNT - letters.len()) as u8, n);
                for y in 0..n { for x in 0..n { mask[(y + 6) * CELL + x + 6] = p[y * n + x] as f32 / 255.0; } }
            }
            let round = if k < COUNT { 9.0 } else if k < COUNT + letters.len() { 8.0 } else { 4.0 };
            let mut cell = vec![0u8; CELL * CELL * 4];
            inflate(&mask, CELL, round, &mut cell, CELL);
            (k, cell)
        }).collect::<Vec<_>>())).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    for (k, c) in cells {
        let (x, y) = (k % ROW * CELL, k / ROW * CELL);
        for r in 0..CELL { out[((y + r) * w + x) * 4..][..CELL * 4].copy_from_slice(&c[r * CELL * 4..][..CELL * 4]); }
    }
    (w, h, out)
}
