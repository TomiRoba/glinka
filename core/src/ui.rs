//! Quiet, flat interface. Everything is described anew in each frame; what moves
//! is remembered by springs, so every motion can be interrupted.

use crate::audio::Cue;
use crate::draw::*;
use crate::icons::{self, Icon};
use glow::HasContext;
use std::collections::HashMap;

pub type Color = [f32; 4];

pub const fn rgb(c: u32) -> Color {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, 1.0]
}
pub fn fade(c: Color, a: f32) -> Color {
    [c[0], c[1], c[2], c[3] * a]
}
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

#[derive(Clone, Copy)]
pub struct Theme { pub panel: Color, pub key: Color, pub ink: Color, pub soft: Color, pub main: Color, pub on_main: Color, pub accent: Color, pub on_accent: Color, pub gold: Color, pub start: Color }

pub const LIGHT: Theme = Theme { panel: rgb(0xF8F4ED), key: rgb(0xE9E1D5), ink: rgb(0x2B2622), soft: rgb(0x7A7067), main: rgb(0xB4552F), on_main: rgb(0xFFF8F0), accent: rgb(0x33594F), on_accent: rgb(0xF4F8F4), gold: rgb(0xC8923A), start: rgb(0xEFE8DD) };
pub const DARK: Theme = Theme { panel: rgb(0x211D1A), key: rgb(0x38322D), ink: rgb(0xF3ECE2), soft: rgb(0xAA9F93), main: rgb(0xD9814F), on_main: rgb(0x23130A), accent: rgb(0x9DBFAE), on_accent: rgb(0x14211C), gold: rgb(0xE0B060), start: rgb(0x171412) };

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn has(&self, p: [f32; 2]) -> bool {
        p[0] >= self.x && p[1] >= self.y && p[0] < self.x + self.w && p[1] < self.y + self.h
    }
    pub fn grow(&self, d: f32) -> Rect {
        rect(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
    pub fn mid(&self) -> [f32; 2] {
        [self.x + self.w * 0.5, self.y + self.h * 0.5]
    }
    pub fn scale(&self, k: f32) -> Rect {
        let m = self.mid();
        rect(m[0] - self.w * k * 0.5, m[1] - self.h * k * 0.5, self.w * k, self.h * k)
    }
    pub fn moved(&self, x: f32, y: f32) -> Rect {
        rect(self.x + x, self.y + y, self.w, self.h)
    }
}

#[derive(Clone, Copy, Default)]
pub struct Spring { pub x: f32, pub v: f32 }

impl Spring {
    pub fn step(&mut self, to: f32, stiff: f32, damp: f32, dt: f32) -> f32 {
        // Small steps keep it calm when frames are late.
        let n = (dt / 0.006).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as usize {
            self.v += ((to - self.x) * stiff - self.v * damp) * h;
            self.x += self.v * h;
        }
        if (self.x - to).abs() < 1e-4 && self.v.abs() < 1e-3 { (self.x, self.v) = (to, 0.0); }
        self.x
    }
}

/// How fast a motion settles and whether it overshoots.
pub const SNAPPY: (f32, f32) = (420.0, 34.0);
pub const BOUNCY: (f32, f32) = (360.0, 31.0);
pub const GENTLE: (f32, f32) = (130.0, 21.0);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Touch { Down, Move, Up, Cancel }

#[derive(Clone, Copy, Default, Debug)]
pub struct Pointer {
    pub at: [f32; 2],
    pub start: [f32; 2],
    pub delta: [f32; 2],
    pub down: bool,
    /// Only in the frame when it happens.
    pub pressed: bool,
    pub released: bool,
    /// Who the finger belongs to, 0 is nobody.
    pub owner: u64,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align { Left, Center, Right }

#[derive(Clone, Copy, PartialEq)]
pub enum Face { Text, Head }

#[derive(Clone, Copy)]
#[repr(C)]
struct Vert { p: [f32; 2], u: [f32; 2], half: [f32; 2], d: [f32; 4], c: [u8; 4] }

const VS: &str = "
attribute vec2 aP; attribute vec2 aU; attribute vec2 aH; attribute vec4 aD; attribute vec4 aC;
uniform vec2 uSize; varying vec2 vU; varying vec2 vH; varying vec4 vD; varying vec4 vC;
void main() { vU = aU; vH = aH; vD = aD; vC = aC; gl_Position = vec4(aP.x / uSize.x * 2.0 - 1.0, 1.0 - aP.y / uSize.y * 2.0, 0.0, 1.0); }";

const FS: &str = "
varying vec2 vU; varying vec2 vH; varying vec4 vD; varying vec4 vC;
uniform sampler2D uText; uniform sampler2D uIcons; uniform sampler2D uImage;
uniform vec2 uSize;
float box(vec2 p, vec2 h, float r) { vec2 q = abs(p) - h + r; return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r; }
void main() {
  float k = vD.w;
  vec4 c = vC;
  if (k < 0.5) {
    c.a *= texture2D(uText, vU).r;
  } else if (k < 1.5) {
    /* A plain surface with a hairline of light along its upper edge. */
    float d = box(vU, vH, vD.x);
    c.a *= clamp(0.5 - d, 0.0, 1.0);
    c.rgb += vD.y * clamp(d + 1.8, 0.0, 1.0) * clamp(0.5 - vU.y / vH.y, 0.0, 1.0);
  } else if (k < 2.5) {
    float d = box(vU, vH, vD.x);
    float a = clamp(0.5 - d / vD.y * 0.5, 0.0, 1.0);
    c.a *= a * a;
  } else if (k < 3.5) {
    c.a *= texture2D(uIcons, vU).a;
  } else if (k < 4.5) {
    vec4 g = texture2D(uImage, vU);
    c = vec4(g.rgb, g.a) * c.a;
    gl_FragColor = c; return;
  } else if (k < 5.5) {
    c.a *= clamp(0.5 - box(vU, vH, vD.x), 0.0, 1.0);
  } else if (k < 6.5) {
    /* Part of a ring, from the top clockwise. */
    float r = length(vU);
    float a = atan(vU.x, -vU.y) / 6.28318 + 0.5; a = fract(a + 0.5);
    float d = abs(r - vH.x + vD.x) - vD.x;
    c.a *= clamp(0.5 - d, 0.0, 1.0) * step(vD.y, a) * step(a, vD.z);
  } else if (k < 7.5) {
    c.a *= vU.y * vU.y;
  } else if (k > 9.5) {
    /* A portrait: its shoulders stay in a circle, the head may look out of it. */
    vec4 g = texture2D(uImage, vU) * c.a;
    vec2 p = (vU - vD.xy) / vH;
    gl_FragColor = g * (p.y > 0.0 ? clamp((1.0 - length(p)) * vD.z + 0.5, 0.0, 1.0) : 1.0); return;
  } else {
    /* Everything outside of a growing circle. */
    float d = length(gl_FragCoord.xy - vD.xy) - vD.z;
    if (k > 8.5) c.rgb = texture2D(uImage, vU).rgb;
    c.a *= clamp(d * 0.5 + 0.5, 0.0, 1.0);
  }
  gl_FragColor = vec4(c.rgb * c.a, c.a);
}";

const LAYOUT: [(i32, u32, bool); 5] = [(2, glow::FLOAT, false), (2, glow::FLOAT, false), (2, glow::FLOAT, false), (4, glow::FLOAT, false), (4, glow::UNSIGNED_BYTE, true)];
const TEXT: usize = 1024;

struct Glyph { uv: [f32; 4], x: f32, y: f32, w: f32, h: f32 }

struct Batch { first: usize, clip: Option<Rect>, image: Option<glow::Texture> }

struct Card { program: Program, buffer: Buffer, text: glow::Texture, icons: glow::Texture, icon_size: [f32; 2] }

pub struct Ui {
    card: Option<Card>,
    fonts: Vec<fontdue::Font>,
    /// Which font to ask next for letters the first does not have.
    order: [usize; 3],
    glyphs: HashMap<(u8, char, u16), Option<Glyph>>,
    pen: [usize; 3],
    full: bool,
    verts: Vec<Vert>,
    index: Vec<u16>,
    batches: Vec<Batch>,
    clips: Vec<Rect>,
    /// Pixels per unit and size of the screen in units.
    pub px: f32,
    pub w: f32,
    pub h: f32,
    pub safe: [f32; 4],
    pub time: f32,
    pub dt: f32,
    pub theme: Theme,
    pub alpha: f32,
    pub shift: [f32; 2],
    pub p: Pointer,
    events: std::collections::VecDeque<(Touch, i32, [f32; 2])>,
    finger: Option<i32>,
    springs: HashMap<u64, Spring>,
    scrolls: HashMap<u64, Spring>,
    /// Rows which go sideways, in this frame and the last one.
    lanes: [Vec<Rect>; 2],
    pub cues: Vec<Cue>,
    /// False while something covers the parts below.
    pub live: bool,
}

pub const fn id(s: &str) -> u64 {
    let b = s.as_bytes();
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut i = 0;
    while i < b.len() {
        h = (h ^ b[i] as u64).wrapping_mul(0x100_0000_01b3);
        i += 1;
    }
    // Bit 41 is kept for what holds on to the finger.
    (h | 1 << 40) & !FIRM
}

/// Marks names which lists and the way back must not take the finger from.
pub const FIRM: u64 = 1 << 41;

impl Ui {
    pub fn new() -> Ui {
        let files: [&[u8]; 5] = [include_bytes!("../assets/fonts/text.ttf"), include_bytes!("../assets/fonts/head.ttf"), include_bytes!("../assets/fonts/ja.ttf"), include_bytes!("../assets/fonts/ko.ttf"), include_bytes!("../assets/fonts/zh.ttf")];
        let fonts = std::thread::scope(|s| files.map(|f| s.spawn(move || fontdue::Font::from_bytes(f, fontdue::FontSettings { scale: 40.0, ..Default::default() }).expect("font"))).into_iter().map(|h| h.join().expect("font")).collect());
        Ui {
            card: None, fonts, order: [2, 3, 4], glyphs: HashMap::new(), pen: [1, 1, 0], full: false, verts: Vec::new(), index: Vec::new(), batches: Vec::new(), clips: Vec::new(),
            px: 1.0, w: 1.0, h: 1.0, safe: [0.0; 4], time: 0.0, dt: 0.0, theme: LIGHT, alpha: 1.0, shift: [0.0; 2], p: Pointer::default(), events: Default::default(), finger: None,
            springs: HashMap::new(), scrolls: HashMap::new(), lanes: Default::default(), cues: Vec::new(), live: true,
        }
    }

    pub fn attach(&mut self, gl: &Gl) -> Result<(), String> {
        let program = Program::new(gl, "", VS, FS, &["aP", "aU", "aH", "aD", "aC"])?;
        let (w, h, data) = icons::ready();
        let icons = texture(gl, w, h, 4, Some(&data), Wrap::Clamp, false);
        let text = texture(gl, TEXT, TEXT, 1, Some(&vec![0; TEXT * TEXT]), Wrap::Clamp, false);
        self.glyphs.clear();
        self.pen = [1, 1, 0];
        self.card = Some(Card { program, buffer: Buffer::new(gl), text, icons, icon_size: [w as f32, h as f32] });
        Ok(())
    }

    pub fn language(&mut self, code: &str) {
        self.order = match code { "ko" => [3, 2, 4], "zh" => [4, 2, 3], _ => [2, 4, 3] };
        self.glyphs.clear();
        self.full = true;
    }

    // Input ------------------------------------------------------------------

    pub fn touch(&mut self, kind: Touch, finger: i32, x: f32, y: f32) {
        self.events.push_back((kind, finger, [x / self.px, y / self.px]));
    }

    /// Takes over what happened since the last frame, at most one press or release.
    pub fn begin(&mut self, dt: f32) {
        self.dt = dt;
        self.time += dt;
        let old = self.p.at;
        let p = &mut self.p;
        if p.released { p.owner = 0; p.down = false; }
        (p.pressed, p.released) = (false, false);
        while let Some((kind, f, at)) = self.events.pop_front() {
            match kind {
                Touch::Down if self.finger.is_none() => {
                    self.finger = Some(f);
                    *p = Pointer { at, start: at, down: true, pressed: true, ..Default::default() };
                    break;
                }
                Touch::Move if self.finger == Some(f) => p.at = at,
                Touch::Up if self.finger == Some(f) => { p.at = at; p.released = true; self.finger = None; break; }
                // A cancelled touch ends nowhere.
                Touch::Cancel if self.finger == Some(f) => { p.at = [-1e4, -1e4]; p.released = true; self.finger = None; break; }
                _ => {}
            }
        }
        p.delta = if p.pressed || p.at[0] < -999.0 { [0.0; 2] } else { [p.at[0] - old[0], p.at[1] - old[1]] };
        self.lanes.swap(0, 1);
        self.lanes[0].clear();
        self.verts.clear();
        self.index.clear();
        self.batches.clear();
        self.clips.clear();
        self.alpha = 1.0;
        self.shift = [0.0; 2];
        self.live = true;
        if self.full {
            self.full = false;
            self.glyphs.clear();
            self.pen = [1, 1, 0];
        }
    }

    pub fn cue(&mut self, c: Cue) {
        self.cues.push(c);
    }

    pub fn spring(&mut self, id: u64, to: f32, kind: (f32, f32)) -> f32 {
        let dt = self.dt;
        self.springs.entry(id).or_insert(Spring { x: to, v: 0.0 }).step(to, kind.0, kind.1, dt)
    }
    /// The same, but the first time it starts from somewhere else.
    pub fn spring_from(&mut self, id: u64, from: f32, to: f32, kind: (f32, f32)) -> f32 {
        let dt = self.dt;
        self.springs.entry(id).or_insert(Spring { x: from, v: 0.0 }).step(to, kind.0, kind.1, dt)
    }
    pub fn spring_at(&self, id: u64) -> f32 {
        self.springs.get(&id).map_or(0.0, |s| s.x)
    }
    /// How far the picture is moved up to make room for panels.
    pub fn springs_shift(&self) -> f32 {
        self.springs.get(&id("shift")).map_or(0.0, |s| s.x)
    }
    pub fn kick(&mut self, id: u64, v: f32) {
        self.springs.entry(id).or_insert(Spring { x: 0.0, v: 0.0 }).v += v;
    }
    pub fn set(&mut self, id: u64, x: f32) {
        self.springs.insert(id, Spring { x, v: 0.0 });
    }
    pub fn moving(&self) -> bool {
        self.springs.values().any(|s| s.v != 0.0)
    }

    fn here(&self) -> [f32; 2] {
        [self.p.at[0] - self.shift[0], self.p.at[1] - self.shift[1]]
    }

    /// Whether the finger takes hold of a place, and keeps it.
    pub fn grab(&mut self, id: u64, r: Rect) -> bool {
        let inside = r.has(self.here()) && self.clips.last().is_none_or(|c| c.has(self.p.at));
        if self.p.pressed && self.p.owner == 0 && self.live && self.alpha > 0.5 && inside { self.p.owner = id; }
        self.p.owner == id
    }

    /// Pressed amount from 0 to 1, and whether it was clicked.
    pub fn press(&mut self, id: u64, r: Rect) -> (f32, bool) {
        let held = self.grab(id, r);
        let over = held && r.grow(14.0).has(self.here());
        let k = self.spring(id, if over && !self.p.released { 1.0 } else { 0.0 }, BOUNCY);
        let click = over && self.p.released;
        if click { self.cue(Cue::Tap); }
        (k, click)
    }

    /// Offset of a list which is `extra` longer than its window. `axis` 0 is sideways.
    pub fn scroll(&mut self, id: u64, r: Rect, extra: f32, axis: usize) -> f32 {
        let extra = extra.max(0.0);
        let p = self.p;
        // A row is thin, fingers are not.
        let r = if axis == 0 { rect(r.x - 10.0, r.y - 7.0, r.w + 20.0, r.h + 14.0) } else { r };
        let start = [p.start[0] - self.shift[0], p.start[1] - self.shift[1]];
        let mine = p.down && self.live && extra > 0.0 && p.owner & FIRM == 0 && r.has(start);
        if axis == 0 && extra > 0.0 && self.live { self.lanes[0].push(r.moved(self.shift[0], self.shift[1])); }
        let (along, across) = ((p.at[axis] - p.start[axis]).abs(), (p.at[1 - axis] - p.start[1 - axis]).abs());
        let far = p.at[0] > -999.0 && along > 6.0 && along > across * 0.7;
        let (dt, d) = (self.dt.max(0.001), p.delta[axis]);
        let s = self.scrolls.entry(id).or_insert(Spring { x: 0.0, v: 0.0 });
        // Touching a row which still glides stops it, and chooses nothing.
        let catch = p.pressed && mine && s.v.abs() > 90.0;
        if mine && p.owner != id && (far || catch) {
            self.p.owner = id;
            if far {
                // Nothing of the way so far is lost.
                s.x -= p.at[axis] - p.start[axis] - d;
            }
        }
        if self.p.owner == id && p.down {
            // Rubber at both ends.
            let over = (-s.x).max(s.x - extra).max(0.0);
            s.x -= d / (1.0 + over * 0.05);
            // What the finger did in the last moments; lifting it is not a stop.
            if !p.released { s.v += (-d / dt - s.v) * (1.0 - (-dt / 0.035).exp()); }
            s.v = s.v.clamp(-5000.0, 5000.0);
        } else {
            s.x += s.v * dt;
            s.v *= (-dt * 2.9).exp();
            let to = s.x.clamp(0.0, extra);
            if to != s.x { s.x += (to - s.x) * (1.0 - (-dt * 14.0).exp()); s.v *= (-dt * 18.0).exp(); }
            if s.v.abs() < 4.0 { s.v = 0.0; }
        }
        s.x
    }

    /// Whether a finger which went sideways may mean "back": nobody holds it who needs it, and it did not begin in a row.
    pub fn aside(&self) -> bool {
        let p = &self.p;
        let (x, y) = ((p.at[0] - p.start[0]).abs(), (p.at[1] - p.start[1]).abs());
        p.down && p.at[0] > -999.0 && x > 16.0 && x > y * 1.5 && p.owner & FIRM == 0 && !self.scrolls.contains_key(&p.owner) && !self.lanes[1].iter().any(|r| r.has(p.start))
    }

    // Shapes -----------------------------------------------------------------

    fn push(&mut self, p: [[f32; 2]; 4], u: [[f32; 2]; 4], half: [f32; 2], d: [f32; 4], c: Color) {
        let a = c[3] * self.alpha;
        if a < 0.004 || self.verts.len() > 65_000 { return }
        let clip = self.clips.last().copied();
        if self.batches.last().is_none_or(|b| b.clip != clip) {
            self.batches.push(Batch { first: self.index.len(), clip, image: None });
        }
        let c = [c[0], c[1], c[2], a].map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        let k = self.verts.len() as u16;
        for i in 0..4 {
            self.verts.push(Vert { p: [(p[i][0] + self.shift[0]) * self.px, (p[i][1] + self.shift[1]) * self.px], u: u[i], half, d, c });
        }
        self.index.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }

    fn shape(&mut self, r: Rect, kind: f32, radius: f32, second: f32, grow: f32, c: Color) {
        let e = r.grow(grow);
        let (hx, hy) = (e.w * 0.5 * self.px, e.h * 0.5 * self.px);
        let p = [[e.x, e.y], [e.x + e.w, e.y], [e.x + e.w, e.y + e.h], [e.x, e.y + e.h]];
        let u = [[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]];
        let half = [r.w * 0.5 * self.px, r.h * 0.5 * self.px];
        self.push(p, u, half, [(radius * self.px).min(half[0]).min(half[1]), second * self.px, 0.0, kind], c);
    }

    /// Surface with round corners.
    pub fn slab(&mut self, r: Rect, radius: f32, c: Color) {
        self.shape(r, 1.0, radius, 0.07 / self.px, 1.0, c);
    }
    pub fn shadow(&mut self, r: Rect, radius: f32, soft: f32, a: f32) {
        self.shape(r.moved(0.0, soft * 0.35), 2.0, radius, soft, soft, [0.07, 0.05, 0.04, a]);
    }
    pub fn flat(&mut self, r: Rect, radius: f32, c: Color) {
        self.shape(r, 5.0, radius, 0.0, 1.0, c);
    }
    /// Part of a ring between two shares of the turn.
    pub fn ring(&mut self, m: [f32; 2], radius: f32, thick: f32, from: f32, to: f32, c: Color) {
        let e = radius + 1.0;
        let h = e * self.px;
        let p = [[m[0] - e, m[1] - e], [m[0] + e, m[1] - e], [m[0] + e, m[1] + e], [m[0] - e, m[1] + e]];
        self.push(p, [[-h, -h], [h, -h], [h, h], [-h, h]], [radius * self.px; 2], [thick * 0.5 * self.px, from, to, 6.0], c);
    }
    /// Line with round ends.
    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], w: f32, c: Color) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dy).max(1e-4);
        let (dx, dy) = (dx / l, dy / l);
        let m = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
        let (hx, hy) = ((l + w) * 0.5, w * 0.5);
        let e = 1.0;
        let corner = |x: f32, y: f32| ([m[0] + dx * x - dy * y, m[1] + dy * x + dx * y], [x * self.px, y * self.px]);
        let q = [corner(-hx - e, -hy - e), corner(hx + e, -hy - e), corner(hx + e, hy + e), corner(-hx - e, hy + e)];
        self.push(q.map(|q| q.0), q.map(|q| q.1), [hx * self.px, hy * self.px], [hy * self.px, 0.0, 0.0, 5.0], c);
    }
    /// Colour that grows stronger towards the second edge.
    pub fn veil(&mut self, r: Rect, up: bool, c: Color) {
        let p = [[r.x, r.y], [r.x + r.w, r.y], [r.x + r.w, r.y + r.h], [r.x, r.y + r.h]];
        let (a, b) = if up { (1.0, 0.0) } else { (0.0, 1.0) };
        self.push(p, [[0.0, a], [1.0, a], [1.0, b], [0.0, b]], [0.0; 2], [0.0, 0.0, 0.0, 7.0], c);
    }
    /// Covers the screen except for a circle, with a colour or a picture.
    pub fn iris(&mut self, m: [f32; 2], radius: f32, c: Color, image: Option<glow::Texture>) {
        if let Some(t) = image { self.batches.push(Batch { first: self.index.len(), clip: None, image: Some(t) }); }
        let p = [[0.0, 0.0], [self.w, 0.0], [self.w, self.h], [0.0, self.h]];
        let d = [m[0] * self.px, (self.h - m[1]) * self.px, radius * self.px, if image.is_some() { 9.0 } else { 8.0 }];
        self.push(p, [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], [0.0; 2], d, c);
    }

    fn cell(&mut self, k: usize, r: Rect, turn: f32, relief: f32, c: Color) {
        let Some(card) = &self.card else { return };
        let [w, h] = card.icon_size;
        let n = icons::CELL as f32;
        let (x, y) = ((k % icons::ROW) as f32 * n, (k / icons::ROW) as f32 * n);
        let (a, b, e, f) = ((x + 0.5) / w, (y + 0.5) / h, (x + n - 0.5) / w, (y + n - 0.5) / h);
        let m = r.mid();
        let (s, o) = turn.sin_cos();
        let p = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(i, j)| { let (i, j) = (i * r.w, j * r.h); [m[0] + i * o - j * s, m[1] + i * s + j * o] });
        self.push(p, [[a, b], [e, b], [e, f], [a, f]], [0.0; 2], [relief, 0.0, 0.0, 3.0], c);
    }
    pub fn icon(&mut self, i: Icon, m: [f32; 2], size: f32, c: Color) {
        self.icon_turned(i, m, size, 0.0, c);
    }
    pub fn icon_turned(&mut self, i: Icon, m: [f32; 2], size: f32, turn: f32, c: Color) {
        self.cell(i as usize, rect(m[0] - size * 0.5, m[1] - size * 0.5, size, size), turn, 1.0, c);
    }
    /// Letter of the title, stretched.
    pub fn letter(&mut self, n: usize, m: [f32; 2], w: f32, h: f32, turn: f32, c: Color) {
        self.cell(icons::COUNT + n, rect(m[0] - w * 0.5, m[1] - h * 0.5, w, h), turn, 1.0, c);
    }
    pub fn pattern(&mut self, n: u8, r: Rect, c: Color) {
        self.cell(icons::COUNT + icons::LETTERS.chars().count() + n as usize, r, 0.0, 0.6, c);
    }
    pub fn tattoo(&mut self, n: u8, r: Rect, c: Color) {
        self.pattern(crate::paint::PATTERNS as u8 + n, r, c);
    }
    pub fn relief(&mut self, n: u8, r: Rect, c: Color) {
        self.pattern((crate::paint::PATTERNS + crate::tattoo::COUNT) as u8 + n, r, c);
    }
    pub fn image(&mut self, t: glow::Texture, r: Rect, uv: [f32; 4]) {
        let clip = self.clips.last().copied();
        self.batches.push(Batch { first: self.index.len(), clip, image: Some(t) });
        let p = [[r.x, r.y], [r.x + r.w, r.y], [r.x + r.w, r.y + r.h], [r.x, r.y + r.h]];
        // Pictures drawn by the graphics card begin at the bottom.
        self.push(p, [[uv[0], uv[3]], [uv[2], uv[3]], [uv[2], uv[1]], [uv[0], uv[1]]], [0.0; 2], [0.0, 0.0, 0.0, 4.0], [1.0; 4]);
    }

    /// Portrait in a circle around `m`.
    pub fn bust(&mut self, t: glow::Texture, uv: [f32; 4], m: [f32; 2], d: f32, turn: f32) {
        use crate::crowd::{SIDE, UPPER};
        let clip = self.clips.last().copied();
        self.batches.push(Batch { first: self.index.len(), clip, image: Some(t) });
        // The circle in the units of the portrait: its middle and radius.
        let (y, r) = (-0.06, 1.06);
        let k = d * 0.5 / r;
        let (s, o) = turn.sin_cos();
        let q = [(-0.5, 0.0), (0.5, 0.0), (0.5, 1.0), (-0.5, 1.0)].map(|(i, j): (f32, f32)| {
            // It leans around the breast.
            let (a, b) = (i * SIDE * k, (y + 1.0 - (UPPER - j * SIDE)) * k - k);
            let b1 = b - k;
            [m[0] + a * o - b1 * s, m[1] + k + a * s + b1 * o]
        });
        let (w, h) = (uv[2] - uv[0], uv[3] - uv[1]);
        let mid = [uv[0] + w * 0.5, uv[1] + h * (UPPER - y) / SIDE];
        self.push(q, [[uv[0], uv[1]], [uv[2], uv[1]], [uv[2], uv[3]], [uv[0], uv[3]]], [w * r / SIDE, h * r / SIDE], [mid[0], mid[1], d * 0.5 * self.px, 10.0], [1.0; 4]);
        self.batches.push(Batch { first: self.index.len(), clip, image: None });
    }

    pub fn clip(&mut self, r: Rect) {
        let r = r.moved(self.shift[0], self.shift[1]);
        let r = self.clips.last().map_or(r, |c| {
            let (x, y) = (r.x.max(c.x), r.y.max(c.y));
            rect(x, y, ((r.x + r.w).min(c.x + c.w) - x).max(0.0), ((r.y + r.h).min(c.y + c.h) - y).max(0.0))
        });
        self.clips.push(r);
    }
    pub fn unclip(&mut self) {
        self.clips.pop();
    }

    // Text -------------------------------------------------------------------

    fn font(&self, c: char, face: Face) -> usize {
        let first = usize::from(face == Face::Head);
        if self.fonts[first].lookup_glyph_index(c) != 0 { return first }
        self.order.iter().copied().find(|f| self.fonts[*f].lookup_glyph_index(c) != 0).unwrap_or(first)
    }

    pub fn width(&self, s: &str, size: f32, face: Face) -> f32 {
        s.chars().map(|c| self.fonts[self.font(c, face)].metrics(c, size).advance_width).sum()
    }

    pub fn text(&mut self, gl: &Gl, s: &str, x: f32, y: f32, size: f32, face: Face, align: Align, c: Color) -> f32 {
        let w = self.width(s, size, face);
        let mut at = match align { Align::Left => x, Align::Center => x - w * 0.5, Align::Right => x - w };
        let exact = size * self.px;
        // While something grows its letters are stretched instead of being drawn anew.
        let q = if exact < 30.0 { exact.round() } else { (exact / 4.0).round() * 4.0 }.max(6.0);
        let k = size / q;
        // `y` is the middle of the small letters' height, which looks centred.
        let base = y + size * 0.345;
        for ch in s.chars() {
            let f = self.font(ch, face);
            if ch != ' ' { self.glyph(gl, f, ch, q as u16); }
            if let Some(Some(g)) = self.glyphs.get(&(f as u8, ch, q as u16)) {
                let (gx, gy, gw, gh, uv) = (at + g.x * k, base + g.y * k, g.w * k, g.h * k, g.uv);
                self.push([[gx, gy], [gx + gw, gy], [gx + gw, gy + gh], [gx, gy + gh]], [[uv[0], uv[1]], [uv[2], uv[1]], [uv[2], uv[3]], [uv[0], uv[3]]], [0.0; 2], [0.0; 4], c);
            }
            at += self.fonts[f].metrics(ch, size).advance_width;
        }
        w
    }

    /// Text that shrinks to fit.
    pub fn label(&mut self, gl: &Gl, s: &str, x: f32, y: f32, size: f32, max: f32, face: Face, align: Align, c: Color) -> f32 {
        let w = self.width(s, size, face);
        let k = (max / w.max(1.0)).min(1.0);
        self.text(gl, s, x, y, size * k, face, align, c)
    }

    fn glyph(&mut self, gl: &Gl, f: usize, c: char, size: u16) {
        if self.glyphs.contains_key(&(f as u8, c, size)) || self.full { return }
        let Some(card) = &self.card else { return };
        let (m, px) = self.fonts[f].rasterize(c, size as f32);
        if m.width == 0 { self.glyphs.insert((f as u8, c, size), None); return }
        if self.pen[0] + m.width + 1 > TEXT { self.pen = [1, self.pen[1] + self.pen[2] + 1, 0]; }
        if self.pen[1] + m.height + 1 > TEXT {
            // Starts over with the next frame.
            self.full = true;
            return;
        }
        let (x, y) = (self.pen[0], self.pen[1]);
        bind(gl, 0, Some(card.text));
        // With an empty edge all around, or old letters would shine through.
        let (w, h) = (m.width + 2, m.height + 2);
        let mut data = vec![0u8; w * h];
        for r in 0..m.height { data[(r + 1) * w + 1..(r + 1) * w + 1 + m.width].copy_from_slice(&px[r * m.width..(r + 1) * m.width]); }
        unsafe {
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, x as i32 - 1, y as i32 - 1, w as i32, h as i32, glow::LUMINANCE, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&data)));
        }
        self.pen[0] += m.width + 1;
        self.pen[2] = self.pen[2].max(m.height);
        let t = TEXT as f32;
        self.glyphs.insert((f as u8, c, size), Some(Glyph {
            uv: [x as f32 / t, y as f32 / t, (x + m.width) as f32 / t, (y + m.height) as f32 / t],
            x: m.xmin as f32, y: -(m.height as f32) - m.ymin as f32, w: m.width as f32, h: m.height as f32,
        }));
    }

    pub fn wrap(&self, s: &str, size: f32, face: Face, max: f32) -> Vec<String> {
        // Chinese and Japanese may break anywhere but before closing marks.
        let free = |c: char| matches!(c as u32, 0x2E80..=0x9FFF | 0xFF00..=0xFFEF);
        let shut = |c: char| "。、！？，：）」』ー…,.!?".contains(c);
        let mut words: Vec<String> = Vec::new();
        for c in s.chars() {
            let new = match words.last().and_then(|w| w.chars().last()) { None => true, Some(l) => !shut(c) && (l == ' ' || free(l) || (free(c) && c != ' ')) && c != ' ' };
            if new { words.push(c.to_string()) } else { words.last_mut().unwrap().push(c) }
        }
        let mut out = vec![String::new()];
        for w in words {
            let line = out.last_mut().unwrap();
            if !line.is_empty() && self.width(&format!("{line}{}", w.trim_end()), size, face) > max { out.push(w) } else { line.push_str(&w) }
        }
        out.iter().map(|l| l.trim_end().to_owned()).collect()
    }

    /// Returns the height.
    pub fn paragraph(&mut self, gl: &Gl, s: &str, r: Rect, size: f32, face: Face, align: Align, c: Color) -> f32 {
        let lines = self.wrap(s, size, face, r.w);
        let step = size * 1.34;
        let x = match align { Align::Left => r.x, Align::Center => r.x + r.w * 0.5, Align::Right => r.x + r.w };
        for (i, l) in lines.iter().enumerate() { self.text(gl, l, x, r.y + step * (i as f32 + 0.5), size, face, align, c); }
        step * lines.len() as f32
    }

    // Controls ---------------------------------------------------------------

    /// Round key with an icon.
    pub fn key(&mut self, name: u64, r: Rect, icon: Icon, back: Color, ink: Color) -> bool {
        let (k, click) = self.press(name, r);
        let q = r.scale(1.0 - 0.05 * k);
        self.shadow(q, q.h * 0.30, 10.0, 0.22 * (1.0 - 0.6 * k.clamp(0.0, 1.0)));
        self.slab(q, q.h * 0.30, back);
        self.icon(icon, q.mid(), q.h * 0.56, ink);
        click
    }

    /// Wide key with an icon and a text.
    pub fn button(&mut self, gl: &Gl, name: u64, r: Rect, icon: Option<Icon>, s: &str, back: Color, ink: Color) -> bool {
        let (k, click) = self.press(name, r);
        let q = r.scale(1.0 - 0.03 * k);
        self.shadow(q, q.h * 0.28, 12.0, 0.22 * (1.0 - 0.6 * k.clamp(0.0, 1.0)));
        self.slab(q, q.h * 0.28, back);
        let size = (r.h * 0.36).min(21.0);
        let gap = if icon.is_some() { q.h * 0.46 + 8.0 } else { 0.0 };
        let max = q.w - 30.0 - gap;
        let w = self.width(s, size, Face::Head).min(max);
        let x = q.mid()[0] - (w + gap) * 0.5;
        if let Some(i) = icon { self.icon(i, [x + q.h * 0.23, q.mid()[1]], q.h * 0.46, ink); }
        self.label(gl, s, x + gap, q.mid()[1], size, max, Face::Head, Align::Left, ink);
        click
    }

    /// Bar with round ends and changing colours.
    pub fn gradient(&mut self, bar: Rect, n: usize, color: impl Fn(f32) -> Color) {
        let r = bar.h * 0.5;
        self.flat(rect(bar.x, bar.y, bar.h * 1.5, bar.h), r, color(0.0));
        self.flat(rect(bar.x + bar.w - bar.h * 1.5, bar.y, bar.h * 1.5, bar.h), r, color(1.0));
        let w = (bar.w - bar.h) / n as f32;
        for i in 0..n { self.flat(rect(bar.x + r + w * i as f32 - 0.25, bar.y, w + 0.5, bar.h), 0.0, color(i as f32 / (n - 1) as f32)); }
    }

    /// Bar with a knob. `steps` above zero makes it snap. Returns the new value while it is moved.
    pub fn slider(&mut self, gl: &Gl, name: u64, r: Rect, s: &str, v: f32, steps: u32, track: Option<[Color; 3]>) -> Option<f32> {
        let t = self.theme;
        self.label(gl, s, r.x + 2.0, r.y + 7.0, 12.5, r.w - 4.0, Face::Text, Align::Left, t.soft);
        let bar = rect(r.x, r.y + 22.0, r.w, if track.is_some() { 12.0 } else { 6.0 });
        let me = name | FIRM;
        let held = self.grab(me, bar.grow(12.0));
        let grown = self.spring(name, if held && self.p.down { 1.0 } else { 0.0 }, BOUNCY);
        if let Some(c) = track {
            self.gradient(bar, 22, |k| if k < 0.5 { mix(c[0], c[1], k * 2.0) } else { mix(c[1], c[2], k * 2.0 - 1.0) });
        } else {
            self.flat(bar, 3.0, mix(t.key, t.ink, 0.10));
        }
        let mut out = None;
        let room = bar.w - 24.0;
        if held {
            let mut k = ((self.here()[0] - bar.x - 12.0) / room).clamp(0.0, 1.0);
            if steps > 0 { k = (k * steps as f32).round() / steps as f32; }
            let notch = |v: f32| (v * if steps > 0 { steps as f32 } else { 24.0 }).round();
            if notch(k) != notch(v) { self.cue(Cue::Notch(k)); }
            if (k - v).abs() > 1e-4 { out = Some(k); }
        }
        let shown = self.spring(name ^ 0x55, out.unwrap_or(v), SNAPPY).clamp(-0.05, 1.05);
        let x = bar.x + 12.0 + room * shown;
        if track.is_none() { self.flat(rect(bar.x, bar.y, (x - bar.x).max(6.0), bar.h), 3.0, t.accent); }
        let d = 22.0 + 4.0 * grown;
        let ball = rect(x - d * 0.5, bar.y + bar.h * 0.5 - d * 0.5, d, d);
        self.shadow(ball, d * 0.5, 7.0, 0.35);
        self.slab(ball, d * 0.5, [1.0, 0.99, 0.97, 1.0]);
        out
    }

    /// Row of choices with a slab that slides to the chosen one. Bounce as in Cosmos' theme switcher (Open UI 1463945321).
    pub fn choice(&mut self, gl: &Gl, name: u64, r: Rect, items: &[(Option<Icon>, &str)], at: usize) -> Option<usize> {
        let t = self.theme;
        self.flat(r, r.h * 0.30, t.key);
        let w = r.w / items.len() as f32;
        let x = self.spring(name, at as f32, BOUNCY);
        let v = self.springs[&name].v.abs();
        // Stretches while it moves like something soft.
        let more = (v * 0.012).min(0.16) * w;
        self.slab(rect(r.x + w * x + 3.0 - more * 0.5, r.y + 3.0 + more * 0.05, w - 6.0 + more, r.h - 6.0 - more * 0.1), r.h * 0.24, t.accent);
        let mut out = None;
        for (i, (icon, s)) in items.iter().enumerate() {
            let q = rect(r.x + w * i as f32, r.y, w, r.h);
            let (_, click) = self.press(name ^ (i as u64 + 1) << 8, q);
            if click && i != at { out = Some(i); self.cue(Cue::Toggle); }
            let near = (1.0 - (x - i as f32).abs()).clamp(0.0, 1.0);
            let ink = mix(t.soft, t.on_accent, near);
            let size = 13.5f32.min(r.h * 0.42);
            if let Some(ic) = icon {
                let side = if s.is_empty() { 0.0 } else { r.h * 0.52 + 5.0 };
                let tw = self.width(s, size, Face::Head).min(w - 18.0 - side);
                let x0 = q.mid()[0] - (tw + side) * 0.5;
                self.icon(*ic, [if s.is_empty() { q.mid()[0] } else { x0 + r.h * 0.26 }, q.mid()[1]], r.h * 0.56, ink);
                self.label(gl, s, x0 + side, q.mid()[1], size, w - 18.0 - side, Face::Head, Align::Left, ink);
            } else {
                self.label(gl, s, q.mid()[0], q.mid()[1], size, w - 12.0, Face::Head, Align::Center, ink);
            }
        }
        out
    }

    // Drawing ----------------------------------------------------------------

    pub fn end(&mut self, gl: &Gl) {
        let Some(card) = &mut self.card else { return };
        if self.index.is_empty() { return }
        card.buffer.fill(gl, &self.verts, &self.index, glow::DYNAMIC_DRAW);
        let (w, h) = (self.w * self.px, self.h * self.px);
        let p = &card.program;
        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            p.bind(gl);
            p.v2(gl, "uSize", [w, h]);
            for (i, n) in ["uText", "uIcons", "uImage"].into_iter().enumerate() { p.i(gl, n, i as i32); }
            bind(gl, 0, Some(card.text));
            bind(gl, 1, Some(card.icons));
            bind(gl, 2, Some(card.icons));
            card.buffer.bind(gl, &LAYOUT);
            for i in 0..self.batches.len() {
                let b = &self.batches[i];
                let end = self.batches.get(i + 1).map_or(self.index.len(), |b| b.first);
                if end == b.first { continue }
                if let Some(t) = b.image { bind(gl, 2, Some(t)); }
                if let Some(c) = b.clip {
                    gl.enable(glow::SCISSOR_TEST);
                    gl.scissor((c.x * self.px) as i32, (h - (c.y + c.h) * self.px) as i32, (c.w * self.px).max(0.0) as i32, (c.h * self.px).max(0.0) as i32);
                }
                card.buffer.draw(gl, b.first as i32, (end - b.first) as i32);
                if b.clip.is_some() { gl.disable(glow::SCISSOR_TEST); }
            }
            gl.disable(glow::BLEND);
        }
    }
}

impl Default for Ui {
    fn default() -> Self {
        Ui::new()
    }
}

const _: () = assert!(std::mem::size_of::<Vert>() == 44);

#[cfg(test)]
mod tests {
    use super::*;

    /// A finger which goes from `a` to `b`, with a frame for each step.
    fn swipe(u: &mut Ui, a: [f32; 2], b: [f32; 2], steps: usize, mut f: impl FnMut(&mut Ui)) {
        u.touch(Touch::Down, 0, a[0], a[1]);
        u.begin(1.0 / 60.0);
        f(u);
        for i in 1..=steps {
            let k = i as f32 / steps as f32;
            u.touch(Touch::Move, 0, a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k);
            u.begin(1.0 / 60.0);
            f(u);
        }
        u.touch(Touch::Up, 0, b[0], b[1]);
        for _ in 0..2 { u.begin(1.0 / 60.0); f(u); }
    }

    /// Every row follows the finger, whatever the things in it are called.
    #[test]
    fn rows_can_be_leafed_through() {
        for name in ["basehue", "zonehue", "fadehue", "accent", "brushhue", "patterns", "tattoos", "carves", "formstrip", "handles", "a", "b", "c", "d", "e", "f"] {
            let mut u = Ui::new();
            let r = rect(20.0, 100.0, 300.0, 42.0);
            let (mut off, mut clicks) = (0.0, 0);
            let mut row = |u: &mut Ui| {
                off = u.scroll(id(name), r, 600.0, 0);
                for i in 0..20u64 { clicks += usize::from(u.press(id(name) ^ (i + 1) << 8, rect(r.x + 48.0 * i as f32 - off, r.y, 42.0, 42.0)).1); }
                u.grab(id("panel"), rect(0.0, 80.0, 340.0, 200.0));
            };
            swipe(&mut u, [250.0, 120.0], [150.0, 130.0], 8, &mut row);
            assert!(off > 95.0 && clicks == 0, "{name} {off} {clicks}");
        }
    }

    #[test]
    fn a_quick_flick_glides_on_and_a_touch_stops_it() {
        let mut u = Ui::new();
        let r = rect(20.0, 100.0, 300.0, 42.0);
        let off = std::cell::Cell::new(0.0);
        let row = |u: &mut Ui| off.set(u.scroll(id("row"), r, 3000.0, 0));
        swipe(&mut u, [250.0, 120.0], [170.0, 120.0], 4, row);
        let then = off.get();
        for _ in 0..30 { u.begin(1.0 / 60.0); row(&mut u); }
        assert!(off.get() > then + 200.0, "{then} {}", off.get());
        u.touch(Touch::Down, 0, 100.0, 120.0);
        u.begin(1.0 / 60.0);
        row(&mut u);
        let held = off.get();
        for _ in 0..10 { u.begin(1.0 / 60.0); row(&mut u); }
        assert!((off.get() - held).abs() < 0.5);
    }
}
