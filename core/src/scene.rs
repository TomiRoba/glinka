//! Draws the hall, the water and vases. All light of the hall was computed
//! ahead of time, so a frame costs little more than looking at pictures.

use crate::draw::*;
use crate::paint::{Canvas, SIZE};
use crate::rng::Rng;
use crate::room::{self, Mat, Room, LIGHTMAP, RANGE};
use crate::vase::{Mesh, Vase, Vertex};
use glam::{vec2, vec3, Mat3, Mat4, Vec3};
use glow::HasContext;
use std::f32::consts::TAU;

const HALL_V: &str = "
attribute vec3 aP; attribute vec4 aN; attribute vec2 aT; attribute vec2 aM; attribute vec4 aC;
uniform mat4 uVP;
varying vec2 vT; varying vec2 vM; varying vec4 vC; varying float vK;
#ifdef HQ
varying vec3 vP; varying vec3 vN;
#endif
void main() {
  gl_Position = uVP * vec4(aP, 1.0);
  vT = aT; vM = aM; vC = aC; vK = aN.w;
#ifdef HQ
  vP = aP; vN = aN.xyz;
#endif
}";

const TONE: &str = "
uniform float uExp;
vec3 tone(vec3 c) { c *= uExp; return (c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14); }
vec3 show(vec3 c) { return sqrt(clamp(tone(c), 0.0, 1.0)); }
vec3 open(vec3 c) { return c * c * RANGE; }
";

const HALL_F: &str = "
varying vec2 vT; varying vec2 vM; varying vec4 vC; varying float vK;
uniform sampler2D uMap; uniform sampler2D uTile; uniform sampler2D uCaustic;
uniform float uTime; uniform vec3 uCause;
#ifdef FIRE
uniform sampler2D uFireMap; uniform vec3 uFire;
#endif
#ifdef HQ
varying vec3 vP; varying vec3 vN;
uniform vec3 uEye; uniform samplerCube uEnv; uniform vec3 uLo; uniform vec3 uHi; uniform vec3 uProbe;
#endif
void main() {
  vec3 l = open(texture2D(uMap, vM).rgb);
#ifdef FIRE
  vec3 f = texture2D(uFireMap, vM).rgb; l += f * f * RANGE * uFire;
#endif
  vec4 d = texture2D(uTile, vT);
#ifdef HQ
  if (vK > 0.02) {
    float a = texture2D(uCaustic, vP.xz * 0.42 + vP.yy * 0.23 + vec2(uTime * 0.021, uTime * 0.013)).r;
    float b = texture2D(uCaustic, vP.zx * 0.35 + vP.yy * 0.19 - vec2(uTime * 0.017, -uTime * 0.019)).r;
    l += uCause * vK * min(a, b) * (0.25 + l);
  }
#endif
  vec3 c = vC.rgb * vC.rgb * d.b * 1.28 * l;
#ifdef HQ
  vec3 n = normalize(vN);
  vec3 t = normalize(abs(n.y) > 0.9 ? vec3(1.0, 0.0, 0.0) : cross(vec3(0.0, 1.0, 0.0), n));
  vec2 e = (d.rg - 0.5) * 0.55;
  vec3 v = vP - uEye;
  float far = length(v); v /= far;
  n = normalize(n + (t * e.x + cross(n, t) * e.y) * clamp(2.6 / far, 0.12, 1.0));
  vec3 r = reflect(v, n);
  vec3 q = max((uHi - vP) / r, (uLo - vP) / r);
  vec3 s = open(textureCube(uEnv, vP + r * min(min(q.x, q.y), q.z) - uProbe, 1.2).rgb);
  float k = 1.0 - clamp(-dot(v, n), 0.0, 1.0);
  k *= k * k * k;
  c += s * vC.a * d.a * (0.035 + 0.55 * k);
#endif
  gl_FragColor = vec4(show(c), 1.0);
}";

const WATER_V: &str = "
attribute vec3 aP; uniform mat4 uVP; varying vec3 vP;
void main() { vP = aP; gl_Position = uVP * vec4(aP, 1.0); }";

const WATER_F: &str = "
varying vec3 vP;
uniform vec3 uEye; uniform float uTime; uniform sampler2D uWave; uniform samplerCube uEnv;
uniform vec3 uLo; uniform vec3 uHi; uniform vec3 uProbe; uniform vec3 uDeep;
void main() {
  vec2 p = vP.xz;
  vec2 w = texture2D(uWave, p * 0.23 + vec2(uTime * 0.012, uTime * 0.017)).rg
         + texture2D(uWave, p.yx * 0.41 - vec2(uTime * 0.021, uTime * 0.011)).rg - 1.0;
  vec3 v = vP - uEye;
  float far = length(v); v /= far;
  vec3 n = normalize(vec3(w.x * 0.16, 1.0, w.y * 0.16));
  vec3 r = reflect(v, n); r.y = abs(r.y);
  vec3 q = max((uHi - vP) / r, (uLo - vP) / r);
  vec3 s = open(textureCube(uEnv, vP + r * min(min(q.x, q.y), q.z) - uProbe).rgb);
  float k = 1.0 - clamp(-dot(v, n), 0.0, 1.0);
  k = 0.03 + 0.97 * k * k * k * k * k;
  float a = clamp(k + 0.16, 0.0, 1.0);
  gl_FragColor = vec4(show((s * k + uDeep * 0.16) / a) * a, a);
}";

const VASE_V: &str = "
attribute vec3 aP; attribute vec4 aN; attribute vec2 aU;
uniform mat4 uVP; uniform mat4 uM; uniform vec4 uSquash;
varying vec3 vP; varying vec4 vN; varying vec2 vU;
void main() {
  vec3 p = aP; p.y *= uSquash.x; p.xz *= uSquash.y;
  vec4 w = uM * vec4(p, 1.0);
  vP = w.xyz; vN = vec4(mat3(uM[0].xyz, uM[1].xyz, uM[2].xyz) * aN.xyz, aN.w); vU = aU;
  gl_Position = uVP * w;
}";

const VASE_F: &str = "
varying vec3 vP; varying vec4 vN; varying vec2 vU;
uniform sampler2D uPaint; uniform sampler2D uRough; uniform samplerCube uSoft; uniform samplerCube uEnv;
uniform vec3 uEye; uniform vec3 uClay; uniform vec4 uFlat; uniform vec3 uSun; uniform vec3 uSunDir; uniform vec3 uFill;
uniform vec4 uFinish; /* gloss, metal, crackle, speckle */
uniform float uPearl; uniform float uWet; uniform float uPrint; uniform vec2 uGrain; uniform vec3 uGlow; uniform vec4 uKiln; uniform float uGhost;
void main() {
  vec4 g = texture2D(uRough, vU * uGrain);
  vec4 h = texture2D(uRough, vU * uGrain * vec2(2.7, 0.31));
  vec4 p = texture2D(uPaint, vU);
  p = mix(p, vec4(uFlat.rgb, 1.0), uFlat.a);
  float glaze = p.a * (1.0 - uPrint);
  vec3 c = mix(uClay * (0.86 + 0.28 * g.a), p.rgb * p.rgb, glaze);
  c = mix(c, c * 0.45, glaze * uFinish.z * smoothstep(0.35, 0.75, g.b));
  c = mix(c, c * 0.35, glaze * uFinish.w * smoothstep(0.72, 0.80, h.a));
  vec3 n = normalize(vN.xyz);
  vec3 v = normalize(vP - uEye);
  if (dot(n, v) > 0.0) n = -n;
  vec3 t = normalize(cross(vec3(0.0, 1.0, 0.001), n));
  vec2 e = (g.rg - 0.5) * mix(0.55, 0.05, glaze) + (h.rg - 0.5) * mix(0.55, 0.03, glaze) * uPrint;
  n = normalize(n + t * e.x + cross(n, t) * e.y);
  float ao = max(vN.w, 0.0);
  vec3 l = open(textureCube(uSoft, n).rgb) * ao;
  float s = max(dot(n, uSunDir), 0.0);
  l += uSun * s * smoothstep(0.35, 0.8, ao);
  l += uFill * (0.25 + 0.75 * max(dot(n, vec3(-0.44, 0.38, 0.81)), 0.0)) * ao;
  l = mix(l, uKiln.rgb * (0.45 + 0.55 * ao), uKiln.a);
  float shine = mix(uWet, uFinish.x, glaze);
  float metal = uFinish.y * glaze;
  float k = 1.0 - clamp(-dot(v, n), 0.0, 1.0);
  float k5 = k * k * k * k * k;
  vec3 r = reflect(v, n);
  vec3 o = open(textureCube(uEnv, r, (1.0 - shine) * 5.0).rgb) * (0.35 + 0.65 * ao);
  o = mix(o, uKiln.rgb, uKiln.a);
  vec3 f0 = mix(vec3(0.045), c, metal);
  vec3 f = f0 + (1.0 - f0) * k5 * (0.25 + 0.75 * shine);
  vec3 rainbow = 0.5 + 0.5 * cos(6.283 * (vec3(0.0, 0.33, 0.67) + k * 1.3 + 0.1));
  f += rainbow * uPearl * glaze * (0.07 + 0.25 * k);
  float hot = pow(max(dot(r, uSunDir), 0.0), 8.0 + 500.0 * shine * shine) * shine * smoothstep(0.35, 0.8, ao);
  vec3 z = c * l * (1.0 - metal) + o * f * smoothstep(0.0, 0.35, shine) + uSun * hot * (0.3 + 3.0 * shine) * mix(vec3(1.0), c, metal) + uGlow * (0.35 + 0.65 * ao) * (0.6 + 0.4 * k);
  gl_FragColor = vec4(show(z), 1.0);
  if (uGhost > 0.0) gl_FragColor = vec4(show(z), 1.0) * (0.25 + 0.75 * k) * uGhost;
}";

const GLOW_V: &str = "
attribute vec3 aP; attribute vec2 aU; attribute vec4 aC;
uniform mat4 uVP; varying vec2 vU; varying vec4 vC;
void main() { vU = aU; vC = aC; gl_Position = uVP * vec4(aP, 1.0); }";
const GLOW_F: &str = "
varying vec2 vU; varying vec4 vC;
void main() {
  /* Round when v is inside of -1 to 1, a beam when it is above 2. */
  float d = vU.y > 1.5 ? (1.0 - abs(vU.x)) * clamp(4.0 - vU.y, 0.0, 1.0) * clamp((vU.y - 2.0) * 4.0, 0.0, 1.0) : clamp(1.0 - length(vU), 0.0, 1.0);
  d = d * d * (3.0 - 2.0 * d);
  gl_FragColor = vC * d;
}";

const LAYOUT_HALL: [(i32, u32, bool); 5] = [(3, glow::FLOAT, false), (4, glow::BYTE, true), (2, glow::FLOAT, false), (2, glow::UNSIGNED_SHORT, true), (4, glow::UNSIGNED_BYTE, true)];
const LAYOUT_VASE: [(i32, u32, bool); 3] = [(3, glow::FLOAT, false), (4, glow::BYTE, true), (2, glow::FLOAT, false)];
const LAYOUT_GLOW: [(i32, u32, bool); 3] = [(3, glow::FLOAT, false), (2, glow::FLOAT, false), (4, glow::UNSIGNED_BYTE, true)];

#[derive(Clone, Copy)]
#[repr(C)]
struct HallVertex { p: [f32; 3], n: [i8; 4], t: [f32; 2], m: [u16; 2], c: [u8; 4] }

#[derive(Clone, Copy)]
#[repr(C)]
struct GlowVertex { p: [f32; 3], u: [f32; 2], c: [u8; 4] }

struct Time { map: glow::Texture, vase: glow::Texture, water: glow::Texture, soft: glow::Texture }

/// How the clay looks right now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    /// 0 wet, 1 dry, 2 fired.
    pub fired: f32,
    /// How brown the baking made it, 1 is golden.
    pub toast: f32,
    /// Heat of the clay itself.
    pub heat: f32,
    /// How much the fire around it lights it.
    pub kiln: f32,
    /// Finger marks, 1 on the wheel.
    pub print: f32,
}

impl Look {
    pub const RAW: Look = Look { fired: 0.0, toast: 0.0, heat: 0.0, kiln: 0.0, print: 1.0 };
    pub const DONE: Look = Look { fired: 2.0, toast: 1.0, heat: 0.0, kiln: 0.0, print: 0.0 };

    pub fn clay(&self) -> Vec3 {
        let wet = vec3(0.235, 0.150, 0.105);
        let dry = vec3(0.50, 0.40, 0.31);
        let t = self.toast;
        // From pale dough over golden brown to coal, like cookies.
        let baked = if t < 1.0 { dry.lerp(vec3(0.60, 0.27, 0.125), t) } else { vec3(0.60, 0.27, 0.125).lerp(vec3(0.05, 0.035, 0.03), (t - 1.0).min(1.0)) };
        if self.fired < 1.0 { wet.lerp(dry, self.fired) } else { dry.lerp(baked, self.fired - 1.0) }
    }
}

/// A vase on the graphics card.
pub struct Model { buffer: Buffer, parts: i32, paint: glow::Texture, mesh: Mesh, pub canvas: Canvas }

impl Model {
    pub fn new(gl: &Gl) -> Model {
        let paint = texture(gl, SIZE, SIZE, 4, None, Wrap::Repeat, false);
        unsafe {
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        }
        Model { buffer: Buffer::new(gl), parts: 0, paint, mesh: Mesh::default(), canvas: Canvas::new() }
    }
    pub fn shape(&mut self, gl: &Gl, v: &Vase) {
        v.mesh(&mut self.mesh);
        self.buffer.fill(gl, &self.mesh.v, &self.mesh.i, glow::DYNAMIC_DRAW);
        self.parts = self.mesh.parts as i32;
    }
    pub fn upload(&mut self, gl: &Gl) {
        let Some((a, b)) = self.canvas.dirty.take() else { return };
        bind(gl, 0, Some(self.paint));
        unsafe {
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, a as i32, SIZE as i32, (b - a) as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&self.canvas.px[a * SIZE * 4..b * SIZE * 4])));
        }
    }
}

/// Everything about how to look at the hall.
#[derive(Clone, Copy)]
pub struct View { pub eye: Vec3, pub at: Vec3, pub fov: f32, pub aspect: f32, /// Moves the picture on the screen, in halves of it.
    pub shift: [f32; 2] }

impl View {
    pub fn matrix(&self) -> Mat4 {
        // The angle belongs to the shorter side, so that the vase fits on phones and wide windows.
        let half = (self.fov * 0.5).tan();
        let tall = if self.aspect < 0.72 { half / self.aspect * 0.72 } else { half };
        let p = Mat4::perspective_rh_gl(2.0 * tall.atan(), self.aspect, 0.08, 30.0);
        let s = Mat4::from_translation(vec3(self.shift[0], self.shift[1], 0.0));
        s * p * Mat4::look_at_rh(self.eye, self.at, Vec3::Y)
    }
    /// Ray through a point of the screen, from -1 to 1.
    pub fn ray(&self, x: f32, y: f32) -> (Vec3, Vec3) {
        let m = self.matrix().inverse();
        let a = m.project_point3(vec3(x, y, -1.0));
        let b = m.project_point3(vec3(x, y, 1.0));
        (a, (b - a).normalize())
    }
}

pub struct Scene {
    hall: [Option<Program>; 4],
    water: Program,
    vase: Program,
    glow: Program,
    body: Vec<(Buffer, bool)>,
    pool: Buffer,
    lights: Buffer,
    times: [Option<Time>; 2],
    fire: Option<glow::Texture>,
    tile: glow::Texture,
    rough: glow::Texture,
    plaster: glow::Texture,
    wave: glow::Texture,
    caustic: glow::Texture,
    pub good: bool,
    pub night: bool,
    pub time: f32,
    pub heat: f32,
}

fn normals(n: usize, height: impl Fn(usize, usize) -> f32, k: f32) -> Vec<[f32; 2]> {
    (0..n * n).map(|i| {
        let (x, y) = (i % n, i / n);
        let d = |a: f32, b: f32| ((a - b) * k * 0.5 + 0.5).clamp(0.0, 1.0);
        [d(height((x + n - 1) % n, y), height((x + 1) % n, y)), d(height(x, (y + n - 1) % n), height(x, (y + 1) % n))]
    }).collect()
}

/// Smooth noise which repeats after `n` pixels.
fn noise(n: usize, cells: usize, octaves: usize, seed: u64) -> Vec<f32> {
    let mut out = vec![0.0; n * n];
    let (mut cells, mut k) = (cells, 0.5);
    for o in 0..octaves {
        let mut r = Rng::new(seed + o as u64);
        let g: Vec<f32> = (0..cells * cells).map(|_| r.unit()).collect();
        for y in 0..n { for x in 0..n {
            let (fx, fy) = (x as f32 * cells as f32 / n as f32, y as f32 * cells as f32 / n as f32);
            let (i, j) = (fx as usize, fy as usize);
            let s = |t: f32| t * t * (3.0 - 2.0 * t);
            let (a, b) = (s(fx.fract()), s(fy.fract()));
            let q = |i: usize, j: usize| g[(j % cells) * cells + i % cells];
            out[y * n + x] += k * ((q(i, j) * (1.0 - a) + q(i + 1, j) * a) * (1.0 - b) + (q(i, j + 1) * (1.0 - a) + q(i + 1, j + 1) * a) * b);
        } }
        cells *= 2;
        k *= 0.5;
    }
    out
}

/// Distance to the nearest and second nearest of scattered points, repeating.
fn cells(n: usize, count: usize, seed: u64) -> Vec<(f32, f32)> {
    let mut r = Rng::new(seed);
    let p: Vec<(f32, f32)> = (0..count * count).map(|i| (((i % count) as f32 + r.unit()) / count as f32, ((i / count) as f32 + r.unit()) / count as f32)).collect();
    (0..n * n).map(|i| {
        let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32);
        let (cx, cy) = ((x * count as f32) as usize, (y * count as f32) as usize);
        let mut d = (9.0f32, 9.0f32);
        for j in 0..5 { for k in 0..5 {
            let q = p[((cy + count + j - 2) % count) * count + (cx + count + k - 2) % count];
            let w = |a: f32| { let a = (a + 1.5).rem_euclid(1.0) - 0.5; a * a };
            let e = (w(q.0 - x) + w(q.1 - y)).sqrt() * count as f32;
            if e < d.0 { d = (e, d.0) } else if e < d.1 { d.1 = e }
        } }
        d
    }).collect()
}

impl Scene {
    pub fn new(gl: &Gl) -> Result<Scene, String> {
        // Eight by eight tiles with rounded edges and dull joints.
        let n = 512;
        let mut r = Rng::new(3);
        let look: Vec<[f32; 3]> = (0..64).map(|_| [r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(0.93, 1.0)]).collect();
        let fine = noise(n, 32, 3, 8);
        let edge = |x: usize, y: usize| { let f = |v: usize| { let v = (v % 64) as f32 + 0.5; v.min(64.0 - v) }; f(x).min(f(y)) };
        let height = |x: usize, y: usize| {
            let l = look[(y / 64) * 8 + x / 64];
            let e = ((edge(x, y) - 1.0) / 5.0).clamp(0.0, 1.0);
            let e = 1.0 - (1.0 - e) * (1.0 - e);
            e * 1.6 + e * ((x % 64) as f32 * l[0] + (y % 64) as f32 * l[1]) * 0.004 + fine[y * n + x] * 0.22
        };
        let nm = normals(n, height, 1.0);
        let data: Vec<u8> = (0..n * n).flat_map(|i| {
            let (x, y) = (i % n, i / n);
            let j = ((edge(x, y) - 0.6) / 1.6).clamp(0.0, 1.0);
            let shade = (0.60 + 0.19 * j) * look[(y / 64) * 8 + x / 64][2] * (0.95 + 0.1 * fine[i]);
            [nm[i][0], nm[i][1], shade, j].map(|v| (v * 255.0) as u8)
        }).collect();
        let tile = texture(gl, n, n, 4, Some(&data), Wrap::Repeat, true);
        // Clay and plaster: small dents, cracks of glaze, grain.
        let n = 256;
        let (a, b) = (noise(n, 6, 5, 21), noise(n, 48, 2, 33));
        let crack = cells(n, 9, 4);
        let nm = normals(n, |x, y| a[y * n + x] * 5.0 + b[y * n + x] * 0.7, 1.0);
        let data: Vec<u8> = (0..n * n).flat_map(|i| {
            let c = 1.0 - ((crack[i].1 - crack[i].0) / 0.09).clamp(0.0, 1.0);
            [nm[i][0], nm[i][1], c, (a[i] * 0.5 + b[i] * 0.55).clamp(0.0, 1.0)].map(|v| (v * 255.0) as u8)
        }).collect();
        let rough = texture(gl, n, n, 4, Some(&data), Wrap::Repeat, true);
        let data: Vec<u8> = (0..n * n).flat_map(|i| [nm[i][0], nm[i][1], 0.70 + 0.16 * a[i], 0.5 + 0.5 * b[i]].map(|v| (v * 255.0) as u8)).collect();
        let plaster = texture(gl, n, n, 4, Some(&data), Wrap::Repeat, true);
        let w = noise(n, 5, 4, 77);
        let nm = normals(n, |x, y| w[y * n + x] * 11.0, 1.0);
        let data: Vec<u8> = nm.iter().flat_map(|q| [q[0], q[1], 0.5].map(|v| (v * 255.0) as u8)).collect();
        let wave = texture(gl, n, n, 3, Some(&data), Wrap::Repeat, true);
        let c = cells(n, 6, 12);
        let data: Vec<u8> = c.iter().map(|d| ((1.0 - (d.1 - d.0) * 1.5).clamp(0.0, 1.0).powi(3) * 255.0) as u8).collect();
        let caustic = texture(gl, n, n, 1, Some(&data), Wrap::Repeat, true);
        // Floors are seen at a flat angle.
        unsafe {
            if gl.supported_extensions().contains("GL_EXT_texture_filter_anisotropic") {
                for t in [tile, rough] {
                    gl.bind_texture(glow::TEXTURE_2D, Some(t));
                    gl.tex_parameter_f32(glow::TEXTURE_2D, 0x84FE, 4.0);
                }
            }
        }

        let range = format!("#define RANGE {RANGE:.1}");
        let make = |v: &str, f: &str, a: &[&str]| Program::new(gl, &range, v, &format!("{TONE}{f}"), a);
        let mut s = Scene {
            hall: [None, None, None, None],
            water: make(WATER_V, WATER_F, &["aP"])?,
            vase: make(VASE_V, VASE_F, &["aP", "aN", "aU"])?,
            glow: Program::new(gl, "", GLOW_V, GLOW_F, &["aP", "aU", "aC"])?,
            body: Vec::new(), pool: Buffer::new(gl), lights: Buffer::new(gl), times: [None, None], fire: None,
            tile, rough, plaster, wave, caustic, good: true, night: false, time: 0.0, heat: 0.0,
        };
        s.build(gl);
        Ok(s)
    }

    fn build(&mut self, gl: &Gl) {
        let room = Room::new();
        for tiled in [true, false] {
            let mut v: Vec<HallVertex> = Vec::new();
            let mut i: Vec<u16> = Vec::new();
            for p in room.patches.iter().filter(|p| p.mat.tiled() == tiled) {
                if v.len() + p.p.len() > 65_000 {
                    let mut b = Buffer::new(gl);
                    b.fill(gl, &v, &i, glow::STATIC_DRAW);
                    self.body.push((b, tiled));
                    v.clear();
                    i.clear();
                }
                let first = v.len();
                let a = p.mat.albedo();
                let k = p.mat.repeat();
                let wet = match p.mat { Mat::Pool => 1.0, Mat::Plaster => 0.55, Mat::Tile => 0.3, _ => 0.0 };
                for (j, q) in p.p.iter().enumerate() {
                    let m = Room::texel(p, (j % (p.nu + 1)) as f32 / p.nu as f32, (j / (p.nu + 1)) as f32 / p.nv as f32) / LIGHTMAP as f32;
                    // Behind the great arch the sky grows deeper upwards.
                    let up = ((q.y - 0.9) / 2.2).clamp(0.0, 1.0);
                    let a = if p.mat == Mat::End { vec3(0.44, 0.45, 0.42).lerp(vec3(0.12, 0.25, 0.42), up) } else { a };
                    let n = p.n[j] * 127.0;
                    // The play of light fades away from the water.
                    let near = 1.0 - (((q.z + 4.7).abs() - 3.0) / 3.0).clamp(0.0, 1.0);
                    let t = if p.mat == Mat::Kiln { p.t[j] / vec2(1.5, 0.62) } else { p.t[j] / k };
                    v.push(HallVertex {
                        p: q.to_array(), n: [n.x as i8, n.y as i8, n.z as i8, (wet * near * 127.0) as i8], t: t.to_array(),
                        m: [m.x, m.y].map(|v| (v * 65535.0).round() as u16),
                        c: [a.x.sqrt(), a.y.sqrt(), a.z.sqrt(), p.mat.gloss()].map(|v| (v * 255.0) as u8),
                    });
                }
                let w = p.nu + 1;
                for y in 0..p.nv { for x in 0..p.nu {
                    let k = (first + y * w + x) as u16;
                    let w = w as u16;
                    i.extend([k, k + 1, k + w + 1, k, k + w + 1, k + w]);
                } }
            }
            let mut b = Buffer::new(gl);
            b.fill(gl, &v, &i, glow::STATIC_DRAW);
            self.body.push((b, tiled));
        }
        let [x0, x1, z0, z1] = room::POOL;
        let y = room::WATER;
        self.pool.fill(gl, &[[x0, y, z1], [x1, y, z1], [x1, y, z0], [x0, y, z0]], &[0, 1, 2, 0, 2, 3], glow::STATIC_DRAW);
    }

    /// Loads the light of day or night, which takes a moment.
    pub fn prepare(&mut self, gl: &Gl, night: bool) {
        let k = usize::from(night);
        if self.times[k].is_some() { return }
        macro_rules! file { ($n:literal) => { [include_bytes!(concat!("../assets/light/day", $n, ".webp")).as_slice(), include_bytes!(concat!("../assets/light/night", $n, ".webp")).as_slice()][k] } }
        // The large picture is unpacked while the small ones are.
        let files = [file!(""), file!("_vase"), file!("_water"), file!("_soft")];
        let got: Vec<_> = std::thread::scope(|s| files.map(|f| s.spawn(move || decode(f))).into_iter().map(|h| h.join().expect("light")).collect());
        self.times[k] = Some(Time {
            map: texture(gl, got[0].0, got[0].1, 3, Some(&got[0].2), Wrap::Clamp, false),
            vase: cube(gl, got[1].0, &got[1].2, true),
            water: cube(gl, got[2].0, &got[2].2, true),
            soft: cube(gl, got[3].0, &got[3].2, false),
        });
    }

    fn exposure(&self) -> f32 {
        if self.night { 0.95 } else { 0.62 }
    }

    pub fn draw(&mut self, gl: &Gl, view: &View) {
        self.prepare(gl, self.night);
        let hot = self.heat > 0.004;
        if hot && self.fire.is_none() {
            let f = decode(include_bytes!("../assets/light/fire.webp"));
            self.fire = Some(texture(gl, f.0, f.1, 3, Some(&f.2), Wrap::Clamp, false));
        }
        let kind = usize::from(self.good) + 2 * usize::from(hot);
        if self.hall[kind].is_none() {
            let d = format!("#define RANGE {RANGE:.1}\n{}\n{}", if self.good { "#define HQ" } else { "" }, if hot { "#define FIRE" } else { "" });
            self.hall[kind] = Some(Program::new(gl, &d, HALL_V, &format!("{TONE}{HALL_F}"), &["aP", "aN", "aT", "aM", "aC"]).unwrap_or_else(|e| panic!("{e}")));
        }
        let t = self.times[usize::from(self.night)].as_ref().unwrap();
        let vp = view.matrix();
        let (lo, hi) = (vec3(-room::HALF, -1.4, room::BACK), vec3(room::HALF, room::TOP, room::FRONT));
        unsafe {
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.depth_mask(true);
            gl.disable(glow::BLEND);
            gl.disable(glow::CULL_FACE);
            let p = self.hall[kind].as_ref().unwrap();
            p.bind(gl);
            p.m(gl, "uVP", &vp);
            p.f(gl, "uExp", self.exposure());
            p.f(gl, "uTime", self.time);
            p.v3(gl, "uCause", if self.night { [0.4, 1.7, 1.5] } else { [1.2, 1.25, 1.1] });
            p.v3(gl, "uEye", view.eye);
            p.v3(gl, "uLo", lo);
            p.v3(gl, "uHi", hi);
            p.v3(gl, "uProbe", room::VIEW_WATER);
            for (i, n) in ["uMap", "uTile", "uCaustic", "uEnv", "uFireMap"].into_iter().enumerate() { p.i(gl, n, i as i32); }
            bind(gl, 0, Some(t.map));
            bind(gl, 2, Some(self.caustic));
            bind_cube(gl, 3, Some(t.water));
            if hot {
                bind(gl, 4, self.fire);
                let k = self.heat * (0.9 + 0.1 * (self.time * 9.0).sin() * (self.time * 5.3).cos());
                p.v3(gl, "uFire", [1.0 * k, 0.42 * k, 0.12 * k]);
            }
            for (b, tiled) in &self.body {
                bind(gl, 1, Some(if *tiled { self.tile } else { self.plaster }));
                b.bind(gl, &LAYOUT_HALL);
                b.draw(gl, 0, b.count);
            }
            // Water over the pool.
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            let p = &self.water;
            p.bind(gl);
            p.m(gl, "uVP", &vp);
            p.f(gl, "uExp", self.exposure());
            p.f(gl, "uTime", self.time);
            p.v3(gl, "uEye", view.eye);
            p.v3(gl, "uLo", lo);
            p.v3(gl, "uHi", hi);
            p.v3(gl, "uProbe", room::VIEW_WATER);
            p.v3(gl, "uDeep", if self.night { [0.02, 0.16, 0.15] } else { [0.16, 0.42, 0.36] });
            p.i(gl, "uWave", 0);
            p.i(gl, "uEnv", 3);
            bind(gl, 0, Some(self.wave));
            self.pool.bind(gl, &[(3, glow::FLOAT, false)]);
            self.pool.draw(gl, 0, 6);
            gl.disable(glow::BLEND);
        }
    }

    /// Soft shadow of the vase on its table.
    pub fn shadow(&mut self, gl: &Gl, view: &View, at: Vec3, r: f32, strength: f32) {
        let a = (strength * 255.0) as u8;
        let mut q = Vec::new();
        let y = at.y + 0.0025;
        for (dx, dz, w, l, k) in [(0.0, 0.0, 1.35, 1.35, 1.0), (0.32, 0.09, 1.35, 1.9, 0.75)] {
            let c = [0, 0, 0, (a as f32 * k) as u8];
            // The longer one points away from the sun.
            let u = vec3(-room::SUN.x, 0.0, -room::SUN.z).normalize();
            let v = vec3(-u.z, 0.0, u.x);
            let m = vec3(at.x + dx * r, y, at.z + dz * r);
            for (s, t) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                q.push(GlowVertex { p: (m + u * s * r * l + v * t * r * w).to_array(), u: [s, t], c });
            }
        }
        self.glows(gl, view, &q, false);
    }

    /// Haze around everything bright, beams of the sun and dust in them.
    pub fn haze(&mut self, gl: &Gl, view: &View) {
        let mut q = Vec::new();
        let side = (view.at - view.eye).normalize().cross(Vec3::Y).normalize();
        let up = side.cross((view.at - view.eye).normalize());
        let mut spot = |p: Vec3, r: f32, c: [f32; 3]| {
            let p = p + (view.eye - p).normalize() * r.min(0.4) * 0.5;
            for (s, t) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                q.push(GlowVertex { p: (p + side * s * r + up * t * r).to_array(), u: [s, t], c: [c[0], c[1], c[2], 0.0].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8) });
            }
        };
        if self.heat > 0.01 {
            let k = self.heat;
            spot(room::KILN + vec3(-0.1, 0.4, 0.0), 1.0, [0.30 * k, 0.12 * k, 0.03 * k]);
        }
        if self.night {
            for i in 0..5 {
                for s in [-1.0, 1.0] { spot(vec3(s * 2.16, 2.05, -1.5 - 2.1 * i as f32), 0.62, [0.42, 0.25, 0.10]); }
            }
            spot(vec3(0.0, 1.8, room::BACK), 2.2, [0.16, 0.09, 0.03]);
        } else {
            spot(vec3(0.0, 1.9, room::BACK), 3.0, [0.20, 0.20, 0.16]);
            if self.good {
                let mut r = Rng::new(9);
                for i in 0..34 {
                    let (a, b, c) = (r.unit(), r.unit(), r.unit());
                    let t = self.time * 0.02;
                    let p = vec3(-2.2 + 4.0 * (a + t * (0.3 + b)).fract(), 0.7 + 1.8 * (b + (self.time * 0.05 + i as f32).sin() * 0.05), -4.5 + 5.6 * c);
                    let k = 0.10 + 0.22 * (self.time * 0.6 + i as f32 * 2.0).sin().max(0.0);
                    spot(p, 0.011, [k, k * 0.95, k * 0.8]);
                }
            }
        }
        if !self.night && self.good {
            let d = -room::SUN.normalize();
            for i in 1..5 {
                let z = 1.65 - 2.1 * i as f32;
                for s in 0..5 {
                    let o = (s as f32 / 4.0 - 0.5) * 0.8;
                    let top = vec3(-room::HALF + 0.05, 1.88, z + o);
                    let c = [0.050, 0.044, 0.032, 0.0].map(|v: f32| (v * 255.0) as u8);
                    for (h, l) in [(-0.85, 0.0), (0.85, 0.0), (0.85, 4.6), (-0.85, 4.6)] {
                        q.push(GlowVertex { p: (top + Vec3::Y * h + d * l).to_array(), u: [h / 0.85, 2.0 + l / 4.6 * 2.0], c });
                    }
                }
            }
        }
        self.glows(gl, view, &q, true);
    }

    fn glows(&mut self, gl: &Gl, view: &View, q: &[GlowVertex], add: bool) {
        let i: Vec<u16> = (0..q.len() as u16 / 4).flat_map(|k| [0, 1, 2, 0, 2, 3].map(|v| v + k * 4)).collect();
        self.lights.fill(gl, q, &i, glow::DYNAMIC_DRAW);
        unsafe {
            gl.enable(glow::BLEND);
            gl.depth_mask(false);
            gl.blend_func(glow::ONE, if add { glow::ONE } else { glow::ONE_MINUS_SRC_ALPHA });
            self.glow.bind(gl);
            self.glow.m(gl, "uVP", &view.matrix());
            self.lights.bind(gl, &LAYOUT_GLOW);
            self.lights.draw(gl, 0, self.lights.count);
            gl.depth_mask(true);
            gl.disable(glow::BLEND);
        }
    }

    /// `squash` stretches up and to the sides, `ghost` draws only a shine of it.
    pub fn vase(&mut self, gl: &Gl, view: &View, m: &mut Model, v: &Vase, look: &Look, at: Mat4, squash: [f32; 2], ghost: f32) {
        self.prepare(gl, self.night);
        m.upload(gl);
        let t = self.times[usize::from(self.night)].as_ref().unwrap();
        let p = &self.vase;
        p.bind(gl);
        for (i, n) in ["uPaint", "uRough"].into_iter().enumerate() { p.i(gl, n, i as i32); }
        p.i(gl, "uSoft", 2);
        p.i(gl, "uEnv", 3);
        bind(gl, 0, Some(m.paint));
        bind(gl, 1, Some(self.rough));
        bind_cube(gl, 2, Some(t.soft));
        bind_cube(gl, 3, Some(t.vase));
        p.m(gl, "uVP", &view.matrix());
        p.m(gl, "uM", &at);
        p.v4(gl, "uSquash", [squash[0], squash[1], 0.0, 0.0]);
        p.f(gl, "uExp", self.exposure() * if self.night { 1.15 } else { 1.0 });
        p.v3(gl, "uEye", view.eye);
        p.v3(gl, "uClay", look.clay());
        p.v3(gl, "uSunDir", if self.night { vec3(0.75, 0.55, -0.6).normalize() } else { room::SUN.normalize() });
        p.v3(gl, "uSun", if self.night { vec3(0.55, 0.32, 0.14) } else { room::SUN_COLOR * 0.5 } * (1.0 - look.kiln));
        p.v3(gl, "uFill", if self.night { vec3(0.85, 0.62, 0.42) } else { vec3(0.95, 0.90, 0.80) });
        // gloss, metal, crackle, speckle, pearl
        let f = [[0.12, 0.0, 0.0, 0.0, 0.0], [0.5, 0.0, 0.0, 0.0, 0.0], [0.97, 0.0, 0.0, 0.0, 0.0], [0.9, 0.0, 1.0, 0.0, 0.0], [0.6, 0.0, 0.0, 1.0, 0.0], [0.85, 0.0, 0.0, 0.0, 1.0], [0.82, 1.0, 0.0, 0.0, 0.0]][v.coat.finish as usize % 7];
        p.v4(gl, "uFinish", [f[0], f[1], f[2], f[3]]);
        p.f(gl, "uPearl", f[4]);
        p.f(gl, "uWet", if look.fired < 1.0 { 0.42 * (1.0 - look.fired) } else { 0.0 });
        p.f(gl, "uPrint", look.print);
        p.v2(gl, "uGrain", [3.0, 4.0]);
        let h = look.heat;
        p.v3(gl, "uGlow", [2.2 * h * h, 0.62 * h * h * h, 0.10 * h * h * h * h]);
        p.v4(gl, "uKiln", [1.05, 0.80, 0.58, look.kiln]);
        p.f(gl, "uGhost", ghost);
        unsafe {
            gl.enable(glow::DEPTH_TEST);
            if ghost > 0.0 {
                gl.enable(glow::BLEND);
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_COLOR);
                gl.enable(glow::CULL_FACE);
            } else {
                gl.disable(glow::BLEND);
            }
        }
        m.buffer.bind(gl, &LAYOUT_VASE);
        p.v4(gl, "uFlat", [0.0; 4]);
        m.buffer.draw(gl, 0, m.parts);
        let a = v.coat.accent.or(v.coat.base).map(|h| h.rgb());
        if let Some(a) = a { p.v4(gl, "uFlat", [a[0], a[1], a[2], 1.0]); } else { p.v2(gl, "uGrain", [0.5, 0.5]); }
        m.buffer.draw(gl, m.parts, m.buffer.count - m.parts);
        unsafe {
            gl.disable(glow::BLEND);
            gl.disable(glow::CULL_FACE);
        }
    }
}

pub fn turn(at: Vec3, a: f32) -> Mat4 {
    Mat4::from_rotation_translation(glam::Quat::from_rotation_y(a.rem_euclid(TAU)), at)
}

/// Where a ray meets the vase: height and angle on it, in the vase's own turn.
pub fn touch(v: &Vase, o: Vec3, d: Vec3, at: Vec3, turned: f32) -> Option<(f32, f32)> {
    let m = Mat3::from_rotation_y(-turned);
    let (o, d) = (m * (o - at), m * d);
    let mut t = (vec2(o.x, o.z).length() - 0.4).max(0.0);
    for _ in 0..220 {
        let p = o + d * t;
        let h = (p.y - v.foot()) / v.height;
        let a = p.x.atan2(p.z);
        if (-0.02..=1.02).contains(&h) && vec2(p.x, p.z).length() < v.radius_at(h, a) {
            return Some((h.clamp(0.0, 1.0), a.rem_euclid(TAU)));
        }
        t += 0.006;
    }
    None
}

/// Tells the compiler about the layout used above.
const _: () = assert!(std::mem::size_of::<Vertex>() == 24 && std::mem::size_of::<HallVertex>() == 32 && std::mem::size_of::<GlowVertex>() == 24);
