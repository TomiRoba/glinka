//! Draws the two places to work at and the vases. All light was computed ahead
//! of time, so a frame costs little more than looking at pictures. What lies
//! behind the wheel is drawn small and blurred, which looks like a real lens
//! and spares slow phones most of the work.

use crate::draw::*;
use crate::paint::{Canvas, CLAYS, FIRED, SIZE};
use crate::crowd::Crowd;
use crate::life::{Life, LifeVertex, Shapes};
use crate::nature;
use crate::rng::Rng;
use crate::room::{self, Mat, Place, Room, Skin, LIGHTMAP, RANGE};
use crate::vase::{self, Mesh, Vase, Vertex};
use glam::{vec2, vec3, Mat3, Mat4, Vec3};
use glow::HasContext;
use std::f32::consts::{PI, TAU};

const ROOM_V: &str = "
attribute vec3 aP; attribute vec4 aN; attribute vec2 aT; attribute vec2 aM; attribute vec4 aC;
uniform mat4 uVP; uniform float uSnow;
varying vec2 vT; varying vec2 vM; varying vec4 vC; varying float vS;
#ifdef HQ
varying vec3 vP; varying vec3 vN;
#endif
void main() {
  gl_Position = uVP * vec4(aP, 1.0);
  vT = aT; vM = aM; vC = aC;
  /* Snow lies on whatever faces the sky. */
  vS = uSnow * smoothstep(0.55, 0.9, aN.y);
#ifdef HQ
  vP = aP; vN = aN.xyz;
#endif
}";

const TONE: &str = "
uniform vec3 uExp;
vec3 tone(vec3 c) { c *= uExp; return (c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14); }
vec3 show(vec3 c) { return sqrt(clamp(tone(c), 0.0, 1.0)); }
vec3 open(vec3 c) { return c * c * RANGE; }
";

/// The painted forest in another time of the year. `lie` is 1 for the ground.
const SEASON: &str = "
uniform vec4 uSeason; /* snow, autumn, clouds, how bright the place is */
vec3 season(vec3 c, float lie) {
  float l = dot(c, vec3(0.3, 0.6, 0.1));
  float green = clamp((c.g * 1.06 - max(c.r, c.b)) / (c.g + 0.0005) * 4.0, 0.0, 1.0);
  c = mix(c, l * vec3(1.75, 0.86, 0.20), uSeason.y * green * mix(0.42, 0.72, lie));
  float k = smoothstep(0.10, 1.1, l / uSeason.w);
  return mix(c, (l * 1.5 + uSeason.w * 0.75) * vec3(0.92, 0.98, 1.10), uSeason.x * mix(0.80 * k, 0.90, lie));
}
";

const ROOM_F: &str = "
varying vec2 vT; varying vec2 vM; varying vec4 vC; varying float vS;
uniform sampler2D uMap; uniform sampler2D uTile; uniform float uOpen; uniform vec3 uWarm;
#ifdef HQ
varying vec3 vP; varying vec3 vN;
uniform vec3 uEye; uniform samplerCube uEnv; uniform vec3 uLo; uniform vec3 uHi; uniform vec3 uProbe;
#endif
void main() {
  vec3 l = open(texture2D(uMap, vM).rgb);
#ifdef GROUND
  /* The painted ground as it was seen from one place, in the shade of what stands on it. */
  vec3 w = normalize(vP - GROUND);
  vec2 a = vec2(atan(w.x, -w.z) / WIDE * 0.5 + 0.5, (asin(clamp(w.y, -1.0, 1.0)) - HIGH) / (LOW - HIGH));
  vec3 g = open(texture2D(uTile, a).rgb) * (0.42 + 0.68 * smoothstep(0.0, uOpen, dot(l, vec3(0.3, 0.6, 0.1))));
  gl_FragColor = vec4(show(season(g + uWarm * l, 1.0)), 1.0);
}
#else
  vec4 d = texture2D(uTile, vT);
  vec3 c = mix(vC.rgb * vC.rgb * d.b * 1.28, vec3(0.80, 0.86, 0.94) * (0.86 + 0.18 * d.b), vS * smoothstep(0.20, 0.42, d.b + vS * 0.2)) * l;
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
}
#endif";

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
uniform sampler2D uPaint; uniform sampler2D uRough; uniform sampler2D uCut; uniform float uCarve; uniform samplerCube uSoft; uniform samplerCube uEnv;
uniform vec3 uEye; uniform vec3 uClay; uniform vec4 uFlat; uniform vec3 uSun; uniform vec3 uSunDir; uniform vec3 uFill;
uniform vec4 uFinish; /* gloss, metal, crackle, speckle */
uniform float uPearl; uniform float uWet; uniform float uPrint; uniform vec2 uGrain; uniform vec3 uGlow; uniform vec4 uKiln; uniform float uGhost; uniform float uMica; uniform vec2 uFront;
void main() {
  vec4 g = texture2D(uRough, vU * uGrain);
  vec4 h = texture2D(uRough, vU * uGrain * vec2(2.7, 0.31));
  vec4 p = texture2D(uPaint, vU);
  p = mix(p, vec4(uFlat.rgb, 1.0), uFlat.a);
  /* Colour climbs up with an uneven soft edge. */
  float glaze = p.a * (1.0 - uPrint) * smoothstep(0.0, 1.0, (uFront.x - vP.y) * uFront.y + (g.a - 0.5) * 0.6);
  vec3 c = mix(uClay * (0.86 + 0.28 * g.a), p.rgb * p.rgb, glaze);
  c = mix(c, c * 0.45, glaze * uFinish.z * smoothstep(0.35, 0.75, g.b));
  c = mix(c, c * 0.35, glaze * uFinish.w * smoothstep(0.72, 0.80, h.a));
  /* Glaze gathers in what was carved and is thin on the edges. */
  vec4 q = texture2D(uCut, vU) * uCarve;
  /* Where it is deep and an edge at once, gold has been poured in; deeper than any carving is a crack. */
  float gold = smoothstep(0.35, 0.75, min(q.a, q.b));
  q.ba *= 1.0 - gold;
  c *= 1.0 - q.b * mix(0.42, 0.62, glaze);
  c *= 1.0 - 0.94 * smoothstep(0.82, 0.98, q.b);
  c = mix(c, mix(c * 1.12 + 0.02, uClay * 1.1, 0.35 * glaze), q.a * 0.55);
  c = mix(c, vec3(1.25, 0.72, 0.17), gold);
  vec3 n = normalize(vN.xyz);
  vec3 v = normalize(vP - uEye);
  if (dot(n, v) > 0.0) n = -n;
  vec3 t = normalize(cross(vec3(0.0, 1.0, 0.001), n));
  vec2 e = (g.rg - 0.5) * mix(0.55, 0.05, glaze) + (h.rg - 0.5) * mix(0.55, 0.03, glaze) * uPrint;
  e += (q.rg * 255.0 - 128.0 * uCarve) / 127.0 * 1.35;
  n = normalize(n + t * e.x + cross(n, t) * e.y);
  float ao = max(vN.w, 0.0) * (1.0 - 0.45 * q.b);
  vec3 l = open(textureCube(uSoft, n).rgb) * ao;
  float s = max(dot(n, uSunDir), 0.0);
  l += uSun * s * smoothstep(0.35, 0.8, ao);
  l += uFill * (0.25 + 0.75 * max(dot(n, vec3(-0.44, 0.38, 0.81)), 0.0)) * ao;
  l = mix(l, uKiln.rgb * (0.45 + 0.55 * ao), uKiln.a);
  float shine = mix(mix(uWet, uFinish.x, glaze), 0.80, gold);
  float metal = mix(uFinish.y * glaze, 0.45, gold);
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
  /* Flakes of mica, each in its own angle. */
  if (uMica > 0.0) {
    vec4 w = texture2D(uRough, vU * vec2(11.0, 13.0) + 0.31);
    float f = fract(w.r * 9.0 + w.g * 13.0 + dot(v, vec3(5.0, 3.0, 4.0)));
    z += vec3(1.0, 0.84, 0.55) * uMica * (1.0 - glaze) * (1.0 - gold) * smoothstep(0.90, 1.0, f) * smoothstep(0.50, 0.62, w.a) * (l + o) * 1.5;
  }
  gl_FragColor = vec4(show(z), 1.0);
  if (uGhost > 0.0) gl_FragColor = vec4(show(z), 1.0) * (0.25 + 0.75 * k) * uGhost;
}";

/// Sky, clouds and stars behind the painted landscape, which moves in the wind.
const DOME_V: &str = "
attribute vec3 aP; attribute vec2 aU; attribute vec3 aC;
uniform mat4 uVP; varying vec2 vU; varying vec2 vA; varying vec3 vC;
void main() { vU = aU; vA = aP.xy; vC = aC; float c = cos(aP.y); gl_Position = uVP * vec4(vec3(sin(aP.x) * c, sin(aP.y), -cos(aP.x) * c) * 26.0 + EYE, 1.0); }";
const DOME_F: &str = "
varying vec2 vU; varying vec2 vA; varying vec3 vC;
uniform sampler2D uView; uniform sampler2D uMask; uniform sampler2D uCloud;
uniform float uTime; uniform vec3 uDark; uniform vec3 uBright; uniform vec3 uMoon; uniform float uStars; uniform float uDrift;
void main() {
  vec3 m = texture2D(uMask, vU).rgb;
  /* Whole crowns lean with the gusts, branches swing in them, leaves tremble. */
  float gust = 0.55 + 0.45 * sin(uTime * 0.37 + vU.x * 4.0);
  float a = uTime * 0.9 + vU.x * 9.0 + vU.y * 4.0;
  float b = uTime * 1.9 + vU.x * 47.0 + vU.y * 29.0;
  vec2 o = vec2(sin(a) + 0.45 * sin(b), 0.35 * sin(a * 1.3 + 1.0) + 0.35 * sin(b * 1.2)) * gust * 0.0042;
  o += vec2(sin(uTime * 5.3 + vU.x * 310.0 + vU.y * 170.0), sin(uTime * 4.7 + vU.y * 290.0)) * 0.0006;
  o *= m.g * m.g;
  vec3 l = season(open(texture2D(uView, vU + o).rgb), smoothstep(-0.02, -0.14, vA.y));
  float k = texture2D(uMask, vU + o).r;
  /* Light through moving leaves flickers softly. */
  l *= 1.0 + 0.10 * m.g * sin(b * 0.7 + 2.0) * gust;
  vec2 u = vec2(vA.x / 3.14159, vA.y / 1.0472);
  vec3 c = texture2D(uCloud, vec2(u.x + uDrift, u.y)).rgb;
  vec3 s = vC;
  if (uStars > 0.0) {
    float t = texture2D(uCloud, u).b;
    s += vec3(0.8, 0.9, 1.0) * t * t * uStars * (0.7 + 0.3 * sin(uTime * 2.0 + u.x * 900.0));
    vec2 d = (vA - uMoon.xy) * vec2(cos(vA.y), 1.0);
    float r = length(d);
    float face = 1.0 - 0.35 * texture2D(uCloud, d * 3.0 + 0.37).g;
    s = mix(s, vec3(2.3, 2.25, 2.0) * face, smoothstep(uMoon.z, uMoon.z * 0.93, r));
  }
  s = mix(s, mix(uDark, uBright, max(c.g, 0.30 * uSeason.z)), max(c.r, uSeason.z) * 0.9);
  gl_FragColor = vec4(show(mix(s, l, k)), 1.0);
}";

const FLAT_V: &str = "attribute vec2 aP; varying vec2 vU; void main() { vU = aP * 0.5 + 0.5; gl_Position = vec4(aP, 0.0, 1.0); }";
/// Fills the gaps between the samples of the blur.
const COPY_F: &str = "varying vec2 vU; uniform sampler2D uT; uniform vec2 uR; vec3 at(float x, float y) { return texture2D(uT, vU + vec2(x, y) * uR).rgb; }
void main() { gl_FragColor = vec4((at(1.9, 0.7) + at(-0.7, 1.9) + at(-1.9, -0.7) + at(0.7, -1.9)) * 0.25, 1.0); }";

/// Out of focus: a disc of samples in which bright ones weigh more.
fn blur_shader(taps: usize) -> String {
    let mut s = String::from("varying vec2 vU; uniform sampler2D uT; uniform vec2 uR; vec4 sum; void tap(vec2 o) { vec3 c = texture2D(uT, vU + o * uR).rgb; float l = dot(c, vec3(0.3, 0.6, 0.1)); float w = 0.35 + 2.4 * l * l * l * l; sum += vec4(c * w, w); } void main() { sum = vec4(0.0);");
    for i in 0..taps {
        let (r, a) = (((i as f32 + 0.5) / taps as f32).sqrt(), i as f32 * 2.399_963);
        s += &format!("tap(vec2({:.4}, {:.4}));", r * a.cos(), r * a.sin());
    }
    s + " gl_FragColor = vec4(sum.rgb / sum.a, 1.0); }"
}

const LIFE_V: &str = "
attribute vec3 aP; attribute vec4 aN; attribute vec4 aC; uniform mat4 uVP; uniform float uSnow; varying vec4 vN; varying vec3 vC; varying vec3 vP;
void main() { vN = aN; vC = mix(aC.rgb * aC.rgb, vec3(0.74, 0.82, 0.92), uSnow * smoothstep(0.62, 1.0, aN.y)); vP = aP; gl_Position = uVP * vec4(aP, 1.0); }";
const LIFE_F: &str = "
varying vec4 vN; varying vec3 vC; varying vec3 vP;
uniform samplerCube uSoft; uniform vec3 uSun; uniform vec3 uSunDir; uniform vec3 uEye;
void main() {
  vec3 n = normalize(vN.xyz);
  vec3 v = normalize(vP - uEye);
  if (dot(n, v) > 0.0) n = -n;
  float s = dot(n, uSunDir);
  vec3 l = open(textureCube(uSoft, n).rgb) + uSun * max(s, 0.0);
  /* Light through fur, wings and leaves. */
  float k = 1.0 + dot(n, v);
  l += uSun * (0.35 * k * k * max(dot(v, uSunDir) * 0.5 + 0.5, 0.0) + max(-s, 0.0) * vN.w);
  gl_FragColor = vec4(show(vC * (l * (1.0 - 0.5 * vN.w) + vN.w * 0.9)), 1.0);
}";

/// Fur in thin layers above the skin: each hair is a dot which gets smaller towards its tip.
const FUR_V: &str = "
attribute vec3 aP; attribute vec4 aN; attribute vec4 aC; attribute vec2 aT; uniform mat4 uVP; uniform float uLayer; uniform vec3 uComb;
varying vec4 vN; varying vec3 vC; varying vec3 vP; varying vec3 vT;
void main() {
  vN = vec4(aN.xyz, uLayer > 0.0 ? 0.0 : aN.w); vC = aC.rgb * aC.rgb; vT = vec3(aT * 620.0, aC.a);
  vP = aP + (normalize(aN.xyz) * uLayer + uComb * uLayer * uLayer) * aC.a * 0.021;
  gl_Position = uVP * vec4(vP, 1.0);
}";
const FUR_F: &str = "
varying vec4 vN; varying vec3 vC; varying vec3 vP; varying vec3 vT;
uniform samplerCube uSoft; uniform vec3 uSun; uniform vec3 uSunDir; uniform vec3 uEye; uniform float uLayer;
float hash(vec2 p) { p = fract(p * vec2(0.1031, 0.1370)); p += dot(p, p.yx + 33.33); return fract((p.x + p.y) * p.x); }
void main() {
  vec2 q = vec2(vT.x * 0.55, vT.y);
  vec2 k = floor(q);
  float h = hash(k + 57.0), a = 1.0;
  if (uLayer > 0.0) {
    if (vT.z < 0.02) discard;
    vec2 d = fract(q) - 0.5 - 0.3 * (vec2(hash(k + 11.0), hash(k + 91.0)) - 0.5);
    a = clamp((0.62 * (1.0 - uLayer / (0.35 + 0.65 * h)) + 0.10 - length(d) * 0.55) * 9.0, 0.0, 1.0);
    if (a < 0.05) discard;
  }
  vec3 n = normalize(vN.xyz);
  vec3 v = normalize(vP - uEye);
  if (dot(n, v) > 0.0) n = -n;
  float s = dot(n, uSunDir);
  float e = 1.0 + dot(n, v);
  vec3 l = open(textureCube(uSoft, n).rgb) * 1.25 + uSun * (max(s * 0.8 + 0.2, 0.0) + 0.45 * e * e * max(dot(v, uSunDir) * 0.5 + 0.5, 0.0) * uLayer);
  /* Dark between the hairs, light at their tips. */
  float deep = vT.z < 0.02 ? 1.0 : mix(0.62, 1.22, uLayer) * (0.84 + 0.32 * h);
  vec3 c = vC * deep * (l * (1.0 - 0.5 * vN.w) + vN.w * 0.9);
  /* Quiet colours: it belongs to the background. */
  c = show(mix(c, vec3(dot(c, vec3(0.3, 0.6, 0.1))), 0.22) * 0.88);
  gl_FragColor = vec4(min(c, vec3(0.80)), 1.0) * a;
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

const FOLK_F: &str = "
varying vec2 vU; varying vec4 vC; uniform sampler2D uT;
void main() { gl_FragColor = texture2D(uT, vU) * vC; }";

const LAYOUT_ROOM: [(i32, u32, bool); 5] = [(3, glow::FLOAT, false), (4, glow::BYTE, true), (2, glow::FLOAT, false), (2, glow::UNSIGNED_SHORT, true), (4, glow::UNSIGNED_BYTE, true)];
const LAYOUT_VASE: [(i32, u32, bool); 3] = [(3, glow::FLOAT, false), (4, glow::BYTE, true), (2, glow::FLOAT, false)];
const LAYOUT_LIFE: [(i32, u32, bool); 3] = [(3, glow::FLOAT, false), (4, glow::BYTE, true), (4, glow::UNSIGNED_BYTE, true)];
const LAYOUT_DOME: [(i32, u32, bool); 3] = [(3, glow::FLOAT, false), (2, glow::FLOAT, false), (3, glow::FLOAT, false)];
const LAYOUT_GLOW: [(i32, u32, bool); 3] = [(3, glow::FLOAT, false), (2, glow::FLOAT, false), (4, glow::UNSIGNED_BYTE, true)];

#[derive(Clone, Copy)]
#[repr(C)]
struct RoomVertex { p: [f32; 3], n: [i8; 4], t: [f32; 2], m: [u16; 2], c: [u8; 4] }

#[derive(Clone, Copy)]
#[repr(C)]
struct GlowVertex { p: [f32; 3], u: [f32; 2], c: [u8; 4] }

struct Time { map: glow::Texture, vase: glow::Texture, room: glow::Texture, soft: glow::Texture }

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
    /// How deep the carvings are, 1 is all of it.
    pub cut: f32,
    /// How high the colours have climbed, 1 is up to the rim.
    pub glaze: f32,
}

impl Look {
    pub const RAW: Look = Look { fired: 0.0, toast: 0.0, heat: 0.0, kiln: 0.0, print: 1.0, cut: 1.0, glaze: 1.0 };
    pub const DONE: Look = Look { fired: 2.0, toast: 1.0, heat: 0.0, kiln: 0.0, print: 0.0, cut: 1.0, glaze: 1.0 };

    /// Colour of the wall for each kind of clay.
    pub fn clay(&self, kind: u8) -> Vec3 {
        const RAW: [[[f32; 3]; 2]; CLAYS] = [
            [[0.235, 0.150, 0.105], [0.50, 0.40, 0.31]], [[0.50, 0.485, 0.45], [0.74, 0.72, 0.68]],
            [[0.050, 0.046, 0.048], [0.13, 0.125, 0.125]], [[0.27, 0.20, 0.11], [0.52, 0.44, 0.30]],
        ];
        let k = kind as usize % CLAYS;
        let [wet, dry] = RAW[k].map(Vec3::from_array);
        let done = Vec3::from_array(FIRED[k]);
        let t = self.toast;
        // From pale dough over golden brown to coal, like cookies.
        let baked = if t < 1.0 { dry.lerp(done, t) } else { done.lerp(vec3(0.05, 0.035, 0.03), (t - 1.0).min(1.0)) };
        if self.fired < 1.0 { wet.lerp(dry, self.fired) } else { dry.lerp(baked, self.fired - 1.0) }
    }
}

/// A vase on the graphics card.
pub struct Model { buffer: Buffer, parts: i32, paint: glow::Texture, cut: Option<glow::Texture>, mesh: Mesh, pub canvas: Canvas }

impl Model {
    pub fn new(gl: &Gl) -> Model {
        let paint = texture(gl, SIZE, SIZE, 4, None, Wrap::Repeat, false);
        unsafe {
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        }
        Model { buffer: Buffer::new(gl), parts: 0, paint, cut: None, mesh: Mesh::default(), canvas: Canvas::new() }
    }
    pub fn shape(&mut self, gl: &Gl, v: &Vase) {
        v.mesh(&mut self.mesh);
        self.buffer.fill(gl, &self.mesh.v, &self.mesh.i, glow::DYNAMIC_DRAW);
        self.parts = self.mesh.parts as i32;
    }
    /// The turning head, with rings and smears of old clay so that one sees it turn.
    pub fn wheel(gl: &Gl) -> Model {
        let mut m = Model::new(gl);
        vase::wheel(&mut m.mesh);
        m.buffer.fill(gl, &m.mesh.v, &m.mesh.i, glow::STATIC_DRAW);
        m.parts = m.mesh.parts as i32;
        let n = SIZE;
        let (soft, thin) = (noise(n, 8, 4, 61), noise(n, 32, 3, 62));
        for y in 0..n { for x in 0..n {
            let i = y * n + x;
            let (u, v) = (x as f32 / n as f32, y as f32 / n as f32);
            // Radius on top: 1 at the edge, 0 in the middle.
            let r = 1.0 - (v - 0.5) * 2.0;
            let mut c = [0.70, 0.66, 0.60].map(|c: f32| c * (0.92 + 0.16 * thin[i]));
            if v > 0.5 {
                let ring = ((r * 9.0).fract() - 0.5).abs();
                let line = ((0.055 - (0.5 - ring)) / 0.03).clamp(0.0, 1.0);
                c = c.map(|c| c * (1.0 - 0.42 * line));
                // Slip thrown outwards by the turning, in uneven tongues.
                let arms = soft[((r * 200.0) as usize % n) * n + (x + (r * 150.0) as usize) % n];
                let wet = ((arms - 0.40 - 0.24 * (r - 0.42).abs()) / 0.07).clamp(0.0, 1.0);
                c = [0, 1, 2].map(|k| c[k] + ([0.47, 0.34, 0.26][k] * (0.9 + 0.25 * thin[i]) - c[k]) * wet * 0.85);
                for (au, ar, s) in [(0.13f32, 0.90f32, 0.012f32), (0.63, 0.90, 0.012)] {
                    let d = (((u - au) * r * TAU * 0.5).powi(2) + ((r - ar) * 0.5).powi(2)).sqrt();
                    if d < s { c = [0.10, 0.08, 0.07]; }
                }
            } else {
                c = [0.40, 0.31, 0.25].map(|c: f32| c * (0.85 + 0.3 * soft[i]));
            }
            for k in 0..3 { m.canvas.px[i * 4 + k] = (c[k].clamp(0.0, 1.0) * 255.0) as u8; }
            m.canvas.px[i * 4 + 3] = 255;
        } }
        m.canvas.dirty = Some((0, SIZE));
        m
    }
    /// Everything about a vase at once.
    pub fn dress(&mut self, gl: &Gl, v: &Vase) {
        self.canvas.shape(v);
        self.canvas.redraw(&v.coat);
        self.canvas.carve(v);
        self.shape(gl, v);
    }
    /// For a vase which only stands there: what was needed to change it is forgotten.
    pub fn still(gl: &Gl, v: &Vase) -> Model {
        let mut m = Model::new(gl);
        m.dress(gl, v);
        m.upload(gl);
        (m.canvas, m.mesh) = (Canvas::empty(), Mesh::default());
        m
    }
    pub fn free(self, gl: &Gl) {
        unsafe {
            gl.delete_buffer(self.buffer.v);
            gl.delete_buffer(self.buffer.i);
            gl.delete_texture(self.paint);
            if let Some(t) = self.cut { gl.delete_texture(t) }
        }
    }
    pub fn upload(&mut self, gl: &Gl) {
        if self.canvas.fresh {
            self.canvas.fresh = false;
            if let Some(t) = self.cut.take() { unsafe { gl.delete_texture(t) } }
            self.cut = Some(texture(gl, SIZE, SIZE, 4, Some(&self.canvas.carved), Wrap::Repeat, true));
            unsafe { gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32); }
        }
        let Some((a, b)) = self.canvas.dirty.take() else { return };
        bind(gl, 0, Some(self.paint));
        unsafe {
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, a as i32, SIZE as i32, (b - a) as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&self.canvas.px[a * SIZE * 4..b * SIZE * 4])));
        }
    }
}

/// Everything about how to look at the room.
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
    walls: [Option<Program>; 2],
    ground: Option<Program>,
    vase: Program,
    glow: Program,
    dome: Program,
    life: Program,
    folk: Option<Program>,
    fur: Option<Program>,
    /// The portraits of all customers.
    pub faces: glow::Texture,
    /// Those who came to this auction.
    pub guests: Option<glow::Texture>,
    blur: [Option<Program>; 2],
    copy: Program,
    body: Vec<(Buffer, Skin, Place, bool)>,
    /// Which places have been built.
    built: [bool; 3],
    lights: Buffer,
    moving: Buffer,
    sphere: [Option<Buffer>; 2],
    screen: Buffer,
    wheel: Option<Model>,
    times: [[Option<Time>; 2]; 3],
    /// Landscape and its cover, wind and water, by day and by night.
    views: [Option<[glow::Texture; 2]>; 2],
    cloud: glow::Texture,
    /// The background and its blurred copy.
    far: Option<[Target; 2]>,
    tile: glow::Texture,
    rough: glow::Texture,
    plaster: glow::Texture,
    wood: glow::Texture,
    wall: glow::Texture,
    bark: glow::Texture,
    pub good: bool,
    pub night: bool,
    pub place: Place,
    pub time: f32,
    /// How far the clouds have moved.
    pub drift: f32,
    /// Colour of all light, for the hours which fly by while a vase is baked.
    pub tint: Vec3,
    pub weather: nature::Weather,
    /// The vases of the player on their places.
    kept: [Option<(Model, Vase)>; 6],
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

/// Eight by eight tiles with rounded edges and dull joints.
fn tile_texture() -> (usize, Vec<u8>) {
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
    (n, data)
}

/// Clay and plaster: small dents, cracks of glaze, grain.
fn clay_texture() -> (usize, Vec<u8>, Vec<u8>) {
    let n = 256;
    let (a, b) = (noise(n, 6, 5, 21), noise(n, 48, 2, 33));
    let crack = cells(n, 9, 4);
    let nm = normals(n, |x, y| a[y * n + x] * 5.0 + b[y * n + x] * 0.7, 1.0);
    let data: Vec<u8> = (0..n * n).flat_map(|i| {
        let c = 1.0 - ((crack[i].1 - crack[i].0) / 0.09).clamp(0.0, 1.0);
        [nm[i][0], nm[i][1], c, (a[i] * 0.5 + b[i] * 0.55).clamp(0.0, 1.0)].map(|v| (v * 255.0) as u8)
    }).collect();
    let rough = data;
    let data: Vec<u8> = (0..n * n).flat_map(|i| [0.5 + (nm[i][0] - 0.5) * 0.35, 0.5 + (nm[i][1] - 0.5) * 0.35, 0.75 + 0.05 * a[i], 0.5 + 0.5 * b[i]].map(|v| (v * 255.0) as u8)).collect();
    (n, rough, data)
}

/// Four planks side by side, each with its own grain and shade.
fn wood_texture() -> (usize, Vec<u8>) {
    let n = 512;
    let (soft, thin) = (noise(n, 8, 3, 51), noise(n, 32, 3, 52));
    let mut r = Rng::new(17);
    let plank: Vec<[f32; 3]> = (0..4).map(|_| [r.range(0.94, 1.0), r.unit(), r.range(0.0, 1.0)]).collect();
    let grain = |x: usize, y: usize| {
        let q = plank[x / 128];
        // Stretched along the plank, and bent a little by slow noise.
        let y = y + (q[1] * n as f32) as usize;
        let bend = soft[(y / 4 % n) * n + x] * 26.0;
        let fine = thin[(y / 8 % n) * n + (x * 4 + bend as usize) % n];
        let ring = (((x % 128) as f32 * 0.16 + bend * 0.9 + q[2] * 9.0).sin() * 0.5 + 0.5).powi(2);
        (fine - 0.44) * 1.1 + ring * 0.22
    };
    let gap = |x: usize, y: usize| {
        let v = (x % 128) as f32 + 0.5;
        let end = ((y + (plank[x / 128][2] * n as f32) as usize) % n) as f32 + 0.5;
        ((v.min(128.0 - v).min(end.min(n as f32 - end)) - 0.4) / 2.2).clamp(0.0, 1.0)
    };
    let nm = normals(n, |x, y| gap(x, y) * 0.9 + grain(x, y) * 0.12, 1.0);
    let data: Vec<u8> = (0..n * n).flat_map(|i| {
        let (x, y) = (i % n, i / n);
        let (g, j) = (grain(x, y), gap(x, y));
        let shade = (0.82 - 0.17 * g) * plank[x / 128][0] * (0.66 + 0.34 * j);
        [nm[i][0], nm[i][1], shade, j * (0.75 - 0.5 * g)].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8)
    }).collect();
    (n, data)
}

/// Bark of a spruce: flat scales, longer than wide.
fn bark_texture() -> (usize, Vec<u8>) {
    let n = 512;
    let (soft, thin) = (noise(n, 6, 4, 71), noise(n, 48, 3, 72));
    let scales = cells(n, 11, 73);
    let look: Vec<(f32, f32)> = (0..n * n).map(|i| {
        let q = scales[i];
        let k = ((q.1 - q.0) / 0.34).clamp(0.0, 1.0);
        let k = k * k * (3.0 - 2.0 * k);
        (k * 3.4 + thin[i] * 2.2 + soft[i] * 2.0, (0.42 + 0.40 * k) * (0.62 + 0.75 * thin[i]) * (0.80 + 0.4 * soft[i]))
    }).collect();
    let nm = normals(n, |x, y| look[y * n + x].0, 0.8);
    let data: Vec<u8> = (0..n * n).flat_map(|i| [nm[i][0], nm[i][1], look[i].1 * (1.0 + (nm[i][0] - 0.5) * 0.5 + (nm[i][1] - 0.5) * 0.5), 0.2].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8)).collect();
    (n, data)
}

/// Whitewashed bricks.
fn wall_texture() -> (usize, Vec<u8>) {
    let n = 512;
    let (soft, thin) = (noise(n, 8, 4, 91), noise(n, 64, 2, 92));
    let mut r = Rng::new(5);
    let tint: Vec<f32> = (0..64).map(|_| r.range(0.0, 1.0)).collect();
    // Height and shade.
    let look: Vec<(f32, f32)> = (0..n * n).map(|i| {
        let (x, y) = (i % n, i / n);
        let row = y / 64;
        let sx = (x + if row % 2 == 1 { 64 } else { 0 }) % n;
        let (u, v) = ((sx % 128) as f32 + 0.5, (y % 64) as f32 + 0.5);
        let e = u.min(128.0 - u).min(v.min(64.0 - v)) + (soft[i] - 0.5) * 3.0;
        let k = ((e - 2.0) / 6.0).clamp(0.0, 1.0);
        let k = k * k * (3.0 - 2.0 * k);
        (k * 2.2 + soft[i] * 1.6 + thin[i] * 0.4, 0.90 + 0.09 * k + (tint[row * 4 + sx / 128] - 0.5) * 0.035)
    }).collect();
    let nm = normals(n, |x, y| look[y * n + x].0, 0.8);
    let data: Vec<u8> = (0..n * n).flat_map(|i| [nm[i][0], nm[i][1], look[i].1 * 0.8 * (1.0 + (nm[i][0] - 0.5) * 0.35 + (nm[i][1] - 0.5) * 0.45), 0.6].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8)).collect();
    (n, data)
}

/// Clouds, their light, and stars in the last colour.
fn cloud_data() -> Vec<u8> {
    let [w, h] = nature::CLOUDS;
    let mut data: Vec<u8> = nature::clouds().iter().flat_map(|c| [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, 0]).collect();
    let mut r = Rng::new(41);
    for _ in 0..420 {
        let (x, y) = (r.below(w), r.below(h));
        data[(y * w + x) * 3 + 2] = (90.0 + 165.0 * r.unit().powi(3)) as u8;
    }
    data
}

fn cloud_texture(gl: &Gl, data: &[u8]) -> glow::Texture {
    let [w, h] = nature::CLOUDS;
    let t = texture(gl, w, h, 3, Some(data), Wrap::Repeat, true);
    unsafe { gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32); }
    t
}

impl Scene {
    pub fn new(gl: &Gl) -> Result<Scene, String> {
        // Each takes a moment, so they are made side by side.
        let (tile, clay, wood, wall, bark, cloud, faces) = std::thread::scope(|s| {
            let f = s.spawn(|| crate::draw::decode_clear(include_bytes!("../assets/faces.webp")));
            let (a, b, c, d, e) = (s.spawn(tile_texture), s.spawn(clay_texture), s.spawn(wood_texture), s.spawn(wall_texture), s.spawn(cloud_data));
            let bark = bark_texture();
            (a.join().expect("tile"), b.join().expect("clay"), c.join().expect("wood"), d.join().expect("wall"), bark, e.join().expect("cloud"), f.join().expect("faces"))
        });
        let make = |n: usize, d: &[u8]| texture(gl, n, n, 4, Some(d), Wrap::Repeat, true);
        let (tile, rough, plaster, wood, wall, bark) = (make(tile.0, &tile.1), make(clay.0, &clay.1), make(clay.0, &clay.2), make(wood.0, &wood.1), make(wall.0, &wall.1), make(bark.0, &bark.1));
        // Floors are seen at a flat angle.
        unsafe {
            if gl.supported_extensions().contains("GL_EXT_texture_filter_anisotropic") {
                for t in [tile, rough, wood, wall, bark] {
                    gl.bind_texture(glow::TEXTURE_2D, Some(t));
                    gl.tex_parameter_f32(glow::TEXTURE_2D, 0x84FE, 4.0);
                }
            }
        }

        let range = format!("#define RANGE {RANGE:.1}");
        let make = |v: &str, f: &str, a: &[&str]| Program::new(gl, &range, v, &format!("{TONE}{f}"), a);
        let mut screen = Buffer::new(gl);
        screen.fill(gl, &[[-1.0f32, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]], &[0, 1, 2, 0, 2, 3], glow::STATIC_DRAW);
        let dome = format!("{range}\n#define EYE vec3({:.3}, {:.3}, {:.3})", nature::EYE.x, nature::EYE.y, nature::EYE.z);
        Ok(Scene {
            guests: None, faces: texture(gl, faces.0, faces.1, 4, Some(&faces.2), Wrap::Clamp, false), folk: None, fur: None,
            walls: [None, None], ground: None,
            dome: Program::new(gl, &dome, DOME_V, &format!("{TONE}{SEASON}{DOME_F}"), &["aP", "aU", "aC"])?,
            life: make(LIFE_V, LIFE_F, &["aP", "aN", "aC"])?,
            copy: Program::new(gl, "", FLAT_V, COPY_F, &["aP"])?,
            blur: [None, None], built: [false; 3], moving: Buffer::new(gl), sphere: [None, None], screen, wheel: None, views: [None, None], cloud: cloud_texture(gl, &cloud), far: None,
            place: Place::Meadow, drift: 0.0, tint: Vec3::ONE, weather: Default::default(), kept: Default::default(),
            vase: make(VASE_V, VASE_F, &["aP", "aN", "aU"])?,
            glow: Program::new(gl, "", GLOW_V, GLOW_F, &["aP", "aU", "aC"])?,
            body: Vec::new(), lights: Buffer::new(gl), times: [[None, None], [None, None], [None, None]],
            tile, rough, plaster, wood, wall, bark, good: true, night: false, time: 0.0,
        })
    }

    fn build(&mut self, gl: &Gl) {
        let place = self.place;
        if std::mem::replace(&mut self.built[place as usize], true) { return }
        let room = Room::new(place);
        for (skin, near) in [Skin::Tile, Skin::Plaster, Skin::Wood, Skin::Wall, Skin::Ground, Skin::Bark].into_iter().flat_map(|s| [(s, false), (s, true)]) {
            let mut v: Vec<RoomVertex> = Vec::new();
            let mut i: Vec<u16> = Vec::new();
            for p in room.patches.iter().filter(|p| p.mat.skin() == skin && p.near == near && p.mat != Mat::Head) {
                if v.len() + p.p.len() > 65_000 {
                    let mut b = Buffer::new(gl);
                    b.fill(gl, &v, &i, glow::STATIC_DRAW);
                    self.body.push((b, skin, place, near));
                    v.clear();
                    i.clear();
                }
                let first = v.len();
                let a = p.mat.albedo();
                let k = p.mat.repeat();
                for (j, q) in p.p.iter().enumerate() {
                    let m = Room::texel(p, (j % (p.nu + 1)) as f32 / p.nu as f32, (j / (p.nu + 1)) as f32 / p.nv as f32) / LIGHTMAP as f32;
                    let n = p.n[j] * 127.0;
                    let t = if p.mat == Mat::Kiln { p.t[j] / vec2(1.5, 0.62) } else if p.mat == Mat::Wall { p.t[j] / vec2(0.96, 0.60) } else if p.mat == Mat::Plank { p.t[j] / vec2(k, 2.6) } else if p.mat == Mat::Bark { p.t[j] / 0.5 } else { p.t[j] / k };
                    v.push(RoomVertex {
                        p: q.to_array(), n: [n.x as i8, n.y as i8, n.z as i8, 0], t: t.to_array(),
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
            if i.is_empty() { continue }
            let mut b = Buffer::new(gl);
            b.fill(gl, &v, &i, glow::STATIC_DRAW);
            self.body.push((b, skin, place, near));
        }
    }

    /// Loads the light of a place by day or night, which takes a moment.
    pub fn prepare(&mut self, gl: &Gl, night: bool) {
        self.build(gl);
        let (p, k) = (self.place as usize, usize::from(night));
        macro_rules! pick { ($a:literal, $b:literal, $c:literal, $n:literal) => { [
            [include_bytes!(concat!("../assets/light/", $a, "_day", $n, ".webp")).as_slice(), include_bytes!(concat!("../assets/light/", $a, "_night", $n, ".webp")).as_slice()],
            [include_bytes!(concat!("../assets/light/", $b, "_day", $n, ".webp")).as_slice(), include_bytes!(concat!("../assets/light/", $b, "_night", $n, ".webp")).as_slice()],
            [include_bytes!(concat!("../assets/light/", $c, "_day", $n, ".webp")).as_slice(), include_bytes!(concat!("../assets/light/", $c, "_night", $n, ".webp")).as_slice()],
        ][p][k] } }
        let mut files: Vec<&'static [u8]> = Vec::new();
        let light = self.times[p][k].is_none();
        let view = self.views[k].is_none();
        if light { files.extend([pick!("meadow", "workshop", "hall", ""), pick!("meadow", "workshop", "hall", "_vase"), pick!("meadow", "workshop", "hall", "_room"), pick!("meadow", "workshop", "hall", "_soft")]); }
        if view { files.extend([[include_bytes!("../assets/light/day_view.webp").as_slice(), include_bytes!("../assets/light/night_view.webp").as_slice()][k], [include_bytes!("../assets/light/day_mask.webp").as_slice(), include_bytes!("../assets/light/night_mask.webp").as_slice()][k]]); }
        if files.is_empty() { return }
        // The large pictures are unpacked at the same time.
        let mut got: Vec<_> = std::thread::scope(|s| files.iter().map(|f| s.spawn(move || decode(f))).collect::<Vec<_>>().into_iter().map(|h| h.join().expect("light")).collect());
        if view {
            let m = got.pop().unwrap();
            let v = got.pop().unwrap();
            self.views[k] = Some([v, m].map(|t| texture(gl, t.0, t.1, 3, Some(&t.2), Wrap::Clamp, false)));
        }
        if light {
            self.times[p][k] = Some(Time {
                map: texture(gl, got[0].0, got[0].1, 3, Some(&got[0].2), Wrap::Clamp, false),
                vase: cube(gl, got[1].0, &got[1].2, true),
                room: cube(gl, got[2].0, &got[2].2, true),
                soft: cube(gl, got[3].0, &got[3].2, false),
            });
        }
    }

    fn exposure(&self) -> Vec3 {
        self.tint * if self.night { 1.05 } else { 0.62 } * (Vec3::ONE - vec3(0.34, 0.28, 0.20) * self.sky_now().grey())
    }

    /// The weather, which nobody notices in the hall.
    fn sky_now(&self) -> nature::Weather {
        if self.place == Place::Hall { Default::default() } else { self.weather }
    }
    fn season(&self, gl: &Gl, p: &Program) {
        let w = self.sky_now();
        p.v4(gl, "uSeason", [w.cover, w.gold, w.grey(), if self.night { 0.10 } else { 0.55 }]);
    }

    /// Puts the vases which are kept on their places, one in each frame.
    pub fn keep(&mut self, gl: &Gl, list: &[Option<Vase>; 6]) {
        for (have, want) in self.kept.iter_mut().zip(list) {
            if have.as_ref().map(|h| &h.1) == want.as_ref() { continue }
            if let Some((m, _)) = have.take() { m.free(gl); }
            *have = want.as_ref().map(|v| (Model::still(gl, v), v.clone()));
            return;
        }
    }

    /// Whether all of them have been put there.
    pub fn settled(&self, list: &[Option<Vase>; 6]) -> bool {
        self.kept.iter().zip(list).all(|(k, v)| k.as_ref().map(|k| &k.1) == v.as_ref())
    }

    fn shelf(&mut self, gl: &Gl, view: &View) {
        let k = match self.place { Place::Meadow => 0, Place::Workshop => 1, Place::Hall => return };
        let mut kept = std::mem::take(&mut self.kept);
        let m = view.matrix();
        for (i, (at, v)) in room::SHELF[k].into_iter().zip(&mut kept).enumerate() {
            let Some((model, v)) = v else { continue };
            // Narrow screens do not show all of them.
            let x = m.project_point3(at + Vec3::Y * 0.15).x;
            if x.abs() > 1.35 { continue }
            self.shadow(gl, view, at, v.r[0].max(0.05) * room::SHELF_SIZE, 0.55);
            // Each shows another side.
            let place = turn(at, i as f32 * 1.3 + 0.4) * Mat4::from_scale(Vec3::splat(room::SHELF_SIZE));
            self.vase(gl, view, model, v, &Look::DONE, place, [1.0; 2], 0.0);
        }
        self.kept = kept;
    }

    /// The pictures of the kept vases, side by side: four in a row.
    pub fn portraits(&mut self, gl: &Gl, to: &Target) {
        let mut kept = std::mem::take(&mut self.kept);
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(to.fbo));
            gl.viewport(0, 0, to.w, to.h);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
        let n = to.w / 4;
        for (i, k) in kept.iter_mut().enumerate() {
            let Some((m, v)) = k else { continue };
            unsafe { gl.viewport(i as i32 % 4 * n, i as i32 / 4 * n, n, n) };
            let tall = v.foot() + v.height;
            let mid = room::TABLE + tall * 0.5;
            let view = View { eye: vec3(0.0, mid + 0.25, 1.75 * (tall / 0.60).max(0.85)), at: vec3(0.0, mid, 0.0), fov: 0.42, aspect: 1.0, shift: [0.0; 2] };
            self.vase(gl, &view, m, v, &Look::DONE, turn(vec3(0.0, room::TABLE, 0.0), 0.3), [1.0; 2], 0.0);
        }
        self.kept = kept;
        to.smooth(gl);
    }

    /// Rain, snow: behind everything else, or right behind the wheel.
    fn falling(&mut self, gl: &Gl, view: &View, near: bool) {
        let w = self.sky_now();
        if w.grey() < 0.02 || near && self.place != Place::Meadow { return }
        let side = (view.at - view.eye).normalize().cross(Vec3::Y).normalize();
        let up = side.cross((view.at - view.eye).normalize());
        // From the workshop one sees it through the window.
        let (z0, deep) = if self.place == Place::Workshop { (room::BACK - 0.5, 3.0) } else if near { (-0.42, 0.55) } else { (-1.0, 4.5) };
        let light = if self.night { vec3(0.20, 0.21, 0.24) } else { vec3(0.78, 0.82, 0.88) } * self.tint.max_element().min(1.0);
        let t = self.time;
        let mut q = Vec::new();
        let mut r = Rng::new(if near { 71 } else { 72 });
        let full = if near { 60.0 } else { 420.0 } * if self.good { 1.0 } else { 0.42 };
        let wind = 0.10 + 0.07 * (t * 0.13).sin();
        for _ in 0..(full * w.snow) as usize {
            let (a, b, c, v) = (r.unit(), r.unit(), r.unit(), r.range(0.75, 1.3));
            let k = (t * 0.115 * v + b).fract();
            let p = vec3(-3.6 + 7.2 * (a + wind * 0.25 * k).fract() + 0.10 * (t * 0.8 * v + a * 40.0).sin(), 3.5 - 3.6 * k, z0 - deep * c);
            let s = if near { 0.007 + 0.007 * r.unit() } else { 0.020 + 0.018 * r.unit() };
            let c = [light.x, light.y, light.z, 0.85].map(|v| (v * 235.0) as u8);
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] { q.push(GlowVertex { p: (p + side * x * s + up * y * s).to_array(), u: [x, y], c }); }
        }
        for _ in 0..(full * 1.1 * w.rain) as usize {
            let (a, b, c, v) = (r.unit(), r.unit(), r.unit(), r.range(0.9, 1.2));
            let k = (t * 1.25 * v + b).fract();
            let d = vec3(-wind * 0.55, 1.0, 0.0) * 0.20;
            let p = vec3(-3.4 + 6.8 * a + 3.6 * wind * 0.55 * k, 3.6 - 3.8 * k, z0 - deep * c);
            let far = 1.0 + (view.eye - p).length() * 0.35;
            let h = side * if near { 0.0016 } else { 0.0042 } * far;
            let c = [light.x, light.y, light.z, 0.55].map(|v| (v * if near { 150.0 } else { 175.0 }) as u8);
            for (o, u) in [(p - h, [-1.0, 2.0]), (p + h, [1.0, 2.0]), (p + h + d, [1.0, 4.0]), (p - h + d, [-1.0, 4.0])] { q.push(GlowVertex { p: o.to_array(), u, c }); }
        }
        self.glows(gl, view, &q, false);
    }

    /// Where the light comes from and how strong it is.
    fn sun(&self) -> (Vec3, Vec3) {
        let (dir, sun) = self.clear_sun();
        (dir, sun * (1.0 - 0.72 * self.sky_now().grey()))
    }
    fn clear_sun(&self) -> (Vec3, Vec3) {
        match (self.place, self.night) {
            (Place::Meadow, false) => (nature::SUN.normalize(), nature::SUN_COLOR * 0.72),
            (Place::Meadow, true) => (vec3(-0.35, 0.62, -0.70).normalize(), vec3(0.62, 0.42, 0.22)),
            (Place::Workshop, false) => (room::SUN.normalize(), room::SUN_COLOR * 0.5),
            // The chandelier in front of the vase.
            (Place::Hall, _) => (vec3(-0.35, 0.80, 0.55).normalize(), if self.night { vec3(0.85, 0.56, 0.30) } else { vec3(2.1, 1.75, 1.3) }),
            _ => (vec3(0.75, 0.55, -0.6).normalize(), vec3(0.55, 0.32, 0.14)),
        }
    }

    fn sky(&mut self, gl: &Gl, view: &View) {
        let k = usize::from(self.night);
        if self.sphere[k].is_none() {
            let (n, m) = (40usize, 26usize);
            let (lo, hi) = (nature::LOW, nature::HIGH + 0.35);
            let mut v: Vec<[f32; 8]> = Vec::new();
            for y in 0..=m { for x in 0..=n {
                let (az, el) = ((x as f32 / n as f32 * 2.0 - 1.0) * nature::WIDE * 1.25, lo + (hi - lo) * y as f32 / m as f32);
                let c = nature::sky(nature::direction(az, el), self.night);
                v.push([az, el, 0.0, az / nature::WIDE * 0.5 + 0.5, (el - nature::HIGH) / (nature::LOW - nature::HIGH), c.x, c.y, c.z]);
            } }
            let w = n as u16 + 1;
            let i: Vec<u16> = (0..m as u16).flat_map(|y| (0..n as u16).flat_map(move |x| { let k = y * w + x; [k, k + 1, k + w + 1, k, k + w + 1, k + w] })).collect();
            let mut b = Buffer::new(gl);
            b.fill(gl, &v, &i, glow::STATIC_DRAW);
            self.sphere[k] = Some(b);
        }
        let [v, m] = self.views[k].unwrap();
        let p = &self.dome;
        p.bind(gl);
        p.m(gl, "uVP", &view.matrix());
        p.v3(gl, "uExp", self.exposure());
        p.f(gl, "uTime", self.time);
        p.f(gl, "uDrift", self.drift.fract());
        self.season(gl, p);
        p.v3(gl, "uDark", nature::cloud_color(0.0, self.night));
        p.v3(gl, "uBright", nature::cloud_color(1.0, self.night));
        let (a, e) = nature::angles(nature::MOON.normalize());
        p.v3(gl, "uMoon", [a, e, 0.026]);
        p.f(gl, "uStars", if self.night { 1.6 } else { 0.0 });
        for (i, (n, t)) in [("uView", v), ("uMask", m), ("uCloud", self.cloud)].into_iter().enumerate() {
            p.i(gl, n, i as i32);
            bind(gl, i as u32, Some(t));
        }
        let b = self.sphere[k].as_ref().unwrap();
        b.bind(gl, &LAYOUT_DOME);
        b.draw(gl, 0, b.count);
    }

    fn solid(&mut self, gl: &Gl, view: &View, near: bool) {
        let kind = usize::from(self.good);
        if self.walls[kind].is_none() {
            let d = format!("#define RANGE {RANGE:.1}\n{}", if self.good { "#define HQ" } else { "" });
            self.walls[kind] = Some(Program::new(gl, &d, ROOM_V, &format!("{TONE}{SEASON}{ROOM_F}"), &["aP", "aN", "aT", "aM", "aC"]).unwrap_or_else(|e| panic!("{e}")));
        }
        let t = self.times[self.place as usize][usize::from(self.night)].as_ref().unwrap();
        // Outdoors the reflected surroundings are far away.
        let (lo, hi) = if self.place == Place::Meadow { (vec3(-40.0, 0.0, -40.0), vec3(40.0, 40.0, 40.0)) } else if self.place == Place::Hall { (vec3(-room::HALF, 0.0, room::HALL_BACK), vec3(room::HALF, room::HALL_TOP, room::FRONT)) } else { (vec3(-room::HALF, 0.0, room::BACK), vec3(room::HALF, room::TOP, room::FRONT)) };
        let p = self.walls[kind].as_ref().unwrap();
        p.bind(gl);
        p.m(gl, "uVP", &view.matrix());
        p.v3(gl, "uExp", self.exposure());
        p.v3(gl, "uEye", view.eye);
        p.v3(gl, "uLo", lo);
        p.v3(gl, "uHi", hi);
        p.v3(gl, "uProbe", room::VIEW_ROOM);
        p.f(gl, "uSnow", if near || self.place != Place::Meadow { 0.0 } else { self.weather.cover });
        for (n, i) in [("uMap", 0), ("uTile", 1), ("uEnv", 3)] { p.i(gl, n, i); }
        bind(gl, 0, Some(t.map));
        bind_cube(gl, 3, Some(t.room));
        for (b, skin, place, front) in &self.body {
            if *place != self.place || *front != near { continue }
            bind(gl, 1, Some(match skin { Skin::Tile => self.tile, Skin::Plaster => self.plaster, Skin::Wood => self.wood, Skin::Wall => self.wall, Skin::Bark => self.bark, Skin::Ground => continue }));
            b.bind(gl, &LAYOUT_ROOM);
            b.draw(gl, 0, b.count);
        }
        if near || self.place != Place::Meadow { return }
        if self.ground.is_none() {
            let e = nature::EYE;
            let d = format!("#define RANGE {RANGE:.1}\n#define HQ\n#define GROUND vec3({:.3}, {:.3}, {:.3})\n#define WIDE {:.4}\n#define HIGH {:.4}\n#define LOW ({:.4})", e.x, e.y, e.z, nature::WIDE, nature::HIGH, nature::LOW);
            self.ground = Some(Program::new(gl, &d, ROOM_V, &format!("{TONE}{SEASON}{ROOM_F}"), &["aP", "aN", "aT", "aM", "aC"]).unwrap_or_else(|e| panic!("{e}")));
        }
        let p = self.ground.as_ref().unwrap();
        p.bind(gl);
        p.m(gl, "uVP", &view.matrix());
        p.v3(gl, "uExp", self.exposure());
        p.i(gl, "uMap", 0);
        p.i(gl, "uTile", 1);
        self.season(gl, p);
        // Light where nothing stands in the way; at night the bulbs add theirs.
        p.f(gl, "uOpen", if self.night { 0.30 } else { 0.90 });
        p.v3(gl, "uWarm", if self.night { vec3(0.085, 0.080, 0.032) } else { Vec3::ZERO });
        bind(gl, 1, Some(self.views[usize::from(self.night)].unwrap()[0]));
        for (b, skin, place, _) in &self.body {
            if *place != self.place || *skin != Skin::Ground { continue }
            b.bind(gl, &LAYOUT_ROOM);
            b.draw(gl, 0, b.count);
        }
    }

    fn living(&mut self, gl: &Gl, view: &View, shapes: &Shapes, snow: f32) {
        let (dir, sun) = self.sun();
        self.moving.fill(gl, &shapes.v, &shapes.i, glow::DYNAMIC_DRAW);
        let t = self.times[self.place as usize][usize::from(self.night)].as_ref().unwrap();
        let p = &self.life;
        p.bind(gl);
        p.m(gl, "uVP", &view.matrix());
        p.v3(gl, "uExp", self.exposure());
        p.v3(gl, "uEye", view.eye);
        p.v3(gl, "uSunDir", dir);
        p.v3(gl, "uSun", sun * if self.night { 0.35 } else if self.place != Place::Meadow { 0.22 } else { 0.8 });
        p.f(gl, "uSnow", snow);
        p.i(gl, "uSoft", 2);
        bind_cube(gl, 2, Some(t.soft));
        self.moving.bind(gl, &LAYOUT_LIFE);
        self.moving.draw(gl, 0, self.moving.count);
    }

    /// The cat, layer by layer.
    pub fn furry(&mut self, gl: &Gl, view: &View, b: &Shapes, comb: Vec3) {
        #[derive(Clone, Copy)]
        #[repr(C)]
        struct V(LifeVertex, [f32; 2]);
        let v: Vec<V> = b.v.iter().enumerate().map(|(i, v)| V(*v, b.skin.get(i).copied().unwrap_or_default())).collect();
        self.moving.fill(gl, &v, &b.i, glow::DYNAMIC_DRAW);
        if self.fur.is_none() { self.fur = Some(Program::new(gl, &format!("#define RANGE {RANGE:.1}"), FUR_V, &format!("{TONE}{FUR_F}"), &["aP", "aN", "aC", "aT"]).unwrap_or_else(|e| panic!("{e}"))); }
        let (dir, sun) = self.sun();
        let t = self.times[self.place as usize][usize::from(self.night)].as_ref().unwrap();
        let p = self.fur.as_ref().unwrap();
        p.bind(gl);
        p.m(gl, "uVP", &view.matrix());
        p.v3(gl, "uExp", self.exposure());
        p.v3(gl, "uEye", view.eye);
        p.v3(gl, "uSunDir", dir);
        p.v3(gl, "uSun", sun * if self.night { 0.35 } else if self.place != Place::Meadow { 0.22 } else { 0.8 });
        p.v3(gl, "uComb", comb);
        p.i(gl, "uSoft", 2);
        bind_cube(gl, 2, Some(t.soft));
        self.moving.bind(gl, &[LAYOUT_LIFE[0], LAYOUT_LIFE[1], LAYOUT_LIFE[2], (2, glow::FLOAT, false)]);
        // Far away and out of focus, a few layers are enough.
        let n = if self.good { 6 } else { 3 };
        for k in 0..=n {
            p.f(gl, "uLayer", k as f32 / n as f32 * 0.96);
            if k == 1 { unsafe { gl.enable(glow::BLEND); gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA); } }
            self.moving.draw(gl, 0, self.moving.count);
        }
        unsafe { gl.disable(glow::BLEND) };
    }

    /// The rows of the auction, from the back to the front.
    fn public(&mut self, gl: &Gl, view: &View, crowd: &mut Crowd) {
        let m = view.matrix();
        let light = if self.night { vec3(0.98, 0.84, 0.68) } else { vec3(1.0, 0.96, 0.90) };
        let half = (view.fov * 0.5).tan();
        crowd.build(view.eye, view.at, if view.aspect < 0.72 { half * 0.72 } else { half * view.aspect }, light * self.tint);
        if self.folk.is_none() { self.folk = Some(Program::new(gl, "", GLOW_V, FOLK_F, &["aP", "aU", "aC"]).unwrap_or_else(|e| panic!("{e}"))); }
        for r in 0..3 {
            let v = &crowd.folk[r];
            let i: Vec<u16> = (0..v.len() as u16 / 4).flat_map(|k| [0, 1, 2, 0, 2, 3].map(|j| k * 4 + j)).collect();
            self.moving.fill(gl, v, &i, glow::DYNAMIC_DRAW);
            let p = self.folk.as_ref().unwrap();
            p.bind(gl);
            p.m(gl, "uVP", &m);
            p.i(gl, "uT", 0);
            bind(gl, 0, self.guests.or(Some(self.faces)));
            self.moving.bind(gl, &LAYOUT_GLOW);
            unsafe {
                gl.depth_mask(false);
                gl.enable(glow::BLEND);
                gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            }
            self.moving.draw(gl, 0, self.moving.count);
            unsafe {
                gl.disable(glow::BLEND);
                gl.depth_mask(true);
            }
            self.living(gl, view, &crowd.rails[r], 0.0);
        }
    }

    /// Everything around the vase. `soft` is how far it is out of focus.
    pub fn draw(&mut self, gl: &Gl, view: &View, size: (i32, i32), to: Option<glow::Framebuffer>, life: &mut Life, crowd: &mut Crowd, soft: f32) {
        self.prepare(gl, self.night);
        life.build(self.place, self.night, self.time / 60.0);
        // Half as large, on slow phones a third.
        let k = if self.good { 0.5 } else { 0.36 };
        let (w, h) = (((size.0 as f32 * k) as i32).clamp(16, 1400), ((size.1 as f32 * k) as i32).clamp(16, 1400));
        if self.far.as_ref().is_none_or(|f| (f[0].w, f[0].h) != (w, h)) {
            if let Some(f) = self.far.take() { f.iter().for_each(|t| t.free(gl)); }
            self.far = Target::new(gl, w, h).zip(Target::new(gl, w, h)).map(|(a, b)| [a, b]);
        }
        let into = self.far.as_ref().map(|f| [(f[0].fbo, f[0].t), (f[1].fbo, f[1].t)]);
        unsafe {
            if let Some(f) = into {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(f[0].0));
                gl.viewport(0, 0, w, h);
                gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            }
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.depth_mask(true);
            gl.disable(glow::BLEND);
            gl.disable(glow::CULL_FACE);
        }
        if self.place != Place::Hall {
            self.sky(gl, view);
            unsafe { gl.clear(glow::DEPTH_BUFFER_BIT) };
        }
        self.solid(gl, view, false);
        if let Some(at) = life.shadow(self.place).filter(|_| self.place != Place::Hall) { self.shadow(gl, view, at, 0.10, 0.5); }
        self.shelf(gl, view);
        let snow = if self.place == Place::Meadow { self.weather.cover * 0.8 } else { 0.0 };
        self.living(gl, view, &life.shapes, snow);
        if !life.body.i.is_empty() { self.furry(gl, view, &life.body, life.comb()); }
        self.falling(gl, view, false);
        self.haze(gl, view);
        if let Some(f) = into {
            let q = usize::from(self.good);
            if self.blur[q].is_none() { self.blur[q] = Some(Program::new(gl, "", FLAT_V, &blur_shader([9, 18][q]), &["aP"]).unwrap_or_else(|e| panic!("{e}"))); }
            unsafe {
                gl.disable(glow::DEPTH_TEST);
                gl.depth_mask(false);
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(f[1].0));
            }
            self.screen.bind(gl, &[(2, glow::FLOAT, false)]);
            let p = self.blur[q].as_ref().unwrap();
            p.bind(gl);
            p.i(gl, "uT", 0);
            // The same on every screen: a part of its shorter side.
            let r = soft * 0.0105 * (size.0.min(size.1)) as f32;
            p.v2(gl, "uR", [r / size.0 as f32, r / size.1 as f32]);
            bind(gl, 0, Some(f[0].1));
            self.screen.draw(gl, 0, 6);
            unsafe {
                gl.bind_framebuffer(glow::FRAMEBUFFER, to);
                gl.viewport(0, 0, size.0, size.1);
            }
            self.copy.bind(gl);
            self.copy.i(gl, "uT", 0);
            self.copy.v2(gl, "uR", [1.0 / w as f32, 1.0 / h as f32]);
            bind(gl, 0, Some(f[1].1));
            self.screen.draw(gl, 0, 6);
            unsafe {
                gl.enable(glow::DEPTH_TEST);
                gl.depth_mask(true);
            }
        }
        self.falling(gl, view, true);
        if crowd.here() && self.place == Place::Hall { self.public(gl, view, crowd); }
        self.solid(gl, view, true);
    }

    /// The head of the wheel under the vase.
    pub fn turning(&mut self, gl: &Gl, view: &View, angle: f32) {
        let mut m = self.wheel.take().unwrap_or_else(|| Model::wheel(gl));
        let v = Vase { coat: crate::paint::Coat { base: Some(crate::paint::Hue::new(0)), finish: 0, ..Default::default() }, ..Vase::lump() };
        self.vase(gl, view, &mut m, &v, &Look::DONE, turn(vec3(0.0, room::HEAD, 0.0), angle), [1.0; 2], 0.0);
        self.wheel = Some(m);
    }

    /// Soft shadow of the vase on its table.
    pub fn shadow(&mut self, gl: &Gl, view: &View, at: Vec3, r: f32, strength: f32) {
        let a = (strength * 255.0) as u8;
        let mut q = Vec::new();
        let y = at.y + 0.0025;
        for (dx, dz, w, l, k) in [(0.0, 0.0, 1.35, 1.35, 1.0), (0.32, 0.09, 1.35, 1.9, 0.75)] {
            let c = [0, 0, 0, (a as f32 * k) as u8];
            // The longer one points away from the sun.
            let d = self.sun().0;
            let u = vec3(-d.x, 0.0, -d.z).normalize();
            let v = vec3(-u.z, 0.0, u.x);
            let m = vec3(at.x, y, at.z) + u * (dx + dz * 0.3) * r;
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
        let t = self.time;
        let w = if self.place == Place::Hall { Default::default() } else { self.weather };
        let clear = 1.0 - 0.85 * w.grey();
        let dim = clear * self.tint.max_element().min(1.0);
        match (self.place, self.night) {
            (Place::Hall, night) => {
                let k = if night { 1.0 } else { 0.55 };
                for (g, r) in room::globes() { spot(g, r * 4.0, [0.26 * k, 0.17 * k, 0.08 * k]); }
                spot(vec3(0.0, 2.68, -2.2), 1.5, [0.13 * k, 0.085 * k, 0.04 * k]);
                let mut r = Rng::new(9);
                for i in 0..if self.good { 22 } else { 8 } {
                    let (a, b, c) = (r.unit(), r.unit(), r.unit());
                    let p = vec3(-2.0 + 4.0 * (a + t * 0.012 * (0.3 + b)).fract(), 1.6 + 1.6 * (b + (t * 0.05 + i as f32).sin() * 0.05), -3.8 + 3.0 * c);
                    let k = 0.08 + 0.16 * (t * 0.6 + i as f32 * 2.0).sin().max(0.0);
                    spot(p, 0.011, [k, k * 0.92, k * 0.7]);
                }
            }
            (Place::Workshop, true) => for g in room::LAMPS { spot(g - Vec3::Y * 0.03, 0.6, [0.42, 0.25, 0.10]); },
            (Place::Meadow, true) => {
                for (i, g) in room::bulbs().enumerate() { let k = 1.0 + 0.12 * (t * 1.7 + i as f32 * 2.3).sin(); spot(g, 0.17, [0.75 * k, 0.45 * k, 0.17 * k]); spot(g, 0.60, [0.085 * k, 0.048 * k, 0.018 * k]); }
                // Fireflies over the grass.
                let mut r = Rng::new(15);
                for i in 0..(44.0 * w.warm * (1.0 - w.rain)) as usize {
                    let (a, b, c, d) = (r.unit(), r.unit(), r.unit(), r.unit() * TAU);
                    let p = vec3(-3.4 + 6.8 * a + 0.5 * (t * 0.23 + d).sin(), 0.35 + 1.0 * b + 0.18 * (t * 0.41 + d * 2.0).sin(), -2.1 - 3.6 * c + 0.4 * (t * 0.17 + d).cos());
                    let k = ((t * (0.5 + 0.3 * a) + d).sin() * 1.6 - 0.35 + 0.1 * (i % 3) as f32).clamp(0.0, 1.0);
                    if k > 0.0 { spot(p, 0.030, [0.75 * k, 0.95 * k, 0.28 * k]); spot(p, 0.13, [0.10 * k, 0.14 * k, 0.03 * k]); }
                }
            }
            (Place::Meadow, false) => {
                // The low sun behind the trees, and seeds which float in its light.
                spot(vec3(-6.4, 4.6, -7.0), 7.5, [0.17 * dim, 0.125 * dim, 0.06 * dim]);
                let mut r = Rng::new(9);
                for i in 0..if self.good { 34 } else { 14 } {
                    let (a, b, c) = (r.unit(), r.unit(), r.unit());
                    let p = vec3(-2.6 + 5.4 * (a + t * 0.012 * (0.5 + b)).fract(), 0.7 + 1.7 * (b + 0.10 * (t * 0.21 + i as f32).sin()), -0.9 - 3.4 * c);
                    let k = clear * 0.14 + clear * 0.30 * (t * 0.7 + i as f32 * 2.0).sin().max(0.0);
                    spot(p, 0.014, [k, k * 0.95, k * 0.72]);
                }
            }
            (Place::Workshop, false) => {
                spot(vec3(-1.0, 1.75, room::BACK), 1.3, [0.12, 0.11, 0.08]);
                // Dust, and steam over the cup on the bench.
                let mut r = Rng::new(9);
                for i in 0..if self.good { 34 } else { 12 } {
                    let (a, b, c) = (r.unit(), r.unit(), r.unit());
                    let p = vec3(-2.2 + 4.0 * (a + t * 0.02 * (0.3 + b)).fract(), 0.7 + 1.8 * (b + (t * 0.05 + i as f32).sin() * 0.05), -2.8 + 3.9 * c);
                    let k = 0.10 + 0.22 * (t * 0.6 + i as f32 * 2.0).sin().max(0.0);
                    spot(p, 0.011, [k, k * 0.95, k * 0.8]);
                }
                for i in 0..7 {
                    let k = (t * 0.17 + i as f32 / 7.0).fract();
                    let a = 0.055 * (k * PI).sin();
                    spot(vec3(0.46 + 0.03 * (t * 0.8 + k * 6.0).sin() * k, 1.05 + 0.34 * k, room::BACK + 0.26), 0.035 + 0.07 * k, [a, a, a]);
                }
                if self.good {
                    // Clouds pass before the sun now and then.
                    let sun = clear * (0.75 + 0.25 * (t * 0.11).sin());
                    let d = -room::SUN.normalize();
                    let [mid, half, tall] = room::WINDOW;
                    for z in room::WINDOWS {
                        for s in 0..5 {
                            let o = (s as f32 / 4.0 - 0.5) * half * 1.6;
                            let top = vec3(-room::HALF + 0.05, mid, z + o);
                            let c = [0.050, 0.044, 0.032, 0.0].map(|v: f32| (v * sun * 255.0) as u8);
                            for (h, l) in [(-1.0, 0.0), (1.0, 0.0), (1.0, 4.6), (-1.0, 4.6)] {
                                q.push(GlowVertex { p: (top + Vec3::Y * h * tall * 0.9 + d * l).to_array(), u: [h, 2.0 + l / 4.6 * 2.0], c });
                            }
                        }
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
        let t = self.times[self.place as usize][usize::from(self.night)].as_ref().unwrap();
        let (dir, sun) = self.sun();
        let p = &self.vase;
        p.bind(gl);
        for (i, n) in ["uPaint", "uRough"].into_iter().enumerate() { p.i(gl, n, i as i32); }
        p.i(gl, "uSoft", 2);
        p.i(gl, "uEnv", 3);
        bind(gl, 0, Some(m.paint));
        bind(gl, 1, Some(self.rough));
        p.i(gl, "uCut", 4);
        bind(gl, 4, m.cut);
        bind_cube(gl, 2, Some(t.soft));
        bind_cube(gl, 3, Some(t.vase));
        p.f(gl, "uCarve", look.cut);
        let tall = v.foot() + v.height + 0.05;
        p.v2(gl, "uFront", if look.glaze < 1.0 { [at.w_axis.y - 0.06 + (tall + 0.22) * look.glaze, 9.0] } else { [50.0, 1.0] });
        p.m(gl, "uVP", &view.matrix());
        p.m(gl, "uM", &at);
        p.v4(gl, "uSquash", [squash[0], squash[1], 0.0, 0.0]);
        // Its colours stay easy to see in any weather.
        let grey = 1.0 - 0.10 * self.sky_now().grey();
        p.v3(gl, "uExp", self.tint * if self.night { 1.05 * 1.15 } else { 0.62 } * grey);
        p.v3(gl, "uEye", view.eye);
        p.v3(gl, "uClay", look.clay(v.clay));
        let clay = v.clay as usize % CLAYS;
        p.f(gl, "uMica", if clay == 3 { 1.0 } else { 0.0 });
        p.v3(gl, "uSunDir", dir);
        p.v3(gl, "uSun", sun * (1.0 - look.kiln));
        p.v3(gl, "uFill", match (self.place, self.night) { (_, true) => vec3(0.85, 0.62, 0.42), (Place::Meadow, _) => vec3(0.50, 0.49, 0.46), _ => vec3(0.95, 0.90, 0.80) });
        // gloss, metal, crackle, speckle, pearl
        let f = [[0.12, 0.0, 0.0, 0.0, 0.0], [0.5, 0.0, 0.0, 0.0, 0.0], [0.97, 0.0, 0.0, 0.0, 0.0], [0.9, 0.0, 1.0, 0.0, 0.0], [0.6, 0.0, 0.0, 1.0, 0.0], [0.85, 0.0, 0.0, 0.0, 1.0], [0.82, 1.0, 0.0, 0.0, 0.0]][v.coat.finish as usize % 7];
        p.v4(gl, "uFinish", [f[0], f[1], f[2], f[3]]);
        p.f(gl, "uPearl", f[4]);
        p.f(gl, "uWet", if look.fired < 1.0 { 0.42 * (1.0 - look.fired) } else { [0.0, 0.52, 0.24, 0.20][clay] });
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
        p.f(gl, "uCarve", 0.0);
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
const _: () = assert!(std::mem::size_of::<Vertex>() == 24 && std::mem::size_of::<RoomVertex>() == 32 && std::mem::size_of::<GlowVertex>() == 24 && std::mem::size_of::<LifeVertex>() == 20);
