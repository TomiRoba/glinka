//! The game itself: which screen is shown, what a finger does there, and the
//! way of a vase from a lump of clay to its new owner.

use crate::audio::{Air, Cue};
use crate::draw::*;
use crate::icons::Icon;
use crate::kiln;
use crate::lang::{Lang, LANGS};
use crate::order::{self, price, Auction, Order, Score, Stage, MAX_ORDERS, PAUSE, PEOPLE};
use crate::crowd::{self, Crowd};
use crate::life::Life;
use crate::nature::{self, Weather};
use crate::paint::{self, Carve, Hue, Layer, PATTERNS, PIGMENTS, RELIEFS};
use crate::rng::Rng;
use crate::room::{self, Place};
use crate::save::{Save, Work};
use crate::scene::{self, turn, Look, Model, Scene, View};
use crate::ui::*;
use crate::tattoo;
use crate::vase::{self, Vase, MAX_H, MIN_H, PARTS, RINGS};
pub use crate::ui::Touch;
use glam::{vec3, Vec3};
use glow::HasContext;
use std::f32::consts::{PI, TAU};

pub const GITHUB: &str = "https://github.com/TomiRoba/glinka";
pub const TELEGRAM: &str = "https://t.me/TomiRoba";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Screen { Intro, Story(u8), Home, Orders, Work, Auction, Result }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sheet { None, Settings, Languages, Shop, Leave, Wish, Daily, Shelf }

#[derive(Clone, PartialEq, Debug)]
pub enum Update { None, Checking, Latest, Loading(f32), Ready, Failed }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool { Wheel, Hand, Smooth, Form, Carve, Parts, Color, Pattern, Tattoo, Brush, Finish }

const SHAPING: [(Tool, Icon, &str); 6] = [(Tool::Wheel, Icon::Wheel, "wheel"), (Tool::Hand, Icon::Hand, "hand"), (Tool::Smooth, Icon::Smooth, "smooth"), (Tool::Form, Icon::Forms, "form"), (Tool::Carve, Icon::Carve, "carve"), (Tool::Parts, Icon::Jug, "parts")];
const PAINTING: [(Tool, Icon, &str); 5] = [(Tool::Color, Icon::Drop, "color"), (Tool::Pattern, Icon::Pattern, "pattern"), (Tool::Tattoo, Icon::Tattoo, "tattoo"), (Tool::Brush, Icon::Brush, "brush"), (Tool::Finish, Icon::Sparkle, "finish")];
/// Shelves of the shop.
const SHELVES: [(Icon, &str); 7] = [(Icon::Drop, "color"), (Icon::Pattern, "pattern"), (Icon::Tattoo, "tattoo"), (Icon::Sparkle, "finish"), (Icon::Carve, "carve"), (Icon::Jug, "parts"), (Icon::Clay, "clay")];
const CLAY: [&str; paint::CLAYS] = ["clay0", "clay1", "clay2", "clay3"];
const FINISH: [&str; 7] = ["matte", "satin", "gloss", "crackle", "speckle", "pearl", "metal"];
const PART: [&str; 4] = ["handles", "relief", "foot", "rim"];

/// What the lessons show, in the order of the bits in the save.
/// How wide the edge of the screen is from which one can swipe back, and how far the finger must go.
const EDGE: f32 = 22.0;
/// The beginning by its own clock (see `throw`), each from when to when: the form, what is added to it, the fire, the colours, the patterns.
const FORMED: [f32; 2] = [0.35, 2.75];
const ADDED: [f32; 2] = [2.25, 3.55];
const FIRED: [f32; 2] = [3.10, 3.90];
const GLAZED: [f32; 2] = [3.45, 4.55];
const DRAWN: [f32; 2] = [4.10, 5.30];
const BACK: f32 = 64.0;

const LESSONS: [&str; 10] = ["l_wheel", "l_wish", "l_form", "l_kiln", "l_color", "l_zone", "l_pattern", "l_spin", "l_give", "l_shop"];

/// What an iris opens to: another theme, another place to work, or the hall.
#[derive(Clone, Copy, PartialEq)]
enum Flip { Theme, Place, Walk }

struct Gfx { gl: Gl, scene: Scene, life: Life, crowd: Crowd, main: Model, wish: Model, card: Option<Target>, thumbs: Option<Target>, snap: Option<Target>,
    /// Pictures of the kept vases, and the vases on them.
    shelf: Option<(Target, [Option<Vase>; 6])>,
    /// The next guests are dressed beside the game.
    cast: Option<std::thread::JoinHandle<crate::guests::Cast>> }

pub struct App {
    pub save: Save,
    pub ui: Ui,
    lang: Lang,
    gfx: Option<Gfx>,
    size: (i32, i32),
    rng: Rng,
    pub screen: Screen,
    pub sheet: Sheet,
    /// What closes after it was replaced, and how far.
    last_sheet: Sheet,
    since: f32,
    // The vase on show.
    shown: Vase,
    look: Look,
    remesh: bool,
    repaint: bool,
    rewish: bool,
    /// What is looked at in the shop before it is bought (kind, number, price), and the vase which wears it.
    trying: Option<(usize, u8, u32)>,
    tried: Option<((usize, u8, u32), Vase)>,
    angle: f32,
    spin: f32,
    /// The same for the vase in a picture: the wish, the vase of the day, a thing which is tried on.
    card_angle: f32,
    card_spin: f32,
    /// Whether a finger turned it already, or it still shows its best side by itself.
    card_touched: bool,
    recut: bool,
    cut_wait: f32,
    /// How high the vase is above the wheel.
    lift: Spring,
    squash: Spring,
    camera: [Spring; 7],
    tool: Tool,
    hold: Hold,
    undo: Vec<Vase>,
    size_of: f32,
    pull_out: bool,
    part: usize,
    layer_of_color: usize,
    /// The layer or relief which is being changed.
    band: Option<usize>,
    /// Ready forms, sizes or clays.
    form_tab: usize,
    /// Seconds since 1970, and the vase of this day.
    now: f64,
    daily: Order,
    /// Its picture is on the card now.
    peek: bool,
    weather: Weather,
    /// Chosen for a picture.
    forced: Option<Weather>,
    told: ([f32; 3], f32),
    /// When the cat comes to the wheel, how long it has been there, and whether its print waits for an answer.
    cat_due: Option<f32>,
    visit: Option<f32>,
    asking: bool,
    /// The kiln will break this one.
    burst: bool,
    /// The marks beside the vase which can be pulled: where they are, and which end they belong to.
    marks: Vec<([f32; 2], u8)>,
    /// What the lump of the beginning becomes.
    made: Option<(Vase, Look)>,
    /// When its curtain opens, and whether somebody does not want to wait for that.
    opens: f32,
    rush: bool,
    /// To which side a sheet was swiped away.
    aside: f32,
    /// The place on the shelf which was tapped.
    chosen: Option<usize>,
    /// What is begun when the vase in work is given up for it.
    leaving: Option<Order>,
    hue: Hue,
    brush: f32,
    /// How many times a line is drawn around the vase.
    repeat: u8,
    /// How far the background is out of focus.
    soft: f32,
    /// Seconds since the vase went to be baked, and turns of the clock.
    kiln: f32,
    turns: f32,
    hurry: f32,
    /// Lets the cat come for a picture: whether it sits.
    cat: Option<String>,
    /// Who sits in the auction, who sat there before, and what the choice hangs on.
    guests: [u8; PEOPLE],
    gone: bool,
    last: Vec<u8>,
    draw_lots: u64,
    order_at: usize,
    auction: Option<Auction>,
    score: Option<(Score, u32, Order)>,
    sold: Option<u32>,
    shop: usize,
    coins: f32,
    reveal: Option<([f32; 2], f32)>,
    /// Where the theme or the place was changed, and whether it was the place.
    flip: Option<([f32; 2], Flip)>,
    open: Option<&'static str>,
    pub check: Option<bool>,
    pub update: Update,
    stored: String,
    store: f32,
    /// Seconds and the longest picture in the time which is measured now.
    window: f32,
    longest: f32,
    warm: bool,
    frames: u32,
    drawn: u32,
    scale: f32,
    pub paused: bool,
    lesson_time: f32,
    /// Whether the public is there.
    full: bool,
    cheered: bool,
    /// The bubble of the lesson: next, skip and all of it.
    bubble: Option<[Rect; 3]>,
    worked: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hold { None, Turn, Pull(f32), Lift, Dent, Soothe, Band(usize, f32), Cut(usize, f32), Ink(usize, f32, f32), Zone(usize, u8, f32), Stroke, Gold }

/// The finger on a vase in a picture, which neither lists nor the swipe back may take away.
const CARD: u64 = 1 << 42 | FIRM;
/// How fast such a vase turns by itself.
const CARD_SPIN: f32 = 0.5;

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(4)
}

fn hue_color(h: Hue) -> Color {
    let c = h.rgb();
    [c[0], c[1], c[2], 1.0]
}

/// A vase with one thing from the shop on it: the one in work, or a plain one.
fn wearing(own: Option<Vase>, kind: usize, i: u8) -> Vase {
    let plain = own.is_none();
    let mut v = own.unwrap_or_else(|| { let mut v = Vase::lump(); v.form(1); v });
    // Bare clay shows neither glaze nor colour well.
    let base = *v.coat.base.get_or_insert(Hue::new(if kind == 2 { 1 } else { 0 }));
    let hue = [1u8, 2, 4, 0, 3].map(Hue::new).into_iter().max_by(|a, b| a.distance(base).total_cmp(&b.distance(base))).unwrap_or(base);
    match kind {
        0 => {
            (v.coat.base, v.coat.fade) = (Some(Hue::new(i)), None);
            v.coat.layers.retain(|l| !l.zone());
        }
        1 => v.coat.layers.push(Layer::Band { pattern: i, hue, at: 0.55, width: if i < 2 { 0.10 } else { 0.18 }, count: 12 }),
        2 => v.coat.finish = i,
        7 => v.coat.layers.push(Layer::Tattoo { kind: i, hue, at: [0.0, 0.52], size: 0.40, turn: 0.0, times: 1 }),
        9 => {
            (v.clay, v.coat.base, v.coat.fade) = (i, None, None);
            v.coat.layers.retain(|l| !l.zone());
        }
        8 => v.carve.push(Carve { kind: i, at: 0.55, width: 0.34, count: 14, depth: 1.0 }),
        k => {
            v.parts[k - 3] = i;
            if plain { v.coat.accent = Some(hue); }
        }
    }
    v
}

impl App {
    pub fn new(locale: &str, save: &str, seed: u64) -> App {
        let mut save = Save::read(save, LANGS[Lang::find(locale)].0);
        let lang = Lang::new(Lang::find(&save.lang));
        let mut ui = Ui::new();
        ui.language(lang.code());
        ui.theme = if save.dark { DARK } else { LIGHT };
        let mut rng = Rng::new(seed);
        let now = clock();
        let day = (now / 86_400.0) as u32;
        save.today = App::season(&save, now);
        if save.orders.is_empty() && save.wait <= 0.0 {
            let o = Order::random(&mut rng, &save);
            save.orders.push(o);
            save.wait = PAUSE;
        }
        // Whoever leaves while it bakes finds it ready.
        if let Some(w) = &mut save.work { if w.stage == Stage::Bake { w.stage = Stage::Paint; } }
        let coins = save.coins as f32;
        let mut a = App {
            stored: save.text(), save, ui, lang, gfx: None, size: (1, 1), rng, screen: Screen::Intro, sheet: Sheet::None, last_sheet: Sheet::None, since: 0.0,
            shown: Vase::lump(), look: Look::DONE, remesh: true, repaint: true, recut: true, cut_wait: 0.0, rewish: true, trying: None, tried: None, angle: 0.4, spin: 0.35, card_angle: 0.0, card_spin: CARD_SPIN, card_touched: false,
            lift: Spring { x: 0.0, v: 0.0 }, squash: Spring { x: 0.0, v: 0.0 }, camera: [Spring { x: 0.0, v: 0.0 }; 7], tool: Tool::Wheel, hold: Hold::None, undo: Vec::new(),
            size_of: 0.4, pull_out: true, part: 0, layer_of_color: 0, band: None, form_tab: 0, now, daily: Order::daily(day), peek: false, weather: Weather::default(), forced: None, told: ([-1.0; 3], 0.0), cat_due: None, visit: None, asking: false, burst: false, chosen: None, marks: Vec::new(), made: None, opens: 4.7, rush: false, aside: 0.0, leaving: None, hue: Hue::new(2), brush: 0.3, repeat: 1, soft: 1.0, kiln: 0.0, turns: 0.1, hurry: 1.0, cat: None, guests: [0; PEOPLE], gone: false, last: Vec::new(), draw_lots: seed ^ 0x6E57, order_at: 0, auction: None, score: None, sold: None, shop: 0,
            coins, reveal: None, flip: None, open: None, check: None, update: Update::None, store: 0.0, window: 0.0, longest: 0.0, warm: false, frames: 0, drawn: 0, scale: 1.0, paused: false, lesson_time: 0.0, full: false, cheered: false, bubble: None, worked: 0.0,
        };
        a.weather = nature::weather(a.save.today, now as u64);
        a.show_home();
        let c = a.goal();
        for (s, v) in a.camera.iter_mut().zip(c) { s.x = v; }
        // Comes closer while the curtain opens.
        a.camera[2].x += 1.3;
        a
    }

    /// By the calendar, unless the player likes another one better.
    fn season(save: &Save, now: f64) -> u8 {
        if save.season > 0 { (save.season - 1) % 4 } else { nature::season(now as u64) }
    }
    fn today(&self) -> u32 {
        (self.now / 86_400.0) as u32
    }

    /// The weather goes on, and at midnight there is a new vase of the day.
    fn pass(&mut self, dt: f32, g: &mut Gfx) {
        self.now += f64::from(dt);
        // After a long sleep the clock of the device knows better.
        if self.frames % 240 == 0 { let c = clock(); if (c - self.now).abs() > 3.0 { self.now = c; } }
        if self.daily.day != self.today() { self.daily = Order::daily(self.today()); if self.peek { self.rewish = true; } }
        self.save.today = App::season(&self.save, self.now);
        let to = self.forced.unwrap_or_else(|| nature::weather(self.save.today, self.now as u64));
        self.weather.follow(to, 1.0 - (-dt * if self.forced.is_some() { 60.0 } else { 0.35 }).exp());
        (g.scene.weather, g.life.weather) = (self.weather, self.weather);
        let w = self.weather;
        let sky = [w.rain, w.cover, w.warm];
        self.told.1 -= dt;
        if self.told.1 <= 0.0 { self.told = (sky, 2.0); self.ui.cue(Cue::Weather(sky[0], sky[1], sky[2])); }
        g.scene.keep(&g.gl, &self.save.shelf);
    }

    pub fn attach(&mut self, gl: Gl) -> Result<(), String> {
        self.ui.attach(&gl)?;
        let mut scene = Scene::new(&gl)?;
        scene.place = self.place();
        scene.prepare(&gl, self.save.dark);
        let (main, wish) = (Model::new(&gl), Model::new(&gl));
        self.gfx = Some(Gfx { scene, life: Life::new(u64::from(self.rng.roll())), crowd: Crowd::new(u64::from(self.rng.roll())), main, wish, card: None, thumbs: None, snap: None, shelf: None, cast: None, gl });
        (self.remesh, self.repaint, self.recut, self.rewish) = (true, true, true, true);
        Ok(())
    }

    /// Size in pixels, pixels per unit, and what bars and cameras cover.
    pub fn resize(&mut self, w: i32, h: i32, density: f32, safe: [f32; 4]) {
        self.size = (w.max(1), h.max(1));
        // Everything fits on a screen of 360 by 640.
        let px = density.min(w as f32 / 350.0).min(h as f32 / 600.0).max(0.4);
        self.ui.px = px;
        (self.ui.w, self.ui.h) = (w as f32 / px, h as f32 / px);
        self.ui.safe = safe.map(|v| v / px);
    }

    pub fn touch(&mut self, kind: Touch, finger: i32, x: f32, y: f32) {
        self.ui.touch(kind, finger, x, y);
    }

    // For the platform -------------------------------------------------------

    /// Text to store, or nothing when nothing changed.
    pub fn take_save(&mut self) -> Option<String> {
        if self.store < 1.0 { return None }
        self.store = 0.0;
        let t = self.save.text();
        (t != self.stored).then(|| { self.stored = t.clone(); t })
    }
    pub fn suspend(&mut self) {
        self.store = 9.0;
    }
    pub fn take_open(&mut self) -> Option<&'static str> {
        self.open.take()
    }
    /// Whether the player asked for a new version.
    pub fn take_check(&mut self) -> bool {
        let asked = self.check == Some(true);
        if asked { self.check = Some(false); }
        asked
    }
    /// What can be heard around the wheel.
    pub fn air(&self) -> Air {
        if self.screen == Screen::Auction { return Air::Hall }
        match (self.save.indoors, self.save.dark) { (false, false) => Air::Meadow, (false, true) => Air::MeadowNight, (true, false) => Air::Workshop, _ => Air::WorkshopNight }
    }
    fn place(&self) -> Place {
        if self.screen == Screen::Auction { Place::Hall } else { self.wheel() }
    }
    /// Where the wheel is.
    fn wheel(&self) -> Place {
        if self.save.indoors { Place::Workshop } else { Place::Meadow }
    }
    pub fn render_scale(&self) -> f32 {
        self.scale
    }

    pub fn back(&mut self) -> bool {
        match (self.sheet, self.screen) {
            (Sheet::Languages, _) => self.sheet(Sheet::Settings),
            (Sheet::Shop, _) if self.trying.is_some() => self.put_back(),
            (s, _) if s != Sheet::None => self.sheet(Sheet::None),
            (_, Screen::Work) if self.stage() == Some(Stage::Bake) => {}
            (_, Screen::Orders | Screen::Work) => self.go(Screen::Home),
            (_, Screen::Auction | Screen::Result) => {}
            _ => return false,
        }
        true
    }

    // Changing places --------------------------------------------------------

    fn go(&mut self, s: Screen) {
        self.screen = s;
        self.since = 0.0;
        self.hold = Hold::None;
        self.lesson_time = 0.0;
        self.ui.cue(Cue::Paper);
        match s {
            Screen::Home => self.show_home(),
            Screen::Orders => { self.order_at = self.order_at.min(self.save.orders.len().saturating_sub(1)); self.show_order(); }
            Screen::Work => self.show_work(),
            _ => {}
        }
    }

    fn sheet(&mut self, s: Sheet) {
        if s != Sheet::None { self.last_sheet = s; }
        self.ui.cue(if s == Sheet::None { Cue::Close } else { Cue::Open });
        self.sheet = s;
        if s != Sheet::Leave { self.leaving = None; }
        // One which was swiped away comes again from below.
        if s != Sheet::None && self.aside != 0.0 { self.aside = 0.0; self.ui.set(id("sheet"), 0.0); self.ui.set(id("sheetside"), 0.0); }
        self.trying = None;
        self.lesson_time = 0.0;
    }

    fn show(&mut self, v: Vase, look: Look) {
        self.shown = v;
        self.look = look;
        (self.remesh, self.repaint, self.recut) = (true, true, true);
        self.cut_wait = 0.0;
        self.squash.x = -0.35;
        self.squash.v = 0.0;
    }

    fn show_home(&mut self) {
        let (v, look) = self.at_home();
        self.show(v, look);
        self.spin = 0.35;
    }

    /// The vase of the home screen: the one in work, unless that is still a lump.
    fn at_home(&self) -> (Vase, Look) {
        match &self.save.work {
            Some(w) if matches!(w.stage, Stage::Paint | Stage::Mend) => (w.vase.clone(), Look::DONE),
            Some(w) if w.vase.r != Vase::lump().r => (w.vase.clone(), Look::RAW),
            _ => (self.pretty(), Look::DONE),
        }
    }

    /// Something nice made from what is owned.
    fn pretty(&self) -> Vase {
        let mut r = Rng::new(self.save.done as u64 * 31 + self.save.sold as u64 * 7 + 39);
        let mut v = Vase::random(&mut r, &self.save.parts, &self.save.carves, 3);
        v.coat = crate::paint::Coat::random(&mut r, &self.save.pigments, &self.save.patterns, &self.save.finishes, &self.save.tattoos, 3);
        v
    }

    /// The beginning tells what this is about: a lump of clay on the wheel becomes a vase, and then the room opens around it.
    fn throw(&mut self) {
        let Some((made, end)) = &self.made else {
            // For one picture, which nobody sees yet, all of it is there, so that its carvings are worked out only once.
            let (v, end) = self.at_home();
            self.show(v.clone(), Look::RAW);
            self.squash.x = 0.0;
            self.opens = if end == Look::RAW { 3.4 } else { 4.7 };
            self.made = Some((v, end));
            return;
        };
        let dt = self.ui.dt;
        if self.ui.p.pressed && self.since > 0.3 { self.rush = true; }
        // Its own clock runs faster than the real one, and much faster for those who do not want to wait.
        let pace = if self.since >= self.opens { 1.25 } else if self.rush { 4.5 } else { 1.55 };
        self.since += dt * (pace - 1.0);
        // A vase to which nothing is added goes straight into the fire.
        if made.parts == [0; 4] && made.carve.is_empty() && self.since > FORMED[1] - 0.12 && self.since < FIRED[0] { self.since = FIRED[0]; }
        let t = self.since;
        let part = |[a, b]: [f32; 2]| ((t - a) / (b - a)).clamp(0.0, 1.0);
        let soft = |k: f32| k * k * (3.0 - 2.0 * k);
        let raw = *end == Look::RAW;
        let added = part(ADDED);
        let mut v = made.thrown(part(FORMED), added);
        if !raw { v.coat = made.coat.grown(part(DRAWN)); }
        self.repaint |= v.coat != self.shown.coat;
        self.remesh |= added < 1.0 || self.shown.born != v.born;
        self.shown = v;
        let k = soft(part(FIRED));
        // One which is not baked yet stays raw.
        self.look = if raw { Look::RAW } else { Look { fired: 2.0 * k, toast: k, heat: 0.38 * (k * PI).sin(), kiln: 0.0, print: 1.0 - k, cut: 1.0, glaze: part(GLAZED) } };
        self.look.cut = soft(added);
        // The wheel slows down by itself while the work gets finer.
        self.spin = 0.35 + 7.0 * (1.0 - soft(((t - 0.8) / 3.2).clamp(0.0, 1.0)));
        if t > 0.5 && t < FORMED[1] - 0.3 { self.ui.cue(Cue::Squish(0.30 + 0.25 * (t * 2.6).sin().abs())); }
    }

    fn show_order(&mut self) {
        if let Some(o) = self.save.orders.get(self.order_at) {
            let v = o.vase.clone();
            self.show(v, Look::DONE);
            self.spin = 0.6;
        }
    }

    fn stage(&self) -> Option<Stage> {
        self.save.work.as_ref().map(|w| w.stage)
    }

    fn begin(&mut self, o: Option<Order>) {
        // Not while somebody still learns, and not every time.
        self.cat_due = (self.save.done + self.save.sold >= 2 && self.rng.chance(0.22)).then(|| self.rng.range(12.0, 30.0));
        (self.visit, self.asking) = (None, false);
        self.save.work = Some(Work { vase: Vase::lump(), stage: Stage::Shape, order: o });
        self.tool = Tool::Wheel;
        self.undo.clear();
        self.band = None;
        self.form_tab = 0;
        self.go(Screen::Work);
        // The lump falls on the wheel, which stands still at first.
        self.lift = Spring { x: 0.75, v: 0.0 };
        self.spin = 0.0;
    }

    fn show_work(&mut self) {
        let Some(w) = &self.save.work else { return self.go(Screen::Home) };
        let paint = matches!(w.stage, Stage::Paint | Stage::Mend);
        let look = if paint { Look::DONE } else { Look::RAW };
        self.show(w.vase.clone(), look);
        if paint && !PAINTING.iter().any(|t| t.0 == self.tool) { self.tool = Tool::Color; }
        if !paint && !SHAPING.iter().any(|t| t.0 == self.tool) { self.tool = Tool::Wheel; }
        self.spin = 0.0;
        self.band = self.last_of();
        self.rewish = true;
        self.worked = 0.0;
    }

    /// Remembers the vase before it changes.
    fn remember(&mut self) {
        if let Some(w) = &self.save.work {
            if self.undo.last() != Some(&w.vase) {
                self.undo.push(w.vase.clone());
                if self.undo.len() > 40 { self.undo.remove(0); }
            }
        }
    }

    /// Changes the vase in the making and what is shown of it.
    fn alter(&mut self, shape: bool, f: impl FnOnce(&mut Vase)) {
        if let Some(w) = &mut self.save.work {
            f(&mut w.vase);
            self.shown = w.vase.clone();
            if shape { self.remesh = true; self.recut |= !self.shown.carve.is_empty() || self.shown.paw.is_some() || !self.shown.cracks.is_empty(); } else { self.repaint = true }
        }
    }

    /// The newest thing which the tool in the hand can change.
    fn last_of(&self) -> Option<usize> {
        let l = &self.shown.coat.layers;
        match self.tool {
            Tool::Carve => self.shown.carve.len().checked_sub(1),
            Tool::Pattern => l.iter().rposition(|l| matches!(l, Layer::Band { .. })),
            Tool::Tattoo => l.iter().rposition(|l| matches!(l, Layer::Tattoo { .. })),
            Tool::Color => l.iter().rposition(Layer::zone),
            _ => None,
        }
    }

    fn undo(&mut self) {
        if let (Some(v), Some(w)) = (self.undo.pop(), &mut self.save.work) {
            w.vase = v.clone();
            self.shown = v;
            (self.remesh, self.repaint, self.recut) = (true, true, true);
            self.band = self.last_of();
            self.squash.v += 2.0;
            self.ui.cue(Cue::Close);
        } else {
            self.ui.cue(Cue::Refuse);
        }
    }

    // Every frame ------------------------------------------------------------

    /// Draws a picture. True while the next one is wanted at once.
    pub fn frame(&mut self, dt: f32) -> bool {
        self.measure(dt);
        let dt = dt.clamp(0.0, 0.05);
        let Some(mut g) = self.gfx.take() else { return false };
        self.since += dt;
        self.lesson_time += dt;
        self.store += dt;
        self.ui.begin(dt);
        self.think(dt, &mut g);
        self.interface(&mut g);
        // Into the hall and back one goes as through an iris too.
        if self.flip.is_none() && self.place() != g.scene.place { self.flip = Some((self.ui.p.at, Flip::Walk)); }
        let flip = self.flip.take();
        if flip.is_some() {
            // Keeps a picture of the old theme and opens the new one like an iris.
            let (w, h) = self.size;
            if let Some(s) = g.snap.take() { s.free(&g.gl); }
            g.snap = Target::new(&g.gl, w, h);
        }
        match (&g.snap, flip) {
            (Some(s), Some((at, _))) => {
                let (fbo, t) = (s.fbo, s.t);
                self.paint(&mut g, Some(fbo));
                self.ui.iris(at, 0.0, [1.0; 4], Some(t));
                unsafe { g.gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
                self.ui.end(&g.gl);
            }
            _ => self.paint(&mut g, None),
        }
        if let Some((at, place)) = flip {
            match place {
                Flip::Place => self.save.indoors = !self.save.indoors,
                Flip::Theme => self.save.dark = !self.save.dark,
                Flip::Walk => {
                    let far = if self.place() == Place::Hall { [0.0, 0.10, 0.75, 0.0, 0.12, 0.0, 0.0] } else { [0.0; 7] };
                    let goal = self.goal();
                    for ((s, v), d) in self.camera.iter_mut().zip(goal).zip(far) { *s = Spring { x: v + d, v: 0.0 }; }
                }
            }
            self.ui.theme = if self.save.dark { DARK } else { LIGHT };
            self.reveal = Some((at, 0.0));
            self.ui.cue(if place == Flip::Walk { Cue::Door } else { Cue::Toggle });
        }
        self.gfx = Some(g);
        true
    }

    /// Gives up beauty before it gives up smoothness.
    fn measure(&mut self, dt: f32) {
        self.frames = self.frames.wrapping_add(1);
        self.drawn += 1;
        self.window += dt;
        self.longest = self.longest.max(dt);
        // A few seconds are enough to know, also on devices which draw only some pictures in them.
        if self.window < 2.5 || self.drawn < 8 { return }
        // One hitch, as when something is loaded, does not count.
        let mean = (self.window - self.longest) / (self.drawn - 1) as f32;
        (self.drawn, self.window, self.longest) = (0, 0.0, 0.0);
        // The first seconds are for loading.
        if !std::mem::replace(&mut self.warm, true) { return }
        for limit in [0.024, 0.045] {
            if mean < limit { return }
            if let Some(g) = &mut self.gfx {
                if g.scene.good { g.scene.good = false } else if self.scale > 0.6 { self.scale -= 0.15 }
            }
        }
    }

    fn goal(&self) -> [f32; 7] {
        let e = |a: Vec3, b: Vec3, f: f32| [a.x, a.y, a.z, b.x, b.y, b.z, f];
        let sway = (self.ui.time * 0.23).sin();
        match (self.screen, self.stage()) {
            (Screen::Intro | Screen::Home | Screen::Story(_), _) => e(vec3(0.22 * sway, 1.36, 2.55), vec3(0.0, 1.16, -1.0), 40.0),
            (Screen::Work, Some(Stage::Bake)) => e(vec3(0.0, 1.38, 2.10), vec3(0.0, 1.20, 0.0), 37.0),
            (Screen::Work, _) => e(vec3(0.0, 1.36, 1.92), vec3(0.0, 1.14, 0.0), 35.0),
            (Screen::Auction, _) => e(vec3(0.24 * sway, 1.50, 2.75), vec3(0.0, 1.30, -0.8), 36.0),
            _ => e(vec3(0.10 * sway, 1.34, 1.85), vec3(0.0, 1.13, 0.0), 35.0),
        }
    }

    /// Height of what covers the lower part of the screen.
    fn covered(&self) -> f32 {
        match (self.screen, self.stage()) {
            (Screen::Work, Some(Stage::Bake)) => 60.0,
            (Screen::Work, Some(Stage::Mend)) => 222.0,
            (Screen::Work, _) => 262.0,
            (Screen::Orders, _) => 292.0,
            (Screen::Auction, _) => 300.0,
            (Screen::Result, _) => 372.0,
            (Screen::Story(_), _) => 250.0,
            _ => 262.0,
        }
    }

    fn view(&self) -> View {
        let c = &self.camera;
        View { eye: vec3(c[0].x, c[1].x, c[2].x), at: vec3(c[3].x, c[4].x, c[5].x), fov: c[6].x.to_radians(), aspect: self.size.0 as f32 / self.size.1 as f32, shift: [self.ui.spring_at(id("aside")), self.ui.springs_shift()] }
    }

    fn table(&self) -> Vec3 {
        vec3(0.0, room::TABLE + self.lift.x.max(0.0), 0.0)
    }

    fn think(&mut self, dt: f32, g: &mut Gfx) {
        // Customers come while the game is open.
        if self.save.orders.len() < MAX_ORDERS {
            self.save.wait -= dt;
            if self.save.wait <= 0.0 {
                let o = Order::random(&mut self.rng, &self.save);
                self.save.orders.push(o);
                self.save.wait = PAUSE;
                if self.screen == Screen::Orders && self.save.orders.len() == 1 { self.show_order(); }
            }
        }
        self.pass(dt, g);
        self.cat_comes(dt, g);
        let goal = self.goal();
        for (s, v) in self.camera.iter_mut().zip(goal) { s.step(v, 22.0, 9.4, dt); }
        let baking = self.stage() == Some(Stage::Bake) && self.screen == Screen::Work;
        if !baking {
            let was = self.lift.x;
            // Falls freely and stays.
            self.lift.v -= 7.5 * dt;
            self.lift.x += self.lift.v * dt;
            if self.lift.x <= 0.0 {
                if was > 0.02 { self.squash.v -= 5.5; self.ui.cue(Cue::Dip); self.ui.cue(Cue::Stamp); }
                self.lift = Spring { x: 0.0, v: 0.0 };
            }
            self.look.heat *= 1.0 - (dt * 0.9).min(1.0);
        }
        self.squash.step(0.0, 330.0, 24.0, dt);
        let c = self.covered();
        let wish = self.screen == Screen::Work && self.stage() != Some(Stage::Bake) && self.save.work.as_ref().is_some_and(|w| w.order.is_some());
        // Makes room for the card, which only narrow screens need.
        self.ui.spring(id("aside"), if wish && self.ui.w < 520.0 { 0.15 } else { 0.0 }, GENTLE);
        self.ui.spring(id("shift"), c / self.ui.h * 0.86, GENTLE);
        self.coins += (self.save.coins as f32 - self.coins) * (1.0 - (-dt * 7.0).exp());
        self.angle += self.spin * dt;
        self.turn_by_itself(dt);
        g.scene.night = self.save.dark;
        g.scene.place = self.place();
        // While a vase is baked, hours fly by.
        let fast = if baking { self.haste() } else { 0.0 };
        g.scene.time = (g.scene.time + dt * (1.0 + 2.5 * fast)) % 6000.0;
        g.scene.drift = (g.scene.drift + dt * (0.0016 + 0.30 * fast)) % 1.0;
        let dusk = fast * (0.5 - 0.5 * (self.turns / 12.0 * TAU).cos());
        g.scene.tint = Vec3::ONE.lerp(vec3(0.34, 0.30, 0.42), dusk) * (1.0 + 0.04 * (self.ui.time * 0.13).sin());
        self.soft += (1.0 + 1.3 * fast - self.soft) * (1.0 - (-dt * 3.0).exp());
        if let Some(what) = self.cat.take() { g.life.call(if self.save.indoors { 0.85 } else { 0.42 }, &what); }
        g.life.step(dt, self.wheel());
        for c in g.life.calls.drain(..) { if g.scene.place != Place::Hall { self.ui.cue(c); } }
        // The public comes for the auction, and its voices with it.
        let sale = self.screen == Screen::Auction;
        self.invite(g, sale);
        if sale && !self.full { g.crowd.begin(); }
        if sale != self.full { self.full = sale; self.ui.cue(Cue::Crowd(sale)); }
        g.crowd.step(dt, sale);
        for v in &g.crowd.steps { self.ui.cue(Cue::Step(*v)); }

        if baking { self.bake(dt); }
        if let Some(a) = &mut self.auction {
            if self.screen == Screen::Auction && self.sold.is_none() && self.since > crate::crowd::SEATED - 1.9 {
                if a.tick(dt) {
                    let n = a.bids as u8;
                    self.ui.cue(Cue::Bid(n));
                    self.ui.kick(id("price"), 9.0);
                    g.crowd.bid(a.who, a.price);
                    // Now and then the hall is astonished.
                    if n % 4 == 3 { self.ui.cue(Cue::Gasp); }
                    self.squash.v += 1.2;
                }
                if self.auction.as_ref().is_some_and(|a| a.over) { self.sell(); }
            }
            if self.sold.is_some() && !self.cheered {
                self.cheered = true;
                g.crowd.cheer();
                self.ui.cue(Cue::Applause);
            }
        }
        if self.screen == Screen::Intro { self.throw(); if self.since > self.opens + 1.0 { self.leave_intro(); } }
        if let Some((_, t)) = &mut self.reveal {
            *t += dt;
            if *t > 0.85 {
                self.reveal = None;
                if let Some(s) = g.snap.take() { s.free(&g.gl); }
            }
        }
    }

    /// Has other guests ready for every auction.
    fn invite(&mut self, g: &mut Gfx, now: bool) {
        // Once the last of them has left the picture.
        if self.gone && !g.crowd.here() { self.gone = false; self.dismiss(g); }
        if g.scene.guests.is_some() { return }
        if g.cast.is_none() {
            if !now && self.screen == Screen::Intro { return }
            let (seed, last) = (self.draw_lots, self.last.clone());
            g.cast = std::thread::Builder::new().name("guests".into()).spawn(move || crate::guests::cast(seed, &last)).ok();
        }
        if !now && !g.cast.as_ref().is_some_and(|c| c.is_finished()) { return }
        if let Some(Ok(c)) = g.cast.take().map(|c| c.join()) {
            self.guests = c.who;
            g.scene.guests = Some(crate::draw::texture(&g.gl, c.size.0, c.size.1, 4, Some(&c.px), crate::draw::Wrap::Clamp, false));
        }
    }

    /// They go home, and the next ones get dressed.
    fn dismiss(&mut self, g: &mut Gfx) {
        if let Some(t) = g.scene.guests.take() { unsafe { g.gl.delete_texture(t) }; }
        self.last = self.guests.to_vec();
        self.draw_lots = self.draw_lots.wrapping_mul(6364136223846793005).wrapping_add(u64::from(self.rng.roll()) | 1);
    }

    fn leave_intro(&mut self) {
        let next = if self.save.met { Screen::Home } else { Screen::Story(0) };
        self.screen = next;
        self.since = 0.0;
        if let Some((v, look)) = self.made.take() {
            self.look = look;
            if self.shown != v { self.shown = v; (self.remesh, self.repaint) = (true, true); }
        }
    }

    /// When the clock begins, when it rings, and when the vase is back.
    const BAKING: [f32; 3] = [0.75, 4.6, 5.5];

    /// How fast the hours fly, 0 to 1.
    fn haste(&self) -> f32 {
        let [a, b, _] = App::BAKING;
        let k = |x: f32| { let t = x.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        k((self.kiln - a) / 1.3) * k((b - self.kiln) / 0.7)
    }

    /// The vase flies off, the clock races, and it comes back baked.
    fn bake(&mut self, dt: f32) {
        let [begin, ring, back] = App::BAKING;
        let was = self.kiln;
        if self.ui.p.pressed && self.kiln > 0.4 { self.hurry = 2.6; }
        let dt = dt * self.hurry;
        self.kiln += dt;
        let t = self.kiln;
        if t < ring {
            // Slowly from the wheel, then faster.
            self.lift.x = 1.7 * (t / begin).min(1.0).powi(3);
            self.look = Look::RAW;
            let step = (self.turns * 12.0).floor();
            self.turns += dt * (0.35 + 1.15 * self.haste());
            if t > begin * 0.6 && (self.turns * 12.0).floor() != step { let h = self.haste(); self.ui.cue(Cue::Tick(h)); }
            return;
        }
        if was < ring {
            self.ui.cue(Cue::Bell);
            self.ui.cue(Cue::Out);
            self.look = Look { heat: 0.62, ..Look::DONE };
            let front = -self.angle / TAU;
            if let Some(w) = &mut self.save.work {
                (w.vase.coat.base, w.vase.coat.accent) = (None, None);
                if self.burst { w.vase.cracks = kiln::split(&w.vase, front, &mut self.rng); }
                self.shown = w.vase.clone();
            }
            if self.burst { (self.spin, self.recut) = (0.0, true); self.ui.cue(Cue::Crack); }
            self.store = 9.0;
        }
        let k = ((t - ring) / (back - ring)).min(1.0);
        self.lift.x = 1.7 * (1.0 - k * k * (3.0 - 2.0 * k)).powi(2);
        self.look.heat = 0.62 - 0.30 * k;
        if k >= 1.0 {
            if let Some(w) = &mut self.save.work { w.stage = if kiln::mended(&w.vase.cracks) < 1.0 { Stage::Mend } else { Stage::Paint }; }
            self.undo.clear();
            self.tool = Tool::Color;
            self.layer_of_color = 0;
            self.band = None;
            self.lift = Spring { x: 0.0, v: 0.0 };
            (self.since, self.lesson_time) = (0.0, 0.0);
            self.squash.v = -4.0;
            self.ui.cue(Cue::Stamp);
        }
    }

    fn start_baking(&mut self) {
        // Now and then one bursts, but none of the first, and never the one which all make alike.
        self.burst = self.save.done + self.save.sold >= 2 && self.rng.chance(0.2) && self.save.work.as_ref().is_some_and(|w| w.order.as_ref().is_none_or(|o| o.day == 0));
        (self.cat_due, self.visit, self.asking) = (None, None, false);
        if let Some(w) = &mut self.save.work { w.stage = Stage::Bake; }
        (self.kiln, self.hurry, self.since, self.lesson_time) = (0.0, 1.0, 0.0, 0.0);
        self.learn("l_kiln");
        self.squash.v = 3.0;
        self.ui.cue(Cue::Door);
    }

    fn hand_over(&mut self) {
        let Some(w) = self.save.work.take() else { return };
        self.learn("l_give");
        self.undo.clear();
        self.shown = w.vase.clone();
        match w.order {
            Some(o) => {
                let s = order::judge(&w.vase, &o.vase);
                let mut pay = (o.pay as f32 * (0.35 + 0.85 * s.total)) as u32;
                pay += gifts(&w.vase, &o).iter().map(|g| (pay as f32 * g.1) as u32).sum::<u32>();
                if o.day > 0 {
                    let [last, best, row] = self.save.daily;
                    let much = (s.total * 100.0).round() as u32;
                    if last == o.day {
                        // Once more for the honour.
                        pay /= 5;
                        self.save.daily[1] = best.max(much);
                    } else {
                        self.save.daily = [o.day, much, if last + 1 == o.day { row + 1 } else { 1 }];
                    }
                }
                self.save.coins += pay;
                self.save.done += 1;
                self.save.stars += s.stars();
                for i in 0..6 { self.ui.set(id("star") ^ i << 8, 0.0); }
                self.score = Some((s, pay, o));
                self.screen = Screen::Result;
                self.ui.cue(Cue::Win);
            }
            None => {
                return self.to_hall(w.vase);
            }
        }
        self.since = 0.0;
        self.spin = 0.5;
        self.squash.v = 5.0;
        self.store = 9.0;
    }

    /// Takes a vase to the auction.
    fn to_hall(&mut self, v: Vase) {
        self.auction = Some(Auction::new(&v, &mut self.rng));
        (self.sold, self.cheered) = (None, false);
        self.show(v, Look::DONE);
        self.screen = Screen::Auction;
        self.ui.cue(Cue::Open);
        (self.since, self.spin, self.squash.v) = (0.0, 0.5, 5.0);
        self.store = 9.0;
    }

    /// Puts the vase in work on a free place around the wheel.
    fn keep(&mut self) {
        let Some(free) = self.save.shelf.iter().position(Option::is_none) else {
            self.chosen = None;
            self.ui.cue(Cue::Refuse);
            return self.sheet(Sheet::Shelf);
        };
        let Some(w) = self.save.work.take() else { return };
        self.save.shelf[free] = Some(w.vase);
        self.undo.clear();
        self.store = 9.0;
        self.go(Screen::Home);
        self.ui.cue(Cue::Stamp);
        self.ui.cue(Cue::Win);
    }

    /// The cat is curious about what turns there, and touches it.
    fn cat_comes(&mut self, dt: f32, g: &mut Gfx) {
        const TOUCH: f32 = 0.85;
        g.life.reach = None;
        if self.screen != Screen::Work || self.stage() != Some(Stage::Shape) { (self.visit, self.asking) = (None, false); return }
        if let Some(t) = &mut self.cat_due {
            if self.sheet == Sheet::None && self.lift.x <= 0.0 && self.shown.paw.is_none() { *t -= dt; }
            if *t < 0.0 && self.hold == Hold::None { self.cat_due = None; self.visit = Some(0.0); self.ui.cue(Cue::Meow); }
        }
        let Some(t) = self.visit else { return };
        let now = t + dt;
        // Right in front of its paw, in the middle of the wall.
        let (a, v) = (0.75f32, self.shown.paw.map_or_else(|| kiln::room(&self.shown), |p| p[1]));
        if t < TOUCH && now >= TOUCH {
            let u = ((a - self.angle) / TAU).rem_euclid(1.0);
            self.remember();
            self.alter(true, |w| w.paw = Some([u, v]));
            self.cut_wait = 0.0;
            self.squash.v -= 3.0;
            self.ui.cue(Cue::Squish(1.0));
            self.ui.cue(Cue::Pop);
        }
        // It turns to the player while the paw goes back.
        if now > TOUCH + 0.25 && now < TOUCH + 1.05 { self.angle -= dt * 0.72; }
        let k = if now < TOUCH { now / TOUCH } else { 1.0 - (now - TOUCH - 0.18) / 0.8 };
        let r = self.shown.radius_at(v, a - self.angle);
        let y = room::TABLE + self.shown.foot() + v * self.shown.height;
        g.life.reach = Some((vec3(a.sin() * r, y, a.cos() * r), k.clamp(0.0, 1.0)));
        self.visit = Some(now);
        if now > TOUCH + 1.05 { self.visit = None; self.asking = true; self.since = self.since.max(1.0); self.ui.set(id("paws"), 0.0); }
    }

    /// What is lent for the vase of the day comes after what one owns.
    fn have(&self, kind: usize) -> Vec<u8> {
        let mut l = match kind { 0 => &self.save.pigments, 1 => &self.save.patterns, 2 => &self.save.finishes, 7 => &self.save.tattoos, 8 => &self.save.carves, 9 => &self.save.clays, k => &self.save.parts[k - 3] }.clone();
        if let Some(o) = self.save.work.as_ref().and_then(|w| w.order.as_ref()).filter(|o| o.day > 0) {
            let (v, c) = (&o.vase, &o.vase.coat);
            let more: Vec<u8> = match kind {
                0 => [c.base, c.fade, c.accent].into_iter().flatten().chain(c.layers.iter().map(Layer::hue)).map(|h| h.id).collect(),
                1 => c.layers.iter().filter_map(|l| if let Layer::Band { pattern, .. } = l { Some(*pattern) } else { None }).collect(),
                2 => vec![c.finish],
                7 => c.layers.iter().filter_map(|l| if let Layer::Tattoo { kind, .. } = l { Some(*kind) } else { None }).collect(),
                8 => v.carve.iter().map(|c| c.kind).collect(),
                9 => vec![v.clay],
                k => vec![v.parts[k - 3]],
            };
            for i in more { if !l.contains(&i) { l.push(i); } }
        }
        l
    }

    fn sell(&mut self) {
        let Some(a) = &self.auction else { return };
        self.sold = Some(a.price);
        self.save.coins += a.price;
        self.save.sold += 1;
        self.since = 0.0;
        self.squash.v = 5.0;
        self.store = 9.0;
        self.ui.cue(Cue::Gavel);
        self.ui.cue(Cue::Coin);
        self.ui.cue(Cue::Win);
    }

    // Lessons ----------------------------------------------------------------

    fn seen(&self, l: &str) -> bool {
        let k = LESSONS.iter().position(|x| *x == l).unwrap_or(0);
        self.save.lesson >> k & 1 == 1
    }
    fn learn(&mut self, l: &str) {
        let k = LESSONS.iter().position(|x| *x == l).unwrap_or(0);
        if self.save.lesson >> k & 1 == 0 {
            self.save.lesson |= 1 << k;
            self.lesson_time = 0.0;
            self.store = 9.0;
        }
    }
    /// The lesson which fits what is on the screen.
    fn lesson(&self) -> Option<&'static str> {
        let first = |l: &[&'static str]| l.iter().copied().find(|l| !self.seen(l));
        match (self.sheet, self.screen, self.stage()) {
            (Sheet::Shop, ..) => first(&["l_shop"]),
            (Sheet::None, Screen::Work, Some(Stage::Shape)) => {
                let l = first(&["l_wheel", "l_wish", "l_form", "l_kiln"]);
                // Without a customer there is no wish.
                if l == Some("l_wish") && self.save.work.as_ref().is_some_and(|w| w.order.is_none()) { first(&["l_form", "l_kiln"]) } else { l }
            }
            (Sheet::None, Screen::Work, Some(Stage::Paint)) => first(&["l_color", "l_zone", "l_pattern", "l_spin", "l_give"]),
            _ => None,
        }
    }
    fn teaching(&self, l: &str) -> bool {
        self.lesson() == Some(l)
    }

    // Working on the vase ----------------------------------------------------

    fn work_touch(&mut self) {
        let me = id("vase");
        let area = rect(0.0, 0.0, self.ui.w, self.ui.h);
        // The clay does not feel a finger which may be on its way back, unless it holds a mark.
        let grip = self.grip();
        if self.ui.p.pressed && grip.is_none() && self.at_edge() { self.ui.grab(id("edge"), area); }
        let mine = self.ui.grab(me, area);
        if !mine { self.hold = Hold::None; return }
        let view = self.view();
        let ndc = |ui: &Ui, p: [f32; 2]| (p[0] / ui.w * 2.0 - 1.0, 1.0 - p[1] / ui.h * 2.0);
        let (p, d) = (self.ui.p, self.ui.dt.max(0.004));
        let (x, y) = ndc(&self.ui, p.at);
        let (o, dir) = view.ray(x, y);
        let at = self.table();
        let hit = scene::touch(&self.shown, o, dir, at, self.angle);
        // On the plane through the axis, facing the player.
        let flat = |ui: &Ui, q: [f32; 2]| { let (x, y) = ndc(ui, q); let (o, d) = view.ray(x, y); o + d * (-o.z / d.z) };
        let now = flat(&self.ui, p.at);
        let old = flat(&self.ui, [p.at[0] - p.delta[0], p.at[1] - p.delta[1]]);
        let v = (now.y - at.y - self.shown.foot()) / self.shown.height;
        let shaping = self.stage() == Some(Stage::Shape);
        // The marks beside the vase lead what they stand for, wherever the finger is.
        let marked = grip.filter(|_| p.pressed).and_then(|(i, end)| match (self.tool, self.shown.coat.layers.get(i)) {
            (Tool::Carve, _) => self.shown.carve.get(i).map(|c| Hold::Cut(i, c.at - v)),
            (Tool::Color, Some(Layer::Zone { from, to, .. })) => Some(Hold::Zone(i, end, if end == 0 { from } else { to } - v)),
            (Tool::Pattern, Some(Layer::Band { at, .. })) => Some(Hold::Band(i, at - v)),
            _ => None,
        });
        if let Some(h) = marked {
            self.remember();
            self.ui.cue(Cue::Tap);
            self.hold = h;
        } else if p.pressed && self.stage() == Some(Stage::Mend) {
            // Near a crack the finger pours, elsewhere it turns the vase.
            let mut near = self.shown.clone();
            self.hold = if hit.is_some_and(|(v, a)| kiln::pour(&mut near, [a / TAU, v], 0.070) > 0) { Hold::Gold } else { Hold::Turn };
        } else if p.pressed {
            self.hold = match self.tool {
                Tool::Wheel | Tool::Smooth if shaping && (-0.12..1.2).contains(&v) => {
                    self.remember();
                    if self.tool == Tool::Smooth { Hold::Soothe } else if v > 0.9 && hit.is_none_or(|h| h.0 > 0.86) { Hold::Lift } else { Hold::Pull(if now.x < 0.0 { -1.0 } else { 1.0 }) }
                }
                Tool::Hand if hit.is_some() => { self.remember(); Hold::Dent }
                Tool::Pattern if hit.is_some() => {
                    let v = hit.unwrap().0;
                    let found = self.shown.coat.layers.iter().enumerate().rev().find_map(|(i, l)| match l { Layer::Band { at, width, .. } if (at - v).abs() < width * 0.5 + 0.03 => Some((i, at - v)), _ => None });
                    if let Some((i, off)) = found { self.remember(); self.band = Some(i); self.ui.cue(Cue::Tap); Hold::Band(i, off) } else { Hold::Turn }
                }
                Tool::Carve if hit.is_some() => {
                    let v = hit.unwrap().0;
                    let found = self.shown.carve.iter().rposition(|c| (c.at - v).abs() < c.width * 0.5 + 0.03);
                    if let Some(i) = found { self.remember(); self.band = Some(i); self.ui.cue(Cue::Tap); Hold::Cut(i, self.shown.carve[i].at - v) } else { Hold::Turn }
                }
                Tool::Tattoo if hit.is_some() => {
                    let (v, a) = hit.unwrap();
                    let wide = TAU * self.shown.wide(v) / self.shown.height;
                    let found = self.shown.coat.layers.iter().enumerate().rev().find_map(|(i, l)| match l {
                        Layer::Tattoo { at, size, times, .. } => {
                            let n = *times as f32;
                            let d = (a / TAU - at[0]) * n;
                            let du = (d - d.round()) / n;
                            ((du * wide).hypot(v - at[1]) < size * 0.55 + 0.02).then_some((i, at[0] - a / TAU, at[1] - v))
                        }
                        _ => None,
                    });
                    if let Some((i, du, dv)) = found { self.remember(); self.band = Some(i); self.ui.cue(Cue::Tap); Hold::Ink(i, du, dv) } else { Hold::Turn }
                }
                Tool::Color if hit.is_some() && self.layer_of_color == 1 => {
                    let v = hit.unwrap().0;
                    // Edges are easier to catch than the field between them.
                    let near = self.shown.coat.layers.iter().enumerate();
                    let found = near.clone().filter(|l| Some(l.0) == self.band).chain(near.rev()).find_map(|(i, l)| match l {
                        Layer::Zone { to, .. } if (to - v).abs() < 0.05 => Some((i, 1, to - v)),
                        Layer::Zone { from, .. } if (from - v).abs() < 0.05 => Some((i, 0, from - v)),
                        Layer::Zone { from, to, .. } if (*from..*to).contains(&v) => Some((i, 2, from - v)),
                        _ => None,
                    });
                    if let Some((i, what, off)) = found { self.remember(); self.band = Some(i); self.ui.cue(Cue::Tap); Hold::Zone(i, what, off) } else { Hold::Turn }
                }
                Tool::Brush if hit.is_some() => {
                    self.remember();
                    let (v, a) = hit.unwrap();
                    let (hue, size, times) = (self.hue, 0.008 + self.brush * 0.07, self.repeat);
                    self.alter(true, |w| w.coat.layers.push(Layer::Stroke { hue, size, times, points: vec![[a / TAU, v]] }));
                                        self.repaint = true;
                    self.ui.cue(Cue::Brush);
                    Hold::Stroke
                }
                _ => Hold::Turn,
            };
        }
        let moved = (p.delta[0].powi(2) + p.delta[1].powi(2)).sqrt();
        let width = 0.05 + self.size_of * 0.28;
        match self.hold {
            Hold::Turn => {
                if p.down {
                    self.angle += p.delta[0] * 0.011;
                    self.spin = if p.released { self.spin.clamp(-9.0, 9.0) } else { self.spin * 0.6 + p.delta[0] * 0.011 / d * 0.4 };
                    if (p.at[0] - p.start[0]).abs() > 60.0 && self.teaching("l_spin") { self.learn("l_spin"); }
                }
            }
            Hold::Pull(side) if moved > 0.0 => {
                let dr = (now.x - old.x) * side;
                self.alter(true, |w| w.pull(v.clamp(0.0, 1.0), dr, width));
                self.worked += dr.abs();
                self.ui.cue(Cue::Squish(moved / d / 900.0));
                self.look.print = 1.0;
            }
            Hold::Lift if moved > 0.0 => {
                let (dy, dx) = (now.y - old.y, (now.x - old.x) * if now.x < 0.0 { -1.0 } else { 1.0 });
                self.alter(true, |w| { w.height = (w.height + dy).clamp(MIN_H, MAX_H); w.pull(1.0, dx, width); });
                self.worked += dy.abs() + dx.abs();
                self.ui.cue(Cue::Squish(moved / d / 900.0));
            }
            Hold::Soothe if p.down => {
                self.alter(true, |w| w.soothe(v.clamp(0.0, 1.0), (d * 14.0).min(0.6), width));
                self.ui.cue(Cue::Squish(0.25));
            }
            Hold::Dent if p.down => if let Some((v, a)) = hit {
                let dr = d * if self.pull_out { 0.10 } else { -0.10 };
                self.alter(true, |w| w.dent(v, a, dr, 0.015 + width * 0.22));
                self.ui.cue(Cue::Squish(0.5));
            },
            Hold::Band(i, off) if moved > 0.0 => {
                let v = (v + off).clamp(0.02, 0.98);
                self.alter(true, |w| if let Some(Layer::Band { at, .. }) = w.coat.layers.get_mut(i) { *at = v });
                self.repaint = true;
                if self.teaching("l_pattern") { self.worked += moved * 0.004; }
            }
            Hold::Cut(i, off) if moved > 0.0 => {
                let v = (v + off).clamp(0.04, 0.96);
                self.alter(true, |w| if let Some(c) = w.carve.get_mut(i) { c.at = v });
                self.remesh = false;
            }
            Hold::Ink(i, du, dv) if moved > 0.0 => if let Some((v, a)) = hit {
                self.alter(false, |w| if let Some(Layer::Tattoo { at, .. }) = w.coat.layers.get_mut(i) { *at = [(a / TAU + du).rem_euclid(1.0), (v + dv).clamp(0.02, 0.98)] });
            },
            Hold::Zone(i, what, off) if moved > 0.0 => {
                let v = v + off;
                self.alter(false, |w| if let Some(Layer::Zone { from, to, .. }) = w.coat.layers.get_mut(i) {
                    match what {
                        0 => *from = v.clamp(0.0, *to - 0.03),
                        1 => *to = v.clamp(*from + 0.03, 1.0),
                        _ => { let w = *to - *from; *from = v.clamp(0.0, 1.0 - w); *to = *from + w; }
                    }
                });
            }
            Hold::Gold if p.down => if let Some((v, a)) = hit {
                let mut n = 0;
                self.alter(true, |w| n = kiln::pour(w, [a / TAU, v], 0.034));
                self.remesh = false;
                if n > 0 { self.ui.cue(Cue::Notch(kiln::mended(&self.shown.cracks))); self.lesson_time = 0.0; }
            },
            Hold::Stroke if moved > 0.0 => if let Some((v, a)) = hit {
                let mut u = a / TAU;
                let mut last = None;
                self.alter(true, |w| if let Some(Layer::Stroke { points, .. }) = w.coat.layers.last_mut() {
                    let q = *points.last().unwrap();
                    // The seam is not the end of the vase.
                    u += (q[0] - u).round();
                    if points.len() < 900 && ((q[0] - u).abs() > 0.003 || (q[1] - v).abs() > 0.004) { points.push([u, v]); last = Some(q); }
                });
                self.remesh = false;
                if last.is_some() { self.repaint = true; self.ui.cue(Cue::Brush); }
            },
            _ => {}
        }
        if p.released { self.hold = Hold::None; }
    }

    // Interface --------------------------------------------------------------

    fn interface(&mut self, g: &mut Gfx) {
        // The bubble is drawn over everything, so it also takes the finger before the clay below.
        if let Some([next, skip, all]) = self.bubble.take() {
            self.ui.live = self.reveal.is_none();
            for (n, r) in [("teach", next), ("noteach", skip), ("bubble", all)] { self.ui.grab(id(n), r); }
        }
        self.ui.live = self.sheet == Sheet::None && self.reveal.is_none();
        match self.screen {
            Screen::Intro => {}
            Screen::Story(n) => self.story(g, n),
            Screen::Home => self.home(g),
            Screen::Orders => self.orders(g),
            Screen::Work => self.work(g),
            Screen::Auction => self.sale(g),
            Screen::Result => self.result(g),
        }
        self.edge();
        self.sheets(g);
        self.teach(g);
        if self.screen == Screen::Intro || (self.since < 0.6 && matches!(self.screen, Screen::Home | Screen::Story(0))) { self.curtain(); }
        if let Some((at, t)) = self.reveal {
            let far = (at[0].max(self.ui.w - at[0]).powi(2) + at[1].max(self.ui.h - at[1]).powi(2)).sqrt() + 8.0;
            let k = { let t = (t / 0.8).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
            // One frame is needed to begin the old picture.
            self.ui.iris(at, far * k, [1.0, 1.0, 1.0, 1.0], g.snap.as_ref().map(|s| s.t));
        }
    }

    /// Whether a swipe from the edge leads anywhere from here.
    fn leads_back(&self) -> bool {
        self.sheet == Sheet::None && self.reveal.is_none() && (self.screen == Screen::Orders || self.screen == Screen::Work && self.stage() != Some(Stage::Bake))
    }
    /// Whether the finger came down at the edge of the screen, where the way back begins.
    fn at_edge(&self) -> bool {
        let x = self.ui.p.start[0];
        x < EDGE || x > self.ui.w - EDGE
    }

    /// A swipe from the left or right edge goes back, as everywhere on a phone.
    fn edge(&mut self) {
        let me = id("edge");
        if !self.leads_back() { return }
        if self.ui.p.owner != me && self.at_edge() && self.ui.aside() { self.ui.p.owner = me; }
        let (p, w) = (self.ui.p, self.ui.w);
        let left = p.start[0] < w * 0.5;
        let held = p.owner == me && p.at[0] > -999.0;
        let way = if held { ((p.at[0] - p.start[0]) * if left { 1.0 } else { -1.0 }).max(0.0) } else { 0.0 };
        if held && p.released && way > BACK { self.back(); }
        let k = self.ui.spring(id("edgeway"), if held && !p.released { (way / BACK).min(1.2) } else { 0.0 }, SNAPPY).max(0.0);
        if held { self.ui.set(id("edgey"), p.at[1]); self.ui.set(id("edgeside"), if left { 0.0 } else { 1.0 }); }
        if k < 0.02 { return }
        // It fills with colour once letting go would lead back.
        let t = self.ui.theme;
        let on = self.ui.spring(id("edgeon"), if way > BACK { 1.0 } else { 0.0 }, SNAPPY).clamp(0.0, 1.0);
        let x = -26.0 + 62.0 * k.min(1.2);
        let m = [if self.ui.spring_at(id("edgeside")) < 0.5 { x } else { w - x }, self.ui.spring_at(id("edgey"))];
        let d = 46.0 + 6.0 * on;
        let q = rect(m[0] - d * 0.5, m[1] - d * 0.5, d, d);
        self.ui.shadow(q, d * 0.5, 14.0, 0.3);
        self.ui.slab(q, d * 0.5, mix(t.panel, t.main, on));
        self.ui.icon(Icon::Back, m, 24.0, mix(t.ink, t.on_main, on));
    }

    /// Width for panels and their left edge.
    fn column(&self) -> (f32, f32) {
        let w = (self.ui.w - 20.0).min(520.0);
        ((self.ui.w - w) * 0.5, w)
    }

    /// The name rises letter by letter from behind a line, then the room opens.
    fn curtain(&mut self) {
        let places = self.letters();
        let first = if self.cyrillic() { 6 } else { 0 };
        let opens = self.opens;
        let u = &mut self.ui;
        // The rest of it goes on while the first screen comes.
        let t = if self.screen == Screen::Intro { self.since } else { opens + 1.0 + self.since };
        if self.screen == Screen::Intro && t - u.dt <= 0.0 { u.cue(Cue::Hello); }
        let th = u.theme;
        let (w, h) = (u.w, u.h);
        let open = ((t - opens) / 1.0).clamp(0.0, 1.0);
        let far = (w * w + h * h).sqrt() * 0.62;
        if open < 1.0 { u.iris([w * 0.5, h * 0.42], open * open * far - 2.0, th.start, None); }
        // The name stands where the home screen keeps it.
        let (size, y) = App::title(w, u.safe[1]);
        let line = y + size * 0.44;
        let wide = size * 3.3 * ease((t - 0.35) / 0.7) * (1.0 - ease((t - opens + 0.35) / 0.35));
        if wide > 1.0 { u.flat(rect(w * 0.5 - wide * 0.5, line, wide, 2.0), 1.0, th.main); }
        if t < opens { u.clip(rect(0.0, 0.0, w, line)); }
        for (i, place) in places.into_iter().enumerate() {
            let up = ease((t - 0.70 - 0.10 * i as f32) / 0.7);
            let at = [w * 0.5 + place * size, y + size * 0.95 * (1.0 - up)];
            App::name(u, i + first, at, size, ease((t - opens - 0.55) / 0.3));
        }
        if t < opens { u.unclip(); }
    }

    /// One letter of the name: ink on the curtain, white with a soft shadow in the room.
    fn name(u: &mut Ui, n: usize, m: [f32; 2], size: f32, k: f32) {
        for (d, a) in [(1.0, 0.30), (3.0, 0.18), (6.0, 0.10)] { u.letter(n, [m[0], m[1] + d], size, size, 0.0, [0.08, 0.05, 0.03, a * k]); }
        u.letter(n, m, size, size, 0.0, mix(u.theme.ink, rgb(0xFFFAF2), k));
    }

    /// Size of the letters and their height on the home screen.
    fn title(w: f32, safe: f32) -> (f32, f32) {
        let size = (w * 0.205).min(104.0);
        (size, safe + 74.0 + size * 0.5)
    }
    /// Middle of every letter, in sizes from the middle of the name.
    fn letters(&self) -> [f32; 6] {
        let name = if self.cyrillic() { "Глинка" } else { "Glinka" };
        let mut x = 0.0;
        let mut out = [0.0; 6];
        for (o, c) in out.iter_mut().zip(name.chars()) {
            let w = self.ui.width(c.encode_utf8(&mut [0; 4]), 0.98, Face::Head) + 0.025;
            *o = x + w * 0.5;
            // The next letter fits below the arm of this one.
            x += w - if c == 'Г' { 0.09 } else { 0.0 };
        }
        out.map(|o| o - x * 0.5)
    }
    fn cyrillic(&self) -> bool {
        matches!(self.lang.code(), "ru" | "uk")
    }

    fn coins(&mut self, gl: &Gl, right: f32, y: f32) {
        let t = self.ui.theme;
        let s = format!("{}", self.coins.round() as u32);
        let w = self.ui.width(&s, 17.0, Face::Head) + 48.0;
        let r = rect(right - w, y, w, 38.0);
        self.ui.shadow(r, 19.0, 10.0, 0.25);
        self.ui.slab(r, 19.0, t.panel);
        let k = (self.save.coins as f32 - self.coins).abs().min(20.0) / 20.0;
        self.ui.icon(Icon::Coin, [r.x + 20.0, r.mid()[1]], 25.0 + 5.0 * k * (self.ui.time * 20.0).sin().abs(), t.gold);
        self.ui.text(gl, &s, r.x + 37.0, r.mid()[1], 17.0, Face::Head, Align::Left, t.ink);
    }

    fn story(&mut self, g: &mut Gfx, n: u8) {
        let t = self.ui.theme;
        let (x, w) = self.column();
        let k = ease((self.since - if n == 0 { 0.5 } else { 0.0 }) / 0.5);
        let h = 214.0;
        self.ui.alpha = k;
        self.ui.shift = [0.0, 60.0 * (1.0 - k)];
        let r = rect(x, self.ui.h - h - 14.0 - self.ui.safe[3], w, h);
        self.ui.shadow(r, 26.0, 24.0, 0.28);
        self.ui.slab(r, 26.0, t.panel);
        let icon = [Icon::Vase, Icon::Flame, Icon::Gavel][n as usize % 3];
        let b = rect(x + 20.0, r.y - 26.0, 58.0, 58.0);
        self.ui.slab(b, 14.0, [t.accent, t.main, t.gold][n as usize % 3]);
        self.ui.icon(icon, b.mid(), 36.0, [t.on_accent, t.on_main, t.on_main][n as usize % 3]);
        let s = self.lang.t(["pro1", "pro2", "pro3"][n as usize % 3]);
        self.ui.paragraph(&g.gl, s, rect(x + 22.0, r.y + 42.0, w - 44.0, 0.0), 16.5, Face::Text, Align::Left, t.ink);
        let mut dot = x + 24.0;
        for i in 0..3 {
            let on = self.ui.spring(id("dot") ^ i << 8, if i == n as u64 { 1.0 } else { 0.0 }, BOUNCY);
            let c = mix(t.key, t.accent, on.clamp(0.0, 1.0));
            self.ui.slab(rect(dot, r.y + h - 40.0, 12.0 + 6.0 * on, 12.0), 6.0, c);
            dot += 20.0 + 6.0 * on;
        }
        let label = self.lang.t(if n == 2 { "start" } else { "next" });
        if self.ui.button(&g.gl, id("story"), rect(x + w - 172.0, r.y + h - 62.0, 154.0, 48.0), None, label, t.main, t.on_main) {
            if n < 2 { self.go(Screen::Story(n + 1)); } else {
                self.save.met = true;
                self.store = 9.0;
                // Straight to the first vase.
                if self.save.orders.is_empty() { self.go(Screen::Home) } else { self.go(Screen::Orders) }
            }
        }
        (self.ui.alpha, self.ui.shift) = (1.0, [0.0; 2]);
    }

    fn home(&mut self, g: &mut Gfx) {
        let t = self.ui.theme;
        let (w, h, safe) = (self.ui.w, self.ui.h, self.ui.safe);
        let (size, top) = App::title(w, safe[1]);
        let k = |s: f32, d: f32| ease((s - d) / 0.45);
        if self.since >= 0.6 || self.stored.is_empty() {
            let cyr = self.cyrillic();
            let places = self.letters();
            for (i, place) in places.into_iter().enumerate() {
                App::name(&mut self.ui, i + if cyr { 6 } else { 0 }, [w * 0.5 + place * size, top], size, 1.0);
            }
        }
        let (x, cw) = self.column();
        let s = self.since;
        let low = h - safe[3] - 14.0;
        // Main key.
        self.ui.alpha = k(s, 0.10);
        self.ui.shift = [0.0, 40.0 * (1.0 - k(s, 0.10))];
        let busy = self.save.work.is_some();
        let label = self.lang.t(if busy { "resume" } else { "play" });
        let kw = (cw - 40.0).min(330.0);
        if self.ui.button(&g.gl, id("play"), rect((w - kw) * 0.5, low - 158.0, kw, 66.0), Some(Icon::Play), label, t.main, t.on_main) { self.go(if busy { Screen::Work } else { Screen::Orders }); }
        // What is new today, and what was kept.
        let half = (cw.min(460.0) - 10.0) * 0.5;
        for i in 0..2 {
            let r = rect(w * 0.5 - half - 5.0 + (half + 10.0) * i as f32, low - 214.0, half, 46.0);
            let (p, click) = self.ui.press(id("today") ^ (i as u64) << 8, r);
            let q = r.scale(1.0 - 0.05 * p);
            self.ui.shadow(q, 16.0, 14.0, 0.28);
            self.ui.slab(q, 16.0, t.panel);
            let m = q.mid()[1];
            self.ui.icon([Icon::Day, Icon::Heart][i], [q.x + 25.0, m], 28.0, [t.gold, t.main][i]);
            let done = self.save.daily[0] == self.today();
            let end = if i == 0 { if done { format!("{}%", self.save.daily[1]) } else { String::new() } } else { self.save.shelf.iter().flatten().count().to_string() };
            let ew = if end.is_empty() { 0.0 } else { self.ui.width(&end, 14.0, Face::Head) + 8.0 };
            self.ui.label(&g.gl, self.lang.t(["daily", "shelf"][i]), q.x + 45.0, m, 14.0, q.w - 57.0 - ew, Face::Head, Align::Left, t.ink);
            if !end.is_empty() { self.ui.text(&g.gl, &end, q.x + q.w - 13.0, m, 14.0, Face::Head, Align::Right, if i == 0 { t.accent } else { t.soft }); }
            if i == 0 && !done {
                let d = 11.0 + 1.5 * (self.ui.time * 3.0).sin();
                self.ui.flat(rect(q.x + q.w - 9.0 - d * 0.5, q.y - d * 0.5 + 3.0, d, d), d * 0.5, t.main);
            }
            if click {
                self.chosen = None;
                if i == 0 { (self.peek, self.rewish) = (true, true); self.sheet(Sheet::Daily); } else { self.sheet(Sheet::Shelf); }
            }
        }
        // Three more below.
        let gap = 10.0;
        let bw = (cw - 2.0 * gap) / 3.0;
        let items = [(Icon::Letter, "orders"), (Icon::Vase, "free"), (Icon::Shop, "shop")];
        for (i, (icon, s2)) in items.into_iter().enumerate() {
            let e = k(s, 0.16 + 0.05 * i as f32);
            self.ui.alpha = e;
            self.ui.shift = [0.0, 40.0 * (1.0 - e)];
            let r = rect(x + (bw + gap) * i as f32, low - 78.0, bw, 78.0);
            let (p, click) = self.ui.press(id("home") ^ (i as u64) << 8, r);
            let q = r.scale(1.0 - 0.06 * p);
            self.ui.shadow(q, 18.0, 14.0, 0.28);
            self.ui.slab(q, 18.0, t.panel);
            self.ui.icon(icon, [q.mid()[0], q.y + 29.0], 34.0 + 4.0 * p, [t.accent, t.main, t.gold][i]);
            self.ui.label(&g.gl, self.lang.t(s2), q.mid()[0], q.y + 60.0, 13.5, bw - 14.0, Face::Head, Align::Center, t.ink);
            if i == 0 && !self.save.orders.is_empty() {
                let b = rect(q.x + q.w - 26.0, q.y - 8.0, 28.0, 28.0);
                self.ui.slab(b, 14.0, t.main);
                self.ui.text(&g.gl, &self.save.orders.len().to_string(), b.mid()[0], b.mid()[1], 15.0, Face::Head, Align::Center, t.on_main);
            }
            if click {
                match i {
                    0 => self.go(Screen::Orders),
                    1 => if busy { self.sheet(Sheet::Leave) } else { self.begin(None) },
                    _ => self.sheet(Sheet::Shop),
                }
            }
        }
        // Links and settings at the top.
        let e = k(s, 0.3);
        self.ui.alpha = e;
        self.ui.shift = [0.0, -30.0 * (1.0 - e)];
        let y = safe[1] + 12.0;
        for (i, (icon, c, ink)) in [(Icon::Gear, t.panel, t.ink), (Icon::Github, t.panel, t.ink), (Icon::Telegram, t.panel, t.accent)].into_iter().enumerate() {
            if self.ui.key(id("top") ^ (i as u64) << 8, rect(x + 54.0 * i as f32, y, 46.0, 46.0), icon, c, ink) {
                match i { 0 => self.sheet(Sheet::Settings), 1 => self.open = Some(GITHUB), _ => self.open = Some(TELEGRAM) }
            }
        }
        self.coins(&g.gl, x + cw, y + 4.0);
        (self.ui.alpha, self.ui.shift) = (1.0, [0.0; 2]);
        if matches!(self.update, Update::Loading(_) | Update::Ready) { self.update_pill(g, rect((w - 260.0) * 0.5, top + size * 0.5 + 6.0, 260.0, 40.0)); }
        self.look_around();
    }

    /// Turning the vase with a finger where nothing else is.
    fn look_around(&mut self) {
        let r = rect(0.0, 0.0, self.ui.w, self.ui.h);
        if self.ui.grab(id("around"), r) && self.ui.p.down {
            let d = self.ui.p.delta[0] * 0.011;
            self.angle += d;
            self.spin = if self.ui.p.released { self.spin } else { self.spin * 0.6 + d / self.ui.dt.max(0.004) * 0.4 };
        } else {
            self.spin += (0.4 * if self.spin < 0.0 { -1.0 } else { 1.0 } - self.spin) * (1.0 - (-self.ui.dt * 1.5).exp());
        }
    }

    /// Lets a finger turn the vase in a picture. Tells when the finger leaves it.
    fn turn_card(&mut self, r: Rect) -> bool {
        if !self.ui.grab(CARD, r) || !self.ui.p.down { return false }
        let d = self.ui.p.delta[0] * 0.011;
        if d != 0.0 { self.card_touched = true; }
        self.card_angle += d;
        if !self.ui.p.released { self.card_spin = (self.card_spin * 0.6 + d / self.ui.dt.max(0.004) * 0.4).clamp(-9.0, 9.0); }
        self.ui.p.released
    }

    fn turn_by_itself(&mut self, dt: f32) {
        if self.ui.p.owner == CARD { return }
        // A tattoo sits on one side, so that stays in view until somebody turns it away.
        let tattoo = matches!(self.tried, Some(((7, ..), _)));
        if tattoo && !self.card_touched { (self.card_angle, self.card_spin) = (0.75 * (self.ui.time * 0.9).sin(), 0.0); return }
        let calm = if tattoo { 0.0 } else if self.card_spin < 0.0 { -CARD_SPIN } else { CARD_SPIN };
        self.card_spin += (calm - self.card_spin) * (1.0 - (-dt * 1.5).exp());
        self.card_angle = (self.card_angle + self.card_spin * dt) % TAU;
    }

    fn update_pill(&mut self, g: &mut Gfx, r: Rect) {
        let t = self.ui.theme;
        let (s, k) = match self.update { Update::Loading(p) => ("loading", p), Update::Ready => ("restart", 1.0), Update::Checking => ("check", 0.0), Update::Latest => ("latest", 0.0), Update::Failed => ("failed", 0.0), Update::None => ("check", 0.0) };
        let (p, click) = self.ui.press(id("update"), r);
        let q = r.scale(1.0 - 0.04 * p);
        self.ui.slab(q, q.h * 0.45, t.key);
        if k > 0.02 { self.ui.slab(rect(q.x, q.y, (q.w * k).max(q.h), q.h), q.h * 0.45, t.accent); }
        let ink = if k > 0.5 { t.on_accent } else { t.ink };
        let turn = if matches!(self.update, Update::Checking | Update::Loading(_)) { self.ui.time * 5.0 } else { 0.0 };
        self.ui.icon_turned(if self.update == Update::Latest { Icon::Check } else { Icon::Refresh }, [q.x + q.h * 0.55, q.mid()[1]], q.h * 0.5, turn, ink);
        self.ui.label(&g.gl, self.lang.t(s), q.x + q.h, q.mid()[1], 14.0, q.w - q.h - 12.0, Face::Head, Align::Left, ink);
        if click && !matches!(self.update, Update::Loading(_) | Update::Checking) && self.check.is_some() {
            self.check = Some(true);
            if self.update != Update::Ready { self.update = Update::Checking; }
        }
    }

    /// Portrait of a customer in a circle.
    fn person(&mut self, faces: glow::Texture, who: usize, m: [f32; 2], s: f32, happy: bool) {
        const COLORS: [u32; PEOPLE] = [0xC9B4CF, 0xA9BFD2, 0xE9C98C, 0xD9B79C, 0xB4CDB8, 0xE0AE9C, 0xDDB0BE, 0xC5D6AE, 0xB0CADC, 0xE6C197];
        let r = rect(m[0] - s * 0.5, m[1] - s * 0.5, s, s);
        self.ui.shadow(r, s * 0.5, 8.0, 0.2);
        self.ui.flat(r.grow(2.0), s, self.ui.theme.panel);
        let c = rgb(COLORS[who % PEOPLE]);
        self.ui.slab(r, s * 0.5, if self.save.dark { mix(c, rgb(0x3A332C), 0.45) } else { c });
        let t = self.ui.time;
        let f = who as f32;
        let mood = if happy { crowd::Mood::Happy } else if crowd::blinks(who, t) { crowd::Mood::Blink } else { crowd::Mood::Calm };
        // Nobody holds quite still.
        let lean = 0.035 * (t * 0.9 + f * 2.0).sin() + if happy { 0.05 * (t * 6.0).sin() } else { 0.0 };
        self.ui.bust(faces, crowd::cell(who, mood), m, s, lean);
    }

    fn top_bar(&mut self, g: &mut Gfx) -> bool {
        let t = self.ui.theme;
        let (x, w) = self.column();
        let y = self.ui.safe[1] + 12.0;
        let back = self.ui.key(id("back"), rect(x, y, 46.0, 46.0), Icon::Back, t.panel, t.ink);
        self.coins(&g.gl, x + w, y + 4.0);
        back
    }

    fn orders(&mut self, g: &mut Gfx) {
        let t = self.ui.theme;
        let (x, w) = self.column();
        if self.top_bar(g) { return self.go(Screen::Home) }
        let h = 282.0;
        let e = ease(self.since / 0.45);
        self.ui.alpha = e;
        self.ui.shift = [0.0, 70.0 * (1.0 - e)];
        let r = rect(x, self.ui.h - h - 12.0 - self.ui.safe[3], w, h);
        self.ui.shadow(r, 26.0, 24.0, 0.28);
        self.ui.slab(r, 26.0, t.panel);
        let n = self.save.orders.len();
        if n == 0 {
            self.ui.icon(Icon::Letter, [r.mid()[0], r.y + 52.0], 56.0, t.key);
            self.ui.label(&g.gl, self.lang.t("no_orders"), r.mid()[0], r.y + 104.0, 20.0, w - 40.0, Face::Head, Align::Center, t.ink);
            let s = format!("{} {}:{:02}", self.lang.t("wait"), self.save.wait as u32 / 60, self.save.wait as u32 % 60);
            self.ui.label(&g.gl, &s, r.mid()[0], r.y + 134.0, 15.0, w - 40.0, Face::Text, Align::Center, t.soft);
            if self.ui.button(&g.gl, id("free"), rect(x + 40.0, r.y + h - 84.0, w - 80.0, 58.0), Some(Icon::Vase), self.lang.t("free"), t.main, t.on_main) { if self.save.work.is_some() { self.sheet(Sheet::Leave) } else { self.begin(None) } }
        } else {
            // Cards follow the finger and snap, as in Bevel's picker (Open UI 1641945550).
            let area = rect(r.x + 8.0, r.y, w - 16.0, h - 84.0);
            let me = id("cards") | FIRM;
            let held = self.ui.grab(me, area);
            let shift = self.ui.p.at[0] - self.ui.p.start[0];
            if held && self.ui.p.released && shift.abs() > 46.0 {
                let to = if shift < 0.0 { (self.order_at + 1).min(n - 1) } else { self.order_at.saturating_sub(1) };
                if to != self.order_at { self.order_at = to; self.show_order(); self.ui.cue(Cue::Paper); }
            }
            let drag = if held && self.ui.p.down && !self.ui.p.released { -shift / w } else { 0.0 };
            let at = self.order_at as f32;
            let pos = if drag != 0.0 { let p = (at + drag).clamp(-0.2, n as f32 - 0.8); self.ui.set(id("card"), p); p } else { self.ui.spring_from(id("card"), at, at, SNAPPY) };
            self.ui.clip(area);
            for i in 0..n {
                let off = (i as f32 - pos) * w;
                if off.abs() > w { continue }
                let (who, story, pay) = { let o = &self.save.orders[i]; (o.who as usize, o.story, o.pay) };
                let q = area.moved(off, 0.0);
                self.person(g.scene.faces, who, [q.x + 50.0, q.y + 60.0], 68.0, false);
                self.ui.label(&g.gl, self.lang.t(NAMES[who]), q.x + 94.0, q.y + 42.0, 19.0, q.w - 196.0, Face::Head, Align::Left, t.ink);
                self.ui.icon(Icon::Coin, [q.x + 105.0, q.y + 68.0], 21.0, t.gold);
                self.ui.text(&g.gl, &pay.to_string(), q.x + 120.0, q.y + 68.0, 16.0, Face::Head, Align::Left, t.soft);
                let s = self.lang.t(STORY[story as usize]);
                // Long letters are written smaller.
                let size = if self.ui.wrap(s, 16.0, Face::Text, q.w - 28.0).len() > 4 { 14.0 } else { 16.0 };
                self.ui.paragraph(&g.gl, s, rect(q.x + 14.0, q.y + 100.0, q.w - 28.0, 0.0), size, Face::Text, Align::Left, t.ink);
            }
            self.ui.unclip();
            for i in 0..n {
                let on = (1.0 - (pos - i as f32).abs()).clamp(0.0, 1.0);
                self.ui.slab(rect(r.x + w - 30.0 - 18.0 * (n - i - 1) as f32, r.y + 36.0, 12.0, 12.0), 6.0, mix(t.key, t.accent, on));
            }
            if self.ui.button(&g.gl, id("accept"), rect(x + 18.0, r.y + h - 76.0, w - 36.0, 58.0), Some(Icon::Check), self.lang.t("accept"), t.main, t.on_main) {
                if self.save.work.is_some() { self.sheet(Sheet::Leave) } else {
                    let o = self.save.orders.remove(self.order_at.min(n - 1));
                    self.order_at = 0;
                    self.begin(Some(o));
                }
            }
        }
        (self.ui.alpha, self.ui.shift) = (1.0, [0.0; 2]);
        self.look_around();
    }

    fn work(&mut self, g: &mut Gfx) {
        let Some(stage) = self.stage() else { return self.go(Screen::Home) };
        let t = self.ui.theme;
        let (x, w) = self.column();
        let (safe, h) = (self.ui.safe, self.ui.h);
        let y = safe[1] + 12.0;
        if stage == Stage::Bake { return self.clock(g) }
        if stage == Stage::Mend { return self.mend(g) }
        if self.ui.key(id("back"), rect(x, y, 46.0, 46.0), Icon::Back, t.panel, t.ink) { return self.go(Screen::Home) }
        if self.ui.key(id("undo"), rect(x + w - 46.0, y, 46.0, 46.0), Icon::Undo, if self.undo.is_empty() { fade(t.panel, 0.6) } else { t.panel }, if self.undo.is_empty() { t.soft } else { t.ink }) { self.undo(); }
        let order = self.save.work.as_ref().and_then(|w| w.order.clone());
        if let Some(o) = &order {
            let r = self.wish_card();
            let (p, click) = self.ui.press(id("wish"), r);
            let q = r.scale(1.0 - 0.05 * p);
            self.ui.shadow(q, 16.0, 14.0, 0.22);
            self.ui.slab(q, 16.0, t.panel);
            if let Some(c) = &g.card { self.ui.image(c.t, rect(q.x + 5.0, q.y + 5.0, q.w - 10.0, q.h - 10.0), [0.0, 0.0, 1.0, 1.0]); }
            let made = &self.save.work.as_ref().unwrap().vase;
            let s = order::judge(made, &o.vase);
            let like = if stage == Stage::Shape { s.shape * 0.75 + s.parts * 0.25 } else { s.total };
            self.likeness(&g.gl, like, rect(x + 56.0, y, w - 112.0, 46.0));
            if click { self.learn("l_wish"); self.sheet(Sheet::Wish); }
            if stage == Stage::Shape { self.guide(&o.vase); }
            self.wishes(g, stage, &o.vase);
        }
        // The way onward.
        let e = ease((self.since - 0.15) / 0.45);
        let ph = 250.0;
        let py = h - ph - 10.0 - safe[3];
        self.ui.alpha = e;
        self.ui.shift = [0.0, 90.0 * (1.0 - e)];
        let (label, icon) = if stage == Stage::Shape { ("to_kiln", Icon::Flame) } else if order.is_some() { ("give", Icon::Gift) } else { ("to_auction", Icon::Gavel) };
        let bw = (self.ui.width(self.lang.t(label), 17.5, Face::Head) + 76.0).clamp(140.0, 230.0);
        let next = self.next_key(bw, py);
        if self.visit.is_some() || self.asking { self.paw_card(g, rect(x, py, w, ph)); }
        else if stage == Stage::Paint && order.is_none() && self.ui.button(&g.gl, id("keep"), rect(x, next.y, (next.x - x - 10.0).min(170.0), next.h), Some(Icon::Heart), self.lang.t("keep"), t.panel, t.ink) {
            (self.ui.alpha, self.ui.shift) = (1.0, [0.0; 2]);
            return self.keep();
        }
        if self.visit.is_none() && !self.asking && self.ui.button(&g.gl, id("onward"), next, Some(icon), self.lang.t(label), t.main, t.on_main) {
            if stage == Stage::Shape { self.start_baking() } else { self.hand_over() }
            (self.ui.alpha, self.ui.shift) = (1.0, [0.0; 2]);
            return;
        }
        let r = rect(x, py, w, ph);
        self.ui.shadow(r, 26.0, 24.0, 0.35);
        self.ui.slab(r, 26.0, t.panel);
        // Nothing below the panel should feel the finger.
        let tools: &[(Tool, Icon, &str)] = if stage == Stage::Shape { &SHAPING } else { &PAINTING };
        let tw = (w - 20.0) / tools.len() as f32;
        let at = tools.iter().position(|a| a.0 == self.tool).unwrap_or(0);
        let sx = self.ui.spring(id("tab"), at as f32, BOUNCY);
        let ty = r.y + ph - 74.0;
        self.ui.slab(rect(x + 10.0 + sx * tw + 3.0, ty, tw - 6.0, 64.0), 14.0, t.accent);
        for (i, (tool, icon, s)) in tools.iter().enumerate() {
            let q = rect(x + 10.0 + tw * i as f32, ty, tw, 64.0);
            let (p, click) = self.ui.press(id("tool") ^ (i as u64) << 8, q);
            let on = (1.0 - (sx - i as f32).abs()).clamp(0.0, 1.0);
            let ink = mix(t.soft, t.on_accent, on);
            self.ui.icon(*icon, [q.mid()[0], q.y + 25.0 - 2.0 * on], 29.0 + 4.0 * on - 4.0 * p, ink);
            self.ui.label(&g.gl, self.lang.t(s), q.mid()[0], q.y + 50.0, 11.5, tw - 10.0, Face::Head, Align::Center, ink);
            if click && self.tool != *tool {
                self.tool = *tool;
                self.ui.cue(Cue::Toggle);
                self.ui.set(id("options"), 0.0);
                if self.tool == Tool::Form { self.lesson_time = 0.0; }
                self.band = self.last_of();
            }
        }
        let k = self.ui.spring(id("options"), 1.0, SNAPPY);
        self.ui.alpha = e * k.clamp(0.0, 1.0);
        self.ui.shift[1] += 14.0 * (1.0 - k);
        self.options(g, rect(x + 18.0, r.y + 14.0, w - 36.0, ph - 98.0));
        (self.ui.alpha, self.ui.shift) = (1.0, [0.0; 2]);
        self.ui.grab(id("panel"), r);
        // On the wheel it turns by itself, otherwise it slows down.
        let wheel = match self.tool { Tool::Wheel | Tool::Smooth => 5.2, Tool::Form => 1.4, Tool::Carve | Tool::Parts => 0.7, _ => 0.0 };
        // While the cat is there, the wheel stands still.
        let calm = self.visit.is_some() || self.asking;
        let wheel = if calm { 0.0 } else { wheel };
        if self.visit.is_none() { self.work_touch_with(g); } else { self.hold = Hold::None; }
        if self.hold != Hold::Turn {
            let to = if self.lift.x > 0.0 || matches!(self.hold, Hold::Cut(..)) { 0.0 } else { wheel };
            // It takes a moment to get going.
            let quick = if self.visit.is_some() { 7.0 } else if to > self.spin { 1.1 } else if self.hold == Hold::None { 2.6 } else { 9.0 };
            self.spin += (to - self.spin) * (1.0 - (-self.ui.dt * quick).exp());
        }
        self.handles();
        if self.worked > 0.09 && self.teaching("l_wheel") { self.learn("l_wheel"); self.worked = 0.0; }
        if self.worked > 0.5 && self.teaching("l_pattern") { self.learn("l_pattern"); self.worked = 0.0; }
    }

    /// Whether the print of the cat may stay.
    fn paw_card(&mut self, g: &mut Gfx, panel: Rect) {
        if !self.asking { return }
        let t = self.ui.theme;
        let k = self.ui.spring(id("paws"), 1.0, SNAPPY);
        let keep = (self.ui.alpha, self.ui.shift);
        self.ui.alpha *= k.clamp(0.0, 1.0);
        self.ui.shift[1] += 40.0 * (1.0 - k);
        let r = rect(panel.x, panel.y - 130.0, panel.w, 120.0);
        self.ui.shadow(r, 24.0, 20.0, 0.35);
        self.ui.slab(r, 24.0, t.panel);
        self.ui.icon(Icon::Paw, [r.x + 34.0, r.y + 34.0], 36.0, t.main);
        self.ui.label(&g.gl, self.lang.t("paw"), r.x + 62.0, r.y + 24.0, 17.0, r.w - 78.0, Face::Head, Align::Left, t.ink);
        self.ui.label(&g.gl, self.lang.t("paw_text"), r.x + 62.0, r.y + 46.0, 13.5, r.w - 78.0, Face::Text, Align::Left, t.soft);
        let bw = (r.w - 34.0) * 0.5;
        let off = self.ui.button(&g.gl, id("pawoff"), rect(r.x + 12.0, r.y + 64.0, bw, 46.0), Some(Icon::Smooth), self.lang.t("paw_off"), t.key, t.ink);
        let on = self.ui.button(&g.gl, id("pawon"), rect(r.x + 22.0 + bw, r.y + 64.0, bw, 46.0), Some(Icon::Heart), self.lang.t("paw_keep"), t.main, t.on_main);
        self.ui.grab(id("pawcard"), r);
        (self.ui.alpha, self.ui.shift) = keep;
        if off {
            self.remember();
            self.alter(true, |w| w.paw = None);
            self.recut = true;
            self.squash.v += 2.0;
            self.ui.cue(Cue::Squish(0.6));
        }
        if on { self.ui.cue(Cue::Meow); }
        if on || off { self.asking = false; self.store = 9.0; }
    }

    /// Gold for the cracks.
    fn mend(&mut self, g: &mut Gfx) {
        let t = self.ui.theme;
        let (x, w) = self.column();
        let e = ease(self.since / 0.5);
        let h = 210.0;
        if self.ui.key(id("back"), rect(x, self.ui.safe[1] + 12.0, 46.0, 46.0), Icon::Back, t.panel, t.ink) { return self.go(Screen::Home) }
        let r = rect(x, self.ui.h - h - 12.0 - self.ui.safe[3], w, h);
        self.ui.alpha = e;
        self.ui.shift = [0.0, 80.0 * (1.0 - e)];
        self.ui.shadow(r, 26.0, 24.0, 0.35);
        self.ui.slab(r, 26.0, t.panel);
        self.ui.icon(Icon::Sparkle, [r.x + 36.0, r.y + 34.0], 34.0, t.gold);
        self.ui.label(&g.gl, self.lang.t("crack"), r.x + 62.0, r.y + 34.0, 19.0, w - 82.0, Face::Head, Align::Left, t.ink);
        self.ui.paragraph(&g.gl, self.lang.t("crack_text"), rect(r.x + 20.0, r.y + 60.0, w - 40.0, 0.0), 14.0, Face::Text, Align::Left, t.soft);
        let k = self.ui.spring(id("gold"), kiln::mended(&self.shown.cracks), SNAPPY).clamp(0.0, 1.0);
        let bar = rect(r.x + 20.0, r.y + h - 46.0, w - 208.0, 12.0);
        self.ui.flat(bar, 6.0, mix(t.key, t.ink, 0.10));
        self.ui.flat(rect(bar.x, bar.y, (bar.w * k).max(12.0), 12.0), 6.0, t.gold);
        let all = self.ui.button(&g.gl, id("goldall"), rect(r.x + w - 172.0, r.y + h - 64.0, 158.0, 48.0), None, self.lang.t("crack_rest"), t.key, t.ink);
        (self.ui.alpha, self.ui.shift) = (1.0, [0.0; 2]);
        self.ui.grab(id("panel"), r);
        if all { self.alter(true, |w| for c in &mut w.cracks { c.gold = u32::MAX; }); self.remesh = false; }
        self.work_touch_with(g);
        if self.hold != Hold::Turn { self.spin *= 1.0 - (self.ui.dt * 4.0).min(1.0); }
        if self.hold != Hold::Gold && kiln::mended(&self.shown.cracks) >= 1.0 && k > 0.985 {
            if let Some(w) = &mut self.save.work { w.stage = Stage::Paint; }
            self.undo.clear();
            self.tool = Tool::Color;
            (self.since, self.lesson_time) = (0.0, 0.0);
            self.squash.v = 4.0;
            self.store = 9.0;
            self.ui.cue(Cue::Win);
            return;
        }
        // Shows where to go on when nothing happens.
        let Some((c, i)) = kiln::open(&self.shown.cracks).filter(|_| self.lesson_time > 1.6 && self.hold == Hold::None) else { return };
        let crack = &self.shown.cracks[c];
        let n = crack.pieces() - i;
        let far = ((self.ui.time * 0.45).fract() * n.min(8) as f32) as usize;
        let [u, v] = crack.points[i + far.min(n - 1)];
        let a = u * TAU + self.angle;
        let r = self.shown.radius_at(v, u * TAU);
        let q = self.view().matrix().project_point3(self.table() + vec3(a.sin() * r, self.shown.foot() + v * self.shown.height, a.cos() * r));
        let p = [(q.x * 0.5 + 0.5) * self.ui.w + 9.0, (0.5 - q.y * 0.5) * self.ui.h + 17.0];
        let p = [self.ui.spring(id("goldx"), p[0], GENTLE), self.ui.spring(id("goldy"), p[1], GENTLE)];
        self.ui.alpha = ease((self.lesson_time - 1.6) / 0.4);
        self.ui.icon_turned(Icon::Finger, p, 46.0, -0.25, t.gold);
        self.ui.alpha = 1.0;
    }

    /// Marks on the outline of the vase which show what can be dragged.
    fn handles(&mut self) {
        self.marks.clear();
        let Some(i) = self.band else { return };
        let marks: Vec<f32> = match (self.tool, self.shown.coat.layers.get(i)) {
            (Tool::Carve, _) => self.shown.carve.get(i).map(|c| vec![c.at]).unwrap_or_default(),
            (Tool::Color, Some(Layer::Zone { from, to, .. })) if self.layer_of_color == 1 => vec![*from, *to],
            (Tool::Pattern, Some(Layer::Band { at, .. })) => vec![*at],
            _ => return,
        };
        let t = self.ui.theme;
        let m = self.view().matrix();
        let at = self.table() + Vec3::Y * self.shown.foot();
        for (end, v) in marks.into_iter().enumerate() {
            let v = v.clamp(0.0, 1.0);
            let held = match self.hold { Hold::Zone(_, what, _) => what as usize == end || what == 2, Hold::Band(..) | Hold::Cut(..) => true, _ => false };
            let k = self.ui.spring(id("mark") ^ (end as u64 + 1) << 8, if held { 1.0 } else { 0.0 }, SNAPPY).clamp(0.0, 1.0);
            for s in [-1.0, 1.0] {
                let q = m.project_point3(at + vec3(s * (self.shown.wide(v) + 0.012), v * self.shown.height, 0.0));
                let p = [(q.x * 0.5 + 0.5) * self.ui.w + s * 17.0, (0.5 - q.y * 0.5) * self.ui.h];
                self.marks.push((p, end as u8));
                let b = rect(p[0] - 15.0, p[1] - 9.0, 30.0, 18.0).grow(2.5 * k);
                self.ui.shadow(b, 9.0, 8.0, 0.35);
                self.ui.flat(b, 9.0 + 2.5 * k, t.panel);
                self.ui.flat(b.grow(-2.4), 6.8 + 2.5 * k, t.accent);
                // Ribs, as on everything which wants to be pushed.
                for y in [-2.4, 2.4] { self.ui.flat(rect(p[0] - 5.5, p[1] + y - 0.8, 11.0, 1.6), 0.8, t.on_accent); }
            }
        }
    }

    /// The mark under a finger which has just come down: whose it is, and which end.
    fn grip(&self) -> Option<(usize, u8)> {
        if !self.ui.p.pressed { return None }
        let at = self.ui.p.at;
        let far = |m: &[f32; 2]| ((m[0] - at[0]) * 0.8).hypot(m[1] - at[1]);
        let near = self.marks.iter().map(|m| (far(&m.0), m.1)).min_by(|a, b| a.0.total_cmp(&b.0))?;
        (near.0 < 26.0).then_some((self.band?, near.1))
    }

    /// How close the vase is to the wish, along the top of the screen.
    fn likeness(&mut self, gl: &Gl, like: f32, r: Rect) {
        let t = self.ui.theme;
        let k = self.ui.spring(id("like"), like, GENTLE).clamp(0.0, 1.0);
        let full = self.ui.spring(id("alike"), if like >= 0.999 { 1.0 } else { 0.0 }, SNAPPY).clamp(0.0, 1.0);
        self.ui.shadow(r, r.h * 0.30, 10.0, 0.22);
        self.ui.slab(r, r.h * 0.30, t.panel);
        let color = mix(mix(t.main, t.gold, (k * 1.6).min(1.0)), t.accent, ((k - 0.62) * 3.4).clamp(0.0, 1.0));
        self.ui.label(gl, self.lang.t("like"), r.x + 14.0, r.y + 16.0, 13.5, r.w - 84.0, Face::Text, Align::Left, t.ink);
        let right = r.x + r.w - 14.0;
        self.ui.text(gl, &format!("{}%", (k * 100.0).round()), right - 20.0 * full, r.y + 16.0, 15.0, Face::Head, Align::Right, t.ink);
        if full > 0.02 { self.ui.icon(Icon::Check, [right - 8.0, r.y + 16.0], 18.0 * full, t.accent); }
        let bar = rect(r.x + 14.0, r.y + 31.0, r.w - 28.0, 6.0);
        self.ui.flat(bar, 3.0, mix(t.key, t.ink, 0.10));
        self.ui.flat(rect(bar.x, bar.y, (bar.w * k).max(6.0), bar.h), 3.0, color);
    }

    /// The brush draws right on the picture of the vase.
    fn work_touch_with(&mut self, g: &mut Gfx) {
        let old = match self.shown.coat.layers.last() { Some(Layer::Stroke { points, .. }) => points.len(), _ => 0 };
        let layers = self.shown.coat.layers.len();
        self.work_touch();
        if self.hold == Hold::Stroke {
            if let Some(Layer::Stroke { hue, size, times, points }) = self.shown.coat.layers.last() {
                let old = if self.shown.coat.layers.len() != layers { 0 } else { old };
                for i in old..points.len() { for k in 0..*times {
                    let turn = |p: [f32; 2]| [p[0] + k as f32 / *times as f32, p[1]];
                    g.main.canvas.extend(*hue, *size, turn(points[i.saturating_sub(1)]), turn(points[i]));
                } }
                self.repaint = false;
                self.remesh = false;
            }
        }
    }

    fn wish_card(&self) -> Rect {
        let (x, _) = self.column();
        rect(x, self.ui.safe[1] + 68.0, 98.0, 112.0)
    }
    /// Under the picture of the wish: what else belongs to it now, and what is done already.
    fn wishes(&mut self, g: &mut Gfx, stage: Stage, want: &Vase) {
        let made = &self.save.work.as_ref().unwrap().vase;
        let needs = if stage == Stage::Shape { order::part_needs(made, want) } else { order::pattern_needs(&made.coat, &want.coat).0 };
        let t = self.ui.theme;
        let card = self.wish_card();
        for (i, (need, how)) in needs.into_iter().take(5).enumerate() {
            let q = rect(card.x, card.y + card.h + 8.0 + 48.0 * i as f32, 42.0, 42.0);
            let (p, click) = self.ui.press(id("need") ^ (i as u64) << 8, q);
            let c = q.scale(1.0 - 0.08 * p);
            self.ui.shadow(c, 13.0, 9.0, 0.20);
            self.ui.slab(c, 13.0, t.panel);
            self.need(g, need, c.scale(0.80), t.ink);
            let done = self.ui.spring(id("met") ^ (i as u64) << 8, if how > order::DONE { 1.0 } else { 0.0 }, BOUNCY);
            let m = [q.x + q.w - 2.0, q.y + q.h - 4.0];
            if done > 0.02 {
                let d = 18.0 * done;
                self.ui.flat(rect(m[0] - d * 0.5 - 1.5, m[1] - d * 0.5 - 1.5, d + 3.0, d + 3.0), 11.0, t.panel);
                self.ui.flat(rect(m[0] - d * 0.5, m[1] - d * 0.5, d, d), 9.0, t.accent);
                self.ui.icon(Icon::Check, m, 13.0 * done, t.on_accent);
            }
            if click {
                // Leads to the tool which makes it.
                let tool = match need { order::Need::Clay(_) => { self.form_tab = 2; Tool::Form } order::Need::Part(k, _) => { self.part = k; Tool::Parts } order::Need::Carve(_) => Tool::Carve, order::Need::Band(_) => Tool::Pattern, order::Need::Tattoo(_) => Tool::Tattoo };
                if self.tool != tool { self.tool = tool; self.ui.set(id("options"), 0.0); self.band = self.last_of(); }
                self.ui.cue(Cue::Toggle);
            }
        }
    }

    fn need(&mut self, g: &mut Gfx, need: order::Need, r: Rect, ink: [f32; 4]) {
        match need {
            order::Need::Clay(k) => self.ware(g, 9, k, r.scale(0.78)),
            order::Need::Part(k, p) => self.thumb(g, r.grow(r.w * 0.08), k, p),
            order::Need::Carve(k) => self.ui.relief(k, r, ink),
            order::Need::Band(k) => self.ui.pattern(k, r, ink),
            order::Need::Tattoo(k) => self.ui.tattoo(k, r, ink),
        }
    }

    fn next_key(&self, w: f32, panel: f32) -> Rect {
        let (x, cw) = self.column();
        rect(x + cw - w, panel - 64.0, w, 54.0)
    }

    /// Dots along the outline the customer wants.
    fn guide(&mut self, want: &Vase) {
        let view = self.view();
        let m = view.matrix();
        let at = vec3(0.0, room::TABLE + self.shown.foot(), 0.0);
        let t = self.ui.theme;
        let fresh = ease((self.since - 0.5) / 0.6);
        let lines = |v: &Vase, i: usize| v.r[i];
        for i in (0..RINGS).step_by(2) {
            let v = i as f32 / (RINGS - 1) as f32;
            let y = v * want.height;
            let mine = { let q = y / self.shown.height; if q <= 1.02 { lines(&self.shown, ((q * (RINGS - 1) as f32) as usize).min(RINGS - 1)) } else { 0.0 } };
            let off = (mine - want.r[i]).abs() / want.r[i];
            let good = (1.0 - (off - 0.04).max(0.0) * 7.0).clamp(0.0, 1.0);
            let c = mix(t.main, t.accent, good);
            for s in [-1.0, 1.0] {
                let q = m.project_point3(at + vec3(s * want.r[i], y, 0.0));
                let p = [(q.x * 0.5 + 0.5) * self.ui.w, (0.5 - q.y * 0.5) * self.ui.h];
                let d = 5.2 + 1.2 * (self.ui.time * 3.0 - i as f32 * 0.25).sin();
                self.ui.flat(rect(p[0] - d * 0.5 - 1.0, p[1] - d * 0.5 - 1.0, d + 2.0, d + 2.0), 4.0, fade([0.0, 0.0, 0.0, 0.35], fresh));
                self.ui.flat(rect(p[0] - d * 0.5, p[1] - d * 0.5, d, d), 3.0, fade(mix(c, [1.0; 4], 0.25), fresh));
            }
        }
        // And where its rim should be.
        let q = m.project_point3(at + vec3(0.0, want.height, 0.0));
        let y = (0.5 - q.y * 0.5) * self.ui.h;
        let r = want.r[RINGS - 1];
        for k in -3..=3 {
            let q = m.project_point3(at + vec3(r * k as f32 / 4.0, want.height, 0.0));
            self.ui.flat(rect((q.x * 0.5 + 0.5) * self.ui.w - 2.0, y - 2.0, 4.0, 4.0), 2.0, fade(mix(t.accent, [1.0; 4], 0.35), 0.8 * fresh));
        }
    }

    /// Where a finger can leaf through a row: over the whole width, also across the keys at its end.
    fn lane(&self, r: Rect) -> Rect {
        let (x, w) = self.column();
        rect(x, r.y, w, r.h)
    }

    /// Row of owned colours. Returns a new choice.
    fn swatches(&mut self, name: &'static str, r: Rect, at: Option<u8>, none: bool) -> Option<Option<u8>> {
        let t = self.ui.theme;
        let list = self.have(0);
        let d = r.h;
        let step = d + 6.0;
        let n = list.len() + 1 + usize::from(none);
        let off = self.ui.scroll(id(name), self.lane(r), n as f32 * step - 6.0 - r.w, 0);
        let mut out = None;
        self.ui.clip(rect(r.x - 6.0, r.y - 7.0, r.w + 12.0, r.h + 14.0));
        let mut x = r.x - off;
        if none {
            let q = rect(x, r.y, d, d);
            let (p, click) = self.ui.press(id(name) ^ 0xFFF00, q);
            self.ui.slab(q.scale(1.0 - 0.1 * p), d * 0.5, t.key);
            self.ui.icon(Icon::Close, q.mid(), d * 0.45, if at.is_none() { t.main } else { t.soft });
            if click { out = Some(None); }
            x += step;
        }
        for i in list {
            let q = rect(x, r.y, d, d);
            x += step;
            if q.x > r.x + r.w + d || q.x < r.x - d * 2.0 { continue }
            let (p, click) = self.ui.press(id(name) ^ (i as u64 + 1) << 8, q);
            let on = self.ui.spring(id(name) ^ (i as u64 + 1) << 20, if at == Some(i) { 1.0 } else { 0.0 }, BOUNCY);
            if on > 0.02 { self.ui.flat(q.grow(4.0 * on), d * 0.5 + 4.0, t.accent); self.ui.flat(q.grow(1.6 * on), d * 0.5 + 2.0, t.panel); }
            self.ui.slab(q.scale(1.0 - 0.1 * p - 0.08 * on), d * 0.5, hue_color(Hue::new(i)));
            if click { out = Some(Some(i)); self.ui.cue(Cue::Dip); }
        }
        let q = rect(x, r.y, d, d);
        let (p, click) = self.ui.press(id(name) ^ 0xFFE00, q);
        self.ui.slab(q.scale(1.0 - 0.1 * p), d * 0.5, t.key);
        self.ui.icon(Icon::Plus, q.mid(), d * 0.5, t.soft);
        self.ui.unclip();
        if click { self.shop = 0; self.sheet(Sheet::Shop); }
        out
    }

    fn tone(&mut self, g: &mut Gfx, name: &'static str, r: Rect, h: Hue) -> Option<f32> {
        let c = [-1.0, 0.0, 1.0].map(|v| hue_color(Hue { id: h.id, tint: v }));
        let v = self.ui.slider(&g.gl, id(name), r, self.lang.t("tint"), h.tint * 0.5 + 0.5, 0, Some(c))?;
        // The pure colour is easy to find again.
        let v = v * 2.0 - 1.0;
        Some(if v.abs() < 0.06 { 0.0 } else { v })
    }

    fn slide(&mut self, g: &mut Gfx, name: &'static str, r: Rect, label: &'static str, v: f32, steps: u32) -> Option<f32> {
        let s = self.lang.t(label);
        if self.ui.p.pressed && r.has([self.ui.p.at[0] - self.ui.shift[0], self.ui.p.at[1] - self.ui.shift[1]]) && self.ui.live { self.remember(); }
        self.ui.slider(&g.gl, id(name), r, s, v, steps, None)
    }

    fn options(&mut self, g: &mut Gfx, r: Rect) {
        let t = self.ui.theme;
        let half = (r.w - 18.0) * 0.5;
        match self.tool {
            Tool::Wheel | Tool::Smooth => {
                if let Some(v) = self.slide(g, "size", rect(r.x, r.y + 16.0, r.w, 40.0), "size", self.size_of, 0) { self.size_of = v; }
                let h = (self.shown.height - MIN_H) / (MAX_H - MIN_H);
                if let Some(v) = self.slide(g, "height", rect(r.x, r.y + 78.0, r.w, 40.0), "height", h, 0) { self.alter(true, |w| w.height = MIN_H + v * (MAX_H - MIN_H)); self.ui.cue(Cue::Squish(0.3)); }
            }
            Tool::Hand => {
                let items = [(Some(Icon::Plus), self.lang.t("pull")), (Some(Icon::Finger), self.lang.t("push"))];
                if let Some(i) = self.ui.choice(&g.gl, id("push"), rect(r.x, r.y + 8.0, r.w, 46.0), &items, usize::from(!self.pull_out)) { self.pull_out = i == 0; }
                if let Some(v) = self.slide(g, "size", rect(r.x, r.y + 78.0, r.w, 40.0), "size", self.size_of, 0) { self.size_of = v; }
            }
            Tool::Form => {
                let items = [(Some(Icon::Forms), self.lang.t("ready")), (Some(Icon::Sliders), self.lang.t("sizes")), (Some(Icon::Clay), self.lang.t("clay"))];
                if let Some(i) = self.ui.choice(&g.gl, id("forms"), rect(r.x, r.y, r.w, 38.0), &items, self.form_tab) { self.form_tab = i; }
                if self.form_tab == 2 { return self.clays(g, rect(r.x, r.y + 48.0, r.w, r.h - 48.0)) }
                if self.form_tab == 0 {
                    if let Some(k) = self.forms(g, rect(r.x, r.y + 50.0, r.w, 96.0)) {
                        self.remember();
                        self.alter(true, |w| w.form(k));
                        self.squash.v += 4.0;
                        self.ui.cue(Cue::Pop);
                        if self.teaching("l_form") { self.learn("l_form"); }
                    }
                    return;
                }
                let cell = |i: usize, j: usize| rect(r.x + (half + 18.0) * i as f32, r.y + 48.0 + 52.0 * j as f32, half, 40.0);
                let v = &self.shown;
                let (h, s, f, w) = ((v.height - MIN_H) / (MAX_H - MIN_H), if v.sides < 3 { 0.0 } else { (v.sides as f32 - 2.0) / 10.0 }, v.facet * 0.5 + 0.5, v.twist + 0.5);
                let mut used = false;
                if let Some(v) = self.slide(g, "f_height", cell(0, 0), "height", h, 0) { used = true; self.alter(true, |w| w.height = MIN_H + v * (MAX_H - MIN_H)); }
                if let Some(v) = self.slide(g, "f_sides", cell(1, 0), "sides", s, 10) {
                    used = true;
                    self.alter(true, |w| { w.sides = if v < 0.05 { 0 } else { 2 + (v * 10.0).round() as u8 }; if w.facet == 0.0 { w.facet = 0.8; } });
                }
                if let Some(v) = self.slide(g, "f_facet", cell(0, 1), "facet", f, 0) { used = true; self.alter(true, |w| { w.facet = v * 2.0 - 1.0; if w.sides < 3 { w.sides = 6; } }); }
                if let Some(v) = self.slide(g, "f_twist", cell(1, 1), "twist", w, 0) { used = true; let v = if (v - 0.5).abs() < 0.03 { 0.0 } else { v - 0.5 }; self.alter(true, |w| { w.twist = v; if w.sides < 3 { w.sides = 6; w.facet = 0.8; } }); }
                if used { self.ui.cue(Cue::Squish(0.3)); if self.teaching("l_form") { self.learn("l_form"); } }
            }
            Tool::Carve => {
                let list = self.have(8);
                let now = self.band.and_then(|i| self.shown.carve.get(i).copied().map(|c| (i, c)));
                if let Some(k) = self.strip("carves", rect(r.x, r.y, r.w, 46.0), 2, &list, now.map(|c| c.1.kind)) {
                    self.remember();
                    // A tap on another one changes the chosen band, unless it is the same.
                    let taken: Vec<f32> = self.shown.carve.iter().map(|c| c.at).collect();
                    let at = roomy(&taken);
                    if taken.len() < 6 {
                        self.alter(true, |w| w.carve.push(Carve { kind: k, at, width: 0.24, count: if k == 9 { 14 } else { 16 }, depth: 0.7 }));
                        self.band = Some(taken.len());
                        self.recut = true;
                        self.squash.v += 2.5;
                        self.ui.cue(Cue::Stamp);
                    } else { self.ui.cue(Cue::Refuse); }
                } else if let Some((i, c)) = now {
                    let edit = |a: &mut App, f: &mut dyn FnMut(&mut Carve)| { a.alter(true, |w| if let Some(c) = w.carve.get_mut(i) { f(c) }); a.remesh = false; };
                    if self.ui.key(id("bin"), rect(r.x + r.w - 40.0, r.y + 58.0, 40.0, 40.0), Icon::Bin, t.key, t.main) {
                        self.remember();
                        self.alter(true, |w| { w.carve.remove(i); });
                        self.recut = true;
                        self.band = self.last_of();
                        self.ui.cue(Cue::Close);
                    } else {
                        let part = (r.w - 50.0 - 18.0) * 0.5;
                        if let Some(v) = self.slide(g, "c_width", rect(r.x, r.y + 56.0, part, 40.0), "width", (c.width - 0.05) / 0.95, 0) { edit(self, &mut |c| c.width = 0.05 + v * 0.95); }
                        if let Some(v) = self.slide(g, "c_count", rect(r.x + part + 18.0, r.y + 56.0, part, 40.0), "count", (c.count as f32 - 4.0) / 36.0, 18) { edit(self, &mut |c| c.count = (4.0 + v * 36.0).round() as u8); }
                        if let Some(v) = self.slide(g, "c_depth", rect(r.x, r.y + 106.0, r.w, 40.0), "depth", c.depth * 0.5 + 0.5, 0) { let v = v * 2.0 - 1.0; edit(self, &mut |c| c.depth = if v.abs() < 0.08 { 0.08f32.copysign(v) } else { v }); }
                    }
                } else { self.hint(g, r, "carve_hint"); }
            }
            Tool::Parts => {
                let items = PART.map(|p| (None, self.lang.t(p)));
                if let Some(i) = self.ui.choice(&g.gl, id("parts"), rect(r.x, r.y, r.w, 34.0), &items, self.part) { self.part = i; }
                let k = self.part;
                let list = self.have(3 + k);
                let strip = rect(r.x, r.y + 44.0, r.w, 56.0);
                if let Some(i) = self.thumbs(g, "thumbs", strip, k, &list) {
                    self.remember();
                    self.alter(true, |w| w.parts[k] = i);
                    self.squash.v += 3.0;
                    self.ui.cue(Cue::Pop);
                }
                if k < 2 && self.shown.parts[k] > 0 {
                    let v = if k == 0 { self.shown.handle_size } else { self.shown.band_at };
                    let row = rect(r.x, r.y + 104.0, r.w, 40.0);
                    if let Some(v) = self.slide(g, if k == 0 { "p_size" } else { "p_place" }, row, if k == 0 { "size" } else { "place" }, v, 0) { self.alter(true, |w| if k == 0 { w.handle_size = v } else { w.band_at = v }); }
                }
            }
            Tool::Color => {
                let items = ["base", "zone", "fade", "accent"].map(|p| (None, self.lang.t(p)));
                if let Some(i) = self.ui.choice(&g.gl, id("layer"), rect(r.x, r.y, r.w, 34.0), &items, self.layer_of_color) { self.layer_of_color = i; self.band = self.last_of(); }
                if self.layer_of_color == 1 { return self.zones(g, r) }
                let k = self.layer_of_color;
                let c = &self.shown.coat;
                let now = [c.base, None, c.fade, c.accent][k];
                let set = |a: &mut App, h: Option<Hue>, big: bool| {
                    if big { a.remember(); a.squash.v += 1.5; }
                    a.alter(false, |w| match k { 0 => w.coat.base = h, 2 => w.coat.fade = h, _ => w.coat.accent = h });
                };
                if let Some(i) = self.swatches("pigments", rect(r.x, r.y + 47.0, r.w, 42.0), now.map(|h| h.id), true) {
                    set(self, i.map(|i| Hue { id: i, tint: now.map_or(0.0, |h| h.tint) }), true);
                    if k == 0 && i.is_some() && self.teaching("l_color") { self.learn("l_color"); }
                }
                if let Some(h) = now { if let Some(v) = self.tone(g, "tone", rect(r.x, r.y + 104.0, r.w, 40.0), h) { set(self, Some(Hue { tint: v, ..h }), false); } }
            }
            Tool::Pattern => {
                let list = self.have(1);
                let band = self.band.and_then(|i| match self.shown.coat.layers.get(i) { Some(Layer::Band { pattern, hue, width, count, .. }) => Some((i, *pattern, *hue, *width, *count)), _ => None });
                let pick = self.strip("patterns", rect(r.x, r.y, r.w, 46.0), 0, &list, band.map(|b| b.1));
                if let Some(p) = pick {
                    self.remember();
                    // Next to the others, where there is room.
                    let taken: Vec<f32> = self.shown.coat.layers.iter().filter_map(|l| if let Layer::Band { at, .. } = l { Some(*at) } else { None }).collect();
                    let at = roomy(&taken);
                    let hue = self.contrast();
                    if taken.len() < 9 { self.alter(false, |w| w.coat.layers.push(Layer::Band { pattern: p, hue, at, width: if p < 2 { 0.08 } else { 0.14 }, count: 12 })); }
                    self.band = self.last_of();
                    self.squash.v += 2.0;
                    self.ui.cue(Cue::Stamp);
                } else if let Some((i, _, hue, width, count)) = band {
                    let edit = |a: &mut App, f: &mut dyn FnMut(&mut Hue, &mut f32, &mut u8)| a.alter(false, |w| if let Some(Layer::Band { hue, width, count, .. }) = w.coat.layers.get_mut(i) { f(hue, width, count) });
                    if let Some(Some(c)) = self.swatches("bandhue", rect(r.x, r.y + 58.0, r.w - 50.0, 36.0), Some(hue.id), false) { self.remember(); self.hue = Hue::new(c); edit(self, &mut |h, _, _| *h = Hue::new(c)); }
                    if self.ui.key(id("bin"), rect(r.x + r.w - 40.0, r.y + 56.0, 40.0, 40.0), Icon::Bin, t.key, t.main) {
                        self.remember();
                        self.alter(false, |w| { w.coat.layers.remove(i); });
                        self.band = self.last_of();
                        self.ui.cue(Cue::Close);
                    } else {
                        let y = r.y + 106.0;
                        if let Some(v) = self.slide(g, "b_width", rect(r.x, y, half, 40.0), "width", (width - 0.03) / 0.37, 0) { edit(self, &mut |_, w, _| *w = 0.03 + v * 0.37); }
                        if let Some(v) = self.slide(g, "b_count", rect(r.x + half + 18.0, y, half, 40.0), "count", (count as f32 - 4.0) / 28.0, 14) { edit(self, &mut |_, _, c| *c = (4.0 + v * 28.0).round() as u8); }
                    }
                }
            }
            Tool::Tattoo => {
                let list = self.have(7);
                let now = self.band.and_then(|i| match self.shown.coat.layers.get(i) { Some(Layer::Tattoo { kind, hue, size, turn, times, .. }) => Some((i, *kind, *hue, *size, *turn, *times)), _ => None });
                if let Some(kind) = self.strip("tattoos", rect(r.x, r.y, r.w, 46.0), 1, &list, now.map(|n| n.1)) {
                    self.remember();
                    let hue = self.contrast();
                    // In the middle of the side which faces the player.
                    let (o, d) = self.view().ray(self.ui.spring_at(id("aside")), 0.0);
                    let front = (-self.angle / TAU).rem_euclid(1.0);
                    let at = [scene::touch(&self.shown, vec3(0.0, o.y, o.z), vec3(0.0, d.y, d.z), self.table(), self.angle).map_or(front, |h| h.1 / TAU).rem_euclid(1.0), 0.5];
                    if self.shown.coat.layers.iter().filter(|l| matches!(l, Layer::Tattoo { .. })).count() < 12 {
                        self.alter(false, |w| w.coat.layers.push(Layer::Tattoo { kind, hue, at, size: 0.34, turn: 0.0, times: 1 }));
                        self.band = self.last_of();
                        self.squash.v += 2.0;
                        self.ui.cue(Cue::Stamp);
                    } else { self.ui.cue(Cue::Refuse); }
                } else if let Some((i, _, hue, size, turn, times)) = now {
                    let edit = |a: &mut App, f: &mut dyn FnMut(&mut Hue, &mut f32, &mut f32, &mut u8)| a.alter(false, |w| if let Some(Layer::Tattoo { hue, size, turn, times, .. }) = w.coat.layers.get_mut(i) { f(hue, size, turn, times) });
                    if let Some(Some(c)) = self.swatches("inkhue", rect(r.x, r.y + 58.0, r.w - 50.0, 36.0), Some(hue.id), false) { self.remember(); self.hue = Hue::new(c); edit(self, &mut |h, _, _, _| *h = Hue::new(c)); }
                    if self.ui.key(id("bin"), rect(r.x + r.w - 40.0, r.y + 56.0, 40.0, 40.0), Icon::Bin, t.key, t.main) {
                        self.remember();
                        self.alter(false, |w| { w.coat.layers.remove(i); });
                        self.band = self.last_of();
                        self.ui.cue(Cue::Close);
                    } else {
                        let third = (r.w - 28.0) / 3.0;
                        let cell = |k: usize| rect(r.x + (third + 14.0) * k as f32, r.y + 106.0, third, 40.0);
                        if let Some(v) = self.slide(g, "t_size", cell(0), "size", (size - 0.08) / 0.82, 0) { edit(self, &mut |_, s, _, _| *s = 0.08 + v * 0.82); }
                        if let Some(v) = self.slide(g, "t_turn", cell(1), "turn", turn / TAU + 0.5, 0) { let v = if (v - 0.5).abs() < 0.03 { 0.0 } else { v - 0.5 }; edit(self, &mut |_, _, t, _| *t = v * TAU); }
                        if let Some(v) = self.slide(g, "t_count", cell(2), "count", (times as f32 - 1.0) / 11.0, 11) { edit(self, &mut |_, _, _, c| *c = (1.0 + v * 11.0).round() as u8); }
                    }
                } else { self.hint(g, r, "tattoo_hint"); }
            }
            Tool::Brush => {
                if let Some(Some(i)) = self.swatches("brushhue", rect(r.x, r.y + 2.0, r.w, 42.0), Some(self.hue.id), false) { self.hue = Hue::new(i); }
                if let Some(v) = self.tone(g, "brushtone", rect(r.x, r.y + 56.0, r.w, 40.0), self.hue) { self.hue.tint = v; }
                let v = self.brush;
                if let Some(v) = self.ui.slider(&g.gl, id("brush"), rect(r.x, r.y + 104.0, half, 40.0), self.lang.t("size"), v, 0, None) { self.brush = v; }
                let n = (self.repeat as f32 - 1.0) / 11.0;
                if let Some(v) = self.ui.slider(&g.gl, id("repeat"), rect(r.x + half + 18.0, r.y + 104.0, half, 40.0), self.lang.t("count"), n, 11, None) { self.repeat = (1.0 + v * 11.0).round() as u8; }
            }
            Tool::Finish => {
                let list = self.have(2);
                let wide = (r.w - 24.0) / 4.0;
                for i in 0..8usize {
                    let q = rect(r.x + (wide + 8.0) * (i % 4) as f32, r.y + 4.0 + 72.0 * (i / 4) as f32, wide, 64.0);
                    let owned = list.contains(&(i as u8));
                    let (p, click) = self.ui.press(id("finish") ^ (i as u64 + 1) << 8, q);
                    let on = self.shown.coat.finish == i as u8;
                    let k = q.scale(1.0 - 0.06 * p);
                    self.ui.slab(k, 18.0, if on { t.accent } else { t.key });
                    let ink = if on { t.on_accent } else if owned { t.ink } else { t.soft };
                    if i < 7 {
                        self.ui.icon(if owned { [Icon::Ball, Icon::Drop, Icon::Sparkle, Icon::Pattern, Icon::Coin, Icon::Moon, Icon::Star][i] } else { Icon::Plus }, [k.mid()[0], k.y + 23.0], 26.0, ink);
                        self.ui.label(&g.gl, self.lang.t(FINISH[i]), k.mid()[0], k.y + 49.0, 12.0, wide - 8.0, Face::Head, Align::Center, ink);
                    } else {
                        self.ui.icon(Icon::Shop, k.mid(), 30.0, t.gold);
                    }
                    if click {
                        if owned { self.remember(); self.alter(false, |w| w.coat.finish = i as u8); self.ui.cue(Cue::Dip); self.squash.v += 1.5; } else { self.shop = 3; self.sheet(Sheet::Shop); }
                    }
                }
            }
        }
    }

    /// Clay from other places. What is not there yet can be seen in the shop.
    fn clays(&mut self, g: &mut Gfx, r: Rect) {
        let t = self.ui.theme;
        let have = self.have(9);
        let wide = (r.w - 24.0) / 4.0;
        for i in 0..paint::CLAYS as u8 {
            let q = rect(r.x + (wide + 8.0) * i as f32, r.y + 4.0, wide, 92.0);
            let (p, click) = self.ui.press(id("clay") ^ (i as u64 + 1) << 8, q);
            let (on, own) = (self.shown.clay == i, have.contains(&i));
            let k = q.scale(1.0 - 0.06 * p);
            self.ui.slab(k, 18.0, if on { t.accent } else { t.key });
            self.ware(g, 9, i, rect(k.mid()[0] - 20.0, k.y + 11.0, 40.0, 40.0));
            if !own { self.ui.icon(Icon::Plus, [k.mid()[0] + 21.0, k.y + 17.0], 19.0, t.soft); }
            self.ui.label(&g.gl, self.lang.t(CLAY[i as usize]), k.mid()[0], k.y + 72.0, 12.5, wide - 8.0, Face::Head, Align::Center, if on { t.on_accent } else if own { t.ink } else { t.soft });
            if !click { continue }
            if own {
                self.remember();
                self.alter(true, |w| w.clay = i);
                self.squash.v += 3.0;
                self.ui.cue(Cue::Dip);
            } else { self.shop = 6; self.sheet(Sheet::Shop); self.try_on(9, i, price::clay(i)); }
        }
    }

    /// Colours for parts of the wall only.
    fn zones(&mut self, g: &mut Gfx, r: Rect) {
        let t = self.ui.theme;
        let half = (r.w - 18.0) * 0.5;
        let now = self.band.and_then(|i| match self.shown.coat.layers.get(i) { Some(Layer::Zone { hue, soft, .. }) => Some((i, *hue, *soft)), _ => None });
        let row = rect(r.x, r.y + 47.0, if now.is_some() { r.w - 100.0 } else { r.w }, 42.0);
        let mut new = None;
        if let Some(Some(c)) = self.swatches("zonehue", row, now.map(|n| n.1.id), false) {
            match now {
                Some((i, ..)) => { self.remember(); self.alter(false, |w| if let Some(Layer::Zone { hue, .. }) = w.coat.layers.get_mut(i) { *hue = Hue::new(c) }); }
                None => new = Some(Hue::new(c)),
            }
        }
        if let Some((i, hue, soft)) = now {
            if self.ui.key(id("zone_more"), rect(r.x + r.w - 88.0, r.y + 48.0, 40.0, 40.0), Icon::Plus, t.key, t.ink) { new = Some(self.contrast()); }
            if self.ui.key(id("bin"), rect(r.x + r.w - 40.0, r.y + 48.0, 40.0, 40.0), Icon::Bin, t.key, t.main) {
                self.remember();
                self.alter(false, |w| { w.coat.layers.remove(i); });
                self.band = self.last_of();
                self.ui.cue(Cue::Close);
                return;
            }
            let edit = |a: &mut App, f: &mut dyn FnMut(&mut Hue, &mut f32)| a.alter(false, |w| if let Some(Layer::Zone { hue, soft, .. }) = w.coat.layers.get_mut(i) { f(hue, soft) });
            if let Some(v) = self.tone(g, "zonetone", rect(r.x, r.y + 104.0, half, 40.0), hue) { edit(self, &mut |h, _| h.tint = v); }
            if let Some(v) = self.slide(g, "zonesoft", rect(r.x + half + 18.0, r.y + 104.0, half, 40.0), "soft", soft, 0) { edit(self, &mut |_, s| *s = v); }
        } else { self.hint(g, r, "zone_hint"); }
        if let Some(hue) = new {
            // The part which is covered least.
            let bare = |a: f32, b: f32| (0..20).filter(|i| { let v = a + (b - a) * *i as f32 / 19.0; !self.shown.coat.layers.iter().any(|l| matches!(l, Layer::Zone { from, to, .. } if (*from..*to).contains(&v))) }).count();
            let (from, to) = [(0.0, 0.3), (0.72, 1.0), (0.42, 0.6), (0.3, 0.42), (0.6, 0.72)].into_iter().rev().max_by_key(|z| bare(z.0, z.1)).unwrap();
            if self.shown.coat.layers.iter().filter(|l| l.zone()).count() < 8 {
                self.remember();
                self.alter(false, |w| w.coat.layers.push(Layer::Zone { hue, from, to, soft: 0.0 }));
                self.band = self.last_of();
                self.squash.v += 1.5;
                self.ui.cue(Cue::Dip);
                if self.teaching("l_zone") { self.learn("l_zone"); }
            } else { self.ui.cue(Cue::Refuse); }
        }
    }

    /// What to do where nothing has been chosen yet.
    fn hint(&mut self, g: &mut Gfx, r: Rect, s: &'static str) {
        let t = self.ui.theme;
        self.ui.paragraph(&g.gl, self.lang.t(s), rect(r.x + 4.0, r.y + 98.0, r.w - 8.0, 0.0), 14.0, Face::Text, Align::Left, t.soft);
    }

    /// A colour which can be seen on the vase: the last one, or the most different.
    fn contrast(&self) -> Hue {
        let clay = paint::clay_rgb(self.shown.clay);
        match self.shown.coat.base {
            None if paint::difference(self.hue.rgb(), clay) < 0.15 => Hue::new(*self.save.pigments.iter().max_by(|x, y| paint::difference(Hue::new(**x).rgb(), clay).total_cmp(&paint::difference(Hue::new(**y).rgb(), clay))).unwrap()),
            Some(b) if b.distance(self.hue) < 0.15 => Hue::new(*self.save.pigments.iter().max_by(|x, y| Hue::new(**x).distance(b).total_cmp(&Hue::new(**y).distance(b))).unwrap()),
            _ => self.hue,
        }
    }

    /// Row of patterns, tattoos or reliefs. Returns the one which was tapped.
    fn strip(&mut self, name: &'static str, r: Rect, kind: usize, list: &[u8], on: Option<u8>) -> Option<u8> {
        let t = self.ui.theme;
        let step = r.h + 6.0;
        let off = self.ui.scroll(id(name), self.lane(r), (list.len() + 1) as f32 * step - 6.0 - r.w, 0);
        self.ui.clip(r.grow(5.0));
        let mut out = None;
        for (i, p) in list.iter().enumerate() {
            let q = rect(r.x + step * i as f32 - off, r.y, r.h, r.h);
            if q.x > r.x + r.w + 9.0 || q.x + q.w < r.x - 9.0 { continue }
            let (k, click) = self.ui.press(id(name) ^ (*p as u64 + 1) << 8, q);
            let here = on == Some(*p);
            self.ui.slab(q.scale(1.0 - 0.1 * k), 14.0, if here { t.accent } else { t.key });
            let ink = if here { t.on_accent } else { t.ink };
            let q = q.scale(0.84 - 0.08 * k);
            match kind { 0 => self.ui.pattern(*p, q, ink), 1 => self.ui.tattoo(*p, q, ink), _ => self.ui.relief(*p, q, ink) }
            if click { out = Some(*p); }
        }
        let q = rect(r.x + step * list.len() as f32 - off, r.y, r.h, r.h);
        let (k, click) = self.ui.press(id(name) ^ 0xFFE00, q);
        self.ui.slab(q.scale(1.0 - 0.1 * k), 14.0, t.key);
        self.ui.icon(Icon::Plus, q.mid(), 24.0, t.soft);
        self.ui.unclip();
        if click { self.shop = [1, 2, 4][kind]; self.sheet(Sheet::Shop); }
        out
    }

    /// Ready outlines to begin with.
    fn forms(&mut self, g: &mut Gfx, r: Rect) -> Option<usize> {
        let t = self.ui.theme;
        let wide = r.h * 0.84;
        let step = wide + 8.0;
        let n = vase::FORMS.len();
        let off = self.ui.scroll(id("formstrip"), self.lane(r), n as f32 * step - 8.0 - r.w, 0);
        self.ui.clip(rect(r.x - 6.0, r.y - 4.0, r.w + 12.0, r.h + 8.0));
        let mut out = None;
        for i in 0..n {
            let q = rect(r.x + step * i as f32 - off, r.y, wide, r.h);
            if q.x > r.x + r.w + 9.0 || q.x + q.w < r.x - 9.0 { continue }
            let (k, click) = self.ui.press(id("form") ^ (i as u64 + 1) << 8, q);
            self.ui.slab(q.scale(1.0 - 0.06 * k), 16.0, t.key);
            let m = q.mid();
            let s = r.h * (0.98 - 0.06 * k);
            self.thumb(g, rect(m[0] - s * 0.5, m[1] - s * 0.5, s, s), 4 + i / 8, (i % 8) as u8);
            if click { out = Some(i); }
        }
        self.ui.unclip();
        out
    }

    /// Little pictures of handles, feet and so on.
    fn thumbs(&mut self, g: &mut Gfx, name: &'static str, r: Rect, kind: usize, list: &[u8]) -> Option<u8> {
        let t = self.ui.theme;
        let step = r.h + 6.0;
        let off = self.ui.scroll(id(name) ^ (kind as u64 + 1) << 30, self.lane(r), (list.len() + 1) as f32 * step - 6.0 - r.w, 0);
        self.ui.clip(rect(r.x - 6.0, r.y - 4.0, r.w + 12.0, r.h + 8.0));
        let mut out = None;
        for (i, p) in list.iter().enumerate() {
            let q = rect(r.x + step * i as f32 - off, r.y, r.h, r.h);
            let (k, click) = self.ui.press(id(name) ^ (*p as u64 + 1 + kind as u64 * 16) << 8, q);
            let on = self.shown.parts[kind] == *p;
            self.ui.slab(q.scale(1.0 - 0.08 * k), 17.0, if on { t.accent } else { t.key });
            if *p == 0 { self.ui.icon(Icon::Close, q.mid(), 24.0, if on { t.on_accent } else { t.soft }); } else { self.thumb(g, q.scale(0.92 - 0.08 * k), kind, *p); }
            if click { out = Some(*p); }
        }
        let q = rect(r.x + step * list.len() as f32 - off, r.y, r.h, r.h);
        let (k, click) = self.ui.press(id(name) ^ 0xFFE00, q);
        self.ui.slab(q.scale(1.0 - 0.08 * k), 17.0, t.key);
        self.ui.icon(Icon::Plus, q.mid(), 26.0, t.soft);
        self.ui.unclip();
        if click { self.shop = 5; self.sheet(Sheet::Shop); }
        out
    }

    fn thumb(&mut self, g: &mut Gfx, r: Rect, kind: usize, p: u8) {
        if let Some(c) = &g.thumbs {
            let (x, y) = (p as f32 / 8.0, kind as f32 / 6.0);
            self.ui.image(c.t, r, [x, y, x + 1.0 / 8.0, y + 1.0 / 6.0]);
        }
    }

    /// Hours pass while the vase is in the kiln, which nobody sees.
    fn clock(&mut self, g: &mut Gfx) {
        let t = self.ui.theme;
        let [begin, ring, _] = App::BAKING;
        let come = ease((self.kiln - begin * 0.35) / 0.55);
        let leave = ease((self.kiln - ring - 0.05) / 0.35);
        let k = come * (1.0 - leave);
        if k <= 0.003 { return }
        let (w, h) = (self.ui.w, self.ui.h);
        self.ui.alpha = k;
        self.ui.flat(rect(0.0, 0.0, w, h), 0.0, [0.10, 0.06, 0.03, 0.22]);
        // It rings with its whole body.
        let shake = if self.kiln > ring { (self.ui.time * 70.0).sin() * 5.0 * (1.0 - leave) } else { 0.0 };
        let m = [w * 0.5 + shake, h * 0.42];
        let r = (w * 0.27).min(118.0) * (0.75 + 0.25 * come + 0.10 * leave);
        let round = |r: f32| rect(m[0] - r, m[1] - r, r * 2.0, r * 2.0);
        self.ui.shadow(round(r + 9.0), r + 9.0, 34.0, 0.45);
        self.ui.slab(round(r + 9.0), r + 9.0, t.gold);
        self.ui.slab(round(r + 5.0), r + 5.0, mix(t.gold, [0.0, 0.0, 0.0, 1.0], 0.28));
        self.ui.flat(round(r), r, t.panel);
        self.ui.ring(m, r - 5.0, 1.2, 0.0, 1.0, fade(t.ink, 0.18));
        // How far it is.
        let done = ((self.kiln - begin * 0.5) / (ring - begin * 0.5)).clamp(0.0, 1.0);
        self.ui.ring(m, r - 11.0, 3.5, 0.0, done, t.main);
        for i in 0..60 {
            let a = TAU * i as f32 / 60.0;
            let big = i % 5 == 0;
            let (s, c) = (a.sin(), -a.cos());
            let (o, n) = (r - 19.0, if big { 11.0 } else { 4.0 });
            self.ui.line([m[0] + s * o, m[1] + c * o], [m[0] + s * (o - n), m[1] + c * (o - n)], if big { 2.6 } else { 1.2 }, fade(t.ink, if big { 0.85 } else { 0.35 }));
        }
        let turn = self.turns.fract();
        // The long hand leaves a trace when it is quick.
        let far = self.haste();
        for i in 0..10 {
            let a = (turn - i as f32 * 0.012 * far) * TAU;
            if i > 0 && far < 0.05 { break }
            let (s, c) = (a.sin(), -a.cos());
            let c2 = fade(t.ink, if i == 0 { 1.0 } else { 0.16 * far * (1.0 - i as f32 / 10.0) });
            self.ui.line([m[0] - s * r * 0.14, m[1] - c * r * 0.14], [m[0] + s * r * 0.66, m[1] + c * r * 0.66], 4.0, c2);
        }
        let a = (self.turns / 12.0).fract() * TAU;
        self.ui.line([m[0] - a.sin() * r * 0.10, m[1] + a.cos() * r * 0.10], [m[0] + a.sin() * r * 0.42, m[1] - a.cos() * r * 0.42], 6.0, t.ink);
        self.ui.flat(rect(m[0] - 7.0, m[1] - 7.0, 14.0, 14.0), 7.0, t.main);
        self.ui.flat(rect(m[0] - 2.5, m[1] - 2.5, 5.0, 5.0), 2.5, t.panel);
        let s = self.lang.t("baking");
        let sw = self.ui.width(s, 18.0, Face::Head) + 72.0;
        let b = rect(w * 0.5 - sw * 0.5, m[1] + r + 38.0, sw, 46.0);
        self.ui.shadow(b, 16.0, 12.0, 0.25);
        self.ui.slab(b, 16.0, t.panel);
        self.ui.icon(Icon::Flame, [b.x + 25.0, b.mid()[1]], 26.0 + 2.0 * (self.ui.time * 9.0).sin(), t.main);
        self.ui.text(&g.gl, s, b.x + 46.0, b.mid()[1], 18.0, Face::Head, Align::Left, t.ink);
        self.ui.alpha = 1.0;
    }

    fn result(&mut self, g: &mut Gfx) {
        let Some((s, pay, o)) = self.score.clone() else { return self.go(Screen::Home) };
        let t = self.ui.theme;
        let (x, w) = self.column();
        let e = ease(self.since / 0.5);
        let h = 362.0;
        self.coins(&g.gl, x + w, self.ui.safe[1] + 16.0);
        self.ui.alpha = e;
        self.ui.shift = [0.0, 90.0 * (1.0 - e)];
        let r = rect(x, self.ui.h - h - 12.0 - self.ui.safe[3], w, h);
        self.ui.shadow(r, 26.0, 24.0, 0.28);
        self.ui.slab(r, 26.0, t.panel);
        let stars = s.stars();
        for i in 0..5u32 {
            let due = self.since > 0.5 + 0.22 * i as f32;
            let name = id("star") ^ (i as u64) << 8;
            let on = i < stars && due;
            if on && self.since - self.ui.dt <= 0.5 + 0.22 * i as f32 { self.ui.cue(Cue::Star(i as u8)); self.squash.v += 1.6; }
            let k = self.ui.spring(name, if on { 1.0 } else { 0.0 }, BOUNCY);
            let m = [r.mid()[0] + (i as f32 - 2.0) * 52.0, r.y + 14.0 - 10.0 * (1.0 - (i as f32 - 2.0).abs() * 0.5)];
            self.ui.icon(Icon::Star, m, 50.0, t.key);
            if k > 0.01 { self.ui.icon_turned(Icon::Star, m, 54.0 * k, (1.0 - k) * 1.2, t.gold); }
        }
        let verdict = self.lang.t(["v1", "v2", "v3", "v4", "v5"][stars as usize - 1]);
        self.ui.label(&g.gl, verdict, r.mid()[0], r.y + 62.0, 22.0, w - 40.0, Face::Head, Align::Center, t.ink);
        self.person(g.scene.faces, o.who as usize, [x + 58.0, r.y + 126.0], 70.0, stars >= 3);
        self.ui.label(&g.gl, self.lang.t(NAMES[o.who as usize]), x + 58.0, r.y + 180.0, 13.0, 96.0, Face::Head, Align::Center, t.soft);
        for (i, (l, v)) in [("r_shape", s.shape), ("r_parts", s.parts), ("r_color", s.color), ("r_pattern", s.pattern)].into_iter().enumerate() {
            let y = r.y + 96.0 + 23.0 * i as f32;
            let left = x + 118.0;
            self.ui.label(&g.gl, self.lang.t(l), left, y, 13.5, 84.0, Face::Text, Align::Left, t.ink);
            // Shows what was forgotten.
            let lost: Vec<order::Need> = match i { 1 => order::part_needs(&self.shown, &o.vase), 3 => order::pattern_needs(&self.shown.coat, &o.vase.coat).0, _ => Vec::new() }.into_iter().filter(|n| n.1 <= order::DONE).map(|n| n.0).take(2).collect();
            let bar = rect(left + 90.0, y - 5.0, w - 118.0 - 90.0 - 22.0 - 25.0 * lost.len() as f32, 10.0);
            for (k, n) in lost.into_iter().enumerate() {
                let q = rect(bar.x + bar.w + 4.0 + 25.0 * k as f32, y - 10.5, 21.0, 21.0);
                self.ui.flat(q, 6.0, t.key);
                self.need(g, n, q.scale(0.86), t.ink);
            }
            self.ui.flat(bar, 5.0, mix(t.key, t.ink, 0.08));
            let k = ease((self.since - 0.3 - 0.1 * i as f32) / 0.7) * v;
            self.ui.flat(rect(bar.x, bar.y, (bar.w * k).max(10.0), 10.0), 5.0, mix(t.main, t.accent, ((v - 0.4) * 2.0).clamp(0.0, 1.0)));
        }
        let shown = (pay as f32 * ease((self.since - 0.8) / 0.8)).round() as u32;
        let y = r.y + 226.0;
        let label = self.lang.t("earned");
        let lw = self.ui.width(label, 16.0, Face::Text);
        let cx = r.mid()[0] - (lw + 90.0) * 0.5 - if gifts(&self.shown, &o).is_empty() { 0.0 } else { 34.0 };
        self.ui.text(&g.gl, label, cx, y, 16.0, Face::Text, Align::Left, t.soft);
        self.ui.icon(Icon::Coin, [cx + lw + 24.0, y], 30.0, t.gold);
        self.ui.text(&g.gl, &format!("+{shown}"), cx + lw + 44.0, y, 24.0, Face::Head, Align::Left, t.ink);
        // Why it is more than usual.
        for (i, (icon, much)) in gifts(&self.shown, &o).into_iter().enumerate() {
            let q = rect(r.x + w - 74.0, y - 16.0 - 27.0 * i as f32, 62.0, 24.0);
            self.ui.flat(q, 9.0, t.key);
            self.ui.icon(icon, [q.x + 14.0, q.mid()[1]], 18.0, if i == 0 { t.gold } else { t.main });
            self.ui.text(&g.gl, &format!("+{}%", (much * 100.0).round()), q.x + 26.0, q.mid()[1], 12.5, Face::Head, Align::Left, t.ink);
        }
        if self.ui.button(&g.gl, id("done"), rect(x + 24.0, r.y + h - 84.0, w - 48.0, 62.0), Some(Icon::Check), self.lang.t("next"), t.main, t.on_main) { self.score = None; self.go(Screen::Home); }
        (self.ui.alpha, self.ui.shift) = (1.0, [0.0; 2]);
        self.look_around();
    }

    fn sale(&mut self, g: &mut Gfx) {
        let Some(a) = &self.auction else { return self.go(Screen::Home) };
        let (price, who, bids, quiet) = (a.price, a.who, a.bids, a.quiet);
        let t = self.ui.theme;
        let (x, w) = self.column();
        self.coins(&g.gl, x + w, self.ui.safe[1] + 16.0);
        let e = if self.sold.is_some() { 1.0 } else { ease(self.since / 0.5) };
        let faces = g.scene.guests.unwrap_or(g.scene.faces);
        let h = 284.0;
        self.signs(g, e);
        self.ui.alpha = e;
        self.ui.shift = [0.0, 90.0 * (1.0 - e)];
        let r = rect(x, self.ui.h - h - 12.0 - self.ui.safe[3], w, h);
        self.ui.shadow(r, 26.0, 24.0, 0.28);
        self.ui.slab(r, 26.0, t.panel);
        // Who leads looks over the edge.
        if bids > 0 {
            let k = self.ui.spring(id("leader") ^ (bids as u64) << 8, 1.0, BOUNCY);
            self.person(faces, who, [r.mid()[0], r.y - 14.0 + 26.0 * (1.0 - k)], 72.0 * (0.6 + 0.4 * k), true);
        }
        let line = match self.sold {
            Some(_) => self.lang.t("sold").to_owned(),
            None if bids == 0 => self.lang.t("no_bids").to_owned(),
            None if quiet > 3.0 => self.lang.t("going").to_owned(),
            // Korean and Japanese put the particle right behind the name.
            None => format!("{}{}{}", self.lang.t("guests").split(',').nth(self.guests[who] as usize).unwrap_or(""), if matches!(self.lang.code(), "ja" | "ko" | "zh") { "" } else { " " }, self.lang.t("bids")),
        };
        self.ui.label(&g.gl, &line, r.mid()[0], r.y + 40.0, 17.0, w - 40.0, Face::Head, Align::Center, t.soft);
        let k = 1.0 + self.ui.spring(id("price"), 0.0, (300.0, 14.0)) * 0.6;
        let s = price.to_string();
        let sw = self.ui.width(&s, 54.0, Face::Head);
        self.ui.icon(Icon::Coin, [r.mid()[0] - sw * 0.5 - 14.0, r.y + 90.0], 52.0 * k, t.gold);
        self.ui.text(&g.gl, &s, r.mid()[0] + 24.0, r.y + 90.0, 54.0 * k, Face::Head, Align::Center, t.ink);
        // The time runs out from both sides.
        if self.sold.is_none() {
            let left = (1.0 - quiet / 5.5).clamp(0.0, 1.0);
            let bw = (w - 80.0) * left;
            self.ui.flat(rect(r.mid()[0] - (w - 80.0) * 0.5, r.y + 128.0, w - 80.0, 6.0), 4.0, t.key);
            if bids > 0 { self.ui.flat(rect(r.mid()[0] - bw * 0.5, r.y + 128.0, bw.max(8.0), 6.0), 4.0, if left < 0.45 { t.main } else { t.accent }); }
        }
        // What the others offered before, the newest first.
        let old: Vec<(usize, u32)> = self.auction.as_ref().map(|a| a.log.iter().rev().skip(1).take(4).copied().collect()).unwrap_or_default();
        let step = (w - 40.0) / 4.0;
        let slide = self.ui.spring_from(id("log") ^ (bids as u64) << 8, -1.0, 0.0, SNAPPY);
        for (i, (who, price)) in old.iter().enumerate() {
            let at = i as f32 + slide;
            let keep = self.ui.alpha;
            self.ui.alpha = e * (1.0 - (at - 2.6).max(0.0) * 0.9).min(1.0 + at.min(0.0)).clamp(0.0, 1.0);
            let m = [x + 20.0 + step * at + 20.0, r.y + 164.0];
            self.person(faces, *who, m, 32.0, false);
            self.ui.text(&g.gl, &price.to_string(), m[0] + 22.0, m[1], 16.0, Face::Head, Align::Left, t.soft);
            self.ui.alpha = keep;
        }
        if let (Some(p), true) = (self.sold, self.since < 1.6) { self.hammer(r, x + w, p); }
        let b = rect(x + 24.0, r.y + h - 82.0, w - 48.0, 62.0);
        if self.sold.is_some() {
            if self.ui.button(&g.gl, id("done"), b, Some(Icon::Check), self.lang.t("next"), t.main, t.on_main) { self.auction = None; self.sold = None; self.gone = true; self.go(Screen::Home); }
        } else if self.ui.button(&g.gl, id("sell"), b, Some(Icon::Gavel), self.lang.t("sell"), t.main, t.on_main) { self.sell(); }
        (self.ui.alpha, self.ui.shift) = (1.0, [0.0; 2]);
        self.look_around();
    }

    /// The numbers on the raised paddles.
    fn signs(&mut self, g: &mut Gfx, e: f32) {
        let m = self.view().matrix();
        for s in &g.crowd.signs {
            let p = m.project_point3(s.at);
            let q = m.project_point3(s.at + Vec3::Y * s.size);
            let (x, y) = ((p.x * 0.5 + 0.5) * self.ui.w, (0.5 - p.y * 0.5) * self.ui.h);
            let size = (q.y - p.y) * 0.5 * self.ui.h;
            let label = s.price.to_string();
            let wide = self.ui.width(&label, size, Face::Head);
            self.ui.alpha = e;
            self.ui.text(&g.gl, &label, x, y, size * (size * 0.95 / wide).min(0.62), Face::Head, Align::Center, rgb(0x3A2A20));
        }
        self.ui.alpha = 1.0;
    }

    /// The hammer falls, and the coins fly to the purse.
    fn hammer(&mut self, r: Rect, right: f32, price: u32) {
        let t = self.ui.theme;
        let s = self.since;
        let (n, from, to) = ((price / 12).clamp(5, 14), [r.mid()[0], r.y + 90.0], [right - 62.0, self.ui.safe[1] + 35.0]);
        for i in 0..n {
            let k = ((s - 0.35 - 0.045 * i as f32) / 0.75).clamp(0.0, 1.0);
            if k <= 0.0 || k >= 1.0 { continue }
            let e = k * k * (3.0 - 2.0 * k);
            let side = ((i * 37 % 11) as f32 / 5.0 - 1.0) * 70.0 * (k * PI).sin();
            let m = [from[0] + (to[0] - from[0]) * e + side, from[1] + (to[1] - from[1]) * e - 40.0 * (k * PI).sin()];
            self.ui.icon_turned(Icon::Coin, m, 30.0 - 8.0 * k, k * 5.0 + i as f32, t.gold);
        }
        // Lifted, down, up a little, down again.
        let fall = |a: f32| { let k = ((s - a) / 0.10).clamp(0.0, 1.0); k * k };
        let turn = -0.9 + 1.1 * fall(0.0) - 0.5 * ((s - 0.10) / 0.10).clamp(0.0, 1.0) * (1.0 - fall(0.22)) - 0.0;
        let keep = self.ui.alpha;
        self.ui.alpha *= (1.0 - (s - 1.1) / 0.4).clamp(0.0, 1.0);
        let m = [r.x + r.w * 0.17, r.y + 74.0];
        self.ui.icon_turned(Icon::Gavel, m, 74.0, turn, t.main);
        for a in [0.10, 0.32] {
            let k = (s - a) / 0.35;
            if (0.0..1.0).contains(&k) { self.ui.ring([m[0] + 6.0, m[1] + 30.0], 10.0 + 38.0 * k, 3.0, 0.0, 1.0, fade(t.main, 0.7 * (1.0 - k))); }
        }
        self.ui.alpha = keep;
    }

    // Sheets over everything ---------------------------------------------------

    fn sheets(&mut self, g: &mut Gfx) {
        let open = self.sheet != Sheet::None;
        let k = self.ui.spring(id("sheet"), if open { 1.0 } else { 0.0 }, (300.0, 27.0));
        if k < 0.004 && !open {
            // Also when the shop was pulled away with a card in it.
            if self.tried.take().is_some() || std::mem::take(&mut self.peek) { self.rewish = true; }
            self.aside = 0.0;
            self.ui.set(id("sheetside"), 0.0);
            return;
        }
        self.ui.live = open && self.reveal.is_none();
        let t = self.ui.theme;
        let full = rect(0.0, 0.0, self.ui.w, self.ui.h);
        self.ui.flat(full, 0.0, [0.05, 0.05, 0.04, 0.46 * k.clamp(0.0, 1.0)]);
        let which = self.last_sheet;
        let (x, w) = self.column();
        let top = self.ui.safe[1] + 40.0;
        let tall = self.ui.h - top;
        let h = match which { Sheet::Settings => 568.0f32, Sheet::Languages => 490.0, Sheet::Shop => tall, Sheet::Wish => 470.0, Sheet::Daily => 566.0, Sheet::Shelf => 470.0, _ => 226.0 }.min(tall) + self.ui.safe[3];
        // A drag at the top pulls the sheet away.
        let handle = id("handle") | FIRM;
        let y0 = self.ui.h - h;
        let held = self.ui.grab(handle, rect(0.0, y0, self.ui.w, 34.0));
        let pull = if held { (self.ui.p.at[1] - self.ui.p.start[1]).max(-20.0) } else { 0.0 };
        if held && self.ui.p.released && pull > 90.0 { self.sheet(Sheet::None); }
        let pull = self.ui.spring(id("pull"), if held && !self.ui.p.released { pull } else { 0.0 }, SNAPPY);
        // A swipe to either side leads back too: the sheet goes with the finger, and away with it.
        let me = id("swipe");
        if self.ui.live && self.ui.aside() { self.ui.p.owner = me; }
        let mut side = 0.0;
        if self.ui.p.owner == me && self.ui.p.at[0] > -999.0 {
            side = self.ui.p.at[0] - self.ui.p.start[0];
            if self.ui.p.released {
                if side.abs() > BACK {
                    if self.sheet == Sheet::Shop && self.trying.is_none() { self.learn("l_shop"); }
                    self.back();
                    if self.sheet == Sheet::None { self.aside = side.signum(); }
                }
                side = 0.0;
            }
        }
        // Only the card moves while something is tried on.
        let card = self.trying.is_some();
        let (one, two) = if card { (0.0, side) } else { (side, 0.0) };
        let gone = self.aside * (self.ui.w * 0.5 + w * 0.5 + 60.0);
        let side = self.ui.spring(id("sheetside"), if self.aside != 0.0 { gone } else { one }, if self.aside != 0.0 { (260.0, 29.0) } else { (900.0, 60.0) });
        self.ui.spring(id("cardside"), two, (900.0, 60.0));
        self.ui.shift = [side, if self.aside != 0.0 { 0.0 } else { (h + 40.0) * (1.0 - k) } + pull];
        let r = rect(x - 10.0, y0, w + 20.0, h + 60.0);
        self.ui.shadow(r, 38.0, 30.0, 0.4);
        self.ui.slab(r, 38.0, t.panel);
        self.ui.flat(rect(self.ui.w * 0.5 - 22.0, y0 + 11.0, 44.0, 5.0), 2.5, mix(t.key, t.ink, 0.2));
        let body = rect(x + 8.0, y0 + 28.0, w - 16.0, h - 28.0 - self.ui.safe[3]);
        match which {
            Sheet::Settings => self.settings(g, body),
            Sheet::Languages => self.languages(g, body),
            Sheet::Shop => self.shop(g, body),
            Sheet::Daily => self.today_sheet(g, body),
            Sheet::Shelf => self.shelf_sheet(g, body),
            Sheet::Leave => {
                self.ui.label(&g.gl, self.lang.t("leave"), body.mid()[0], body.y + 40.0, 22.0, body.w - 20.0, Face::Head, Align::Center, t.ink);
                let bw = (body.w - 12.0) * 0.5;
                if self.ui.button(&g.gl, id("yes"), rect(body.x, body.y + 98.0, bw, 60.0), None, self.lang.t("leave_yes"), t.key, t.ink) {
                    self.save.work = None;
                    let next = self.leaving.take();
                    self.sheet(Sheet::None);
                    if let Some(o) = next { self.begin(Some(o)); } else if self.screen == Screen::Orders && !self.save.orders.is_empty() {
                        let o = self.save.orders.remove(self.order_at.min(self.save.orders.len() - 1));
                        self.order_at = 0;
                        self.begin(Some(o));
                    } else { self.begin(None); }
                }
                if self.ui.button(&g.gl, id("no"), rect(body.x + bw + 12.0, body.y + 98.0, bw, 60.0), None, self.lang.t("leave_no"), t.main, t.on_main) { self.sheet(Sheet::None); self.go(Screen::Work); }
            }
            Sheet::Wish => {
                self.ui.label(&g.gl, self.lang.t("wish"), body.mid()[0], body.y + 20.0, 22.0, body.w - 20.0, Face::Head, Align::Center, t.ink);
                if let Some(c) = &g.card {
                    let ih = body.h - 100.0;
                    let iw = ih * 0.82;
                    self.ui.image(c.t, rect(body.mid()[0] - iw * 0.5, body.y + 38.0, iw, ih), [0.0, 0.0, 1.0, 1.0]);
                }
                if let Some(o) = self.save.work.as_ref().and_then(|w| w.order.clone()) {
                    // Which colours it takes, as a hint for the palette.
                    let c = &o.vase.coat;
                    let mut l: Vec<Hue> = [c.base, c.fade, c.accent].into_iter().flatten().collect();
                    l.extend(c.layers.iter().map(Layer::hue));
                    let mut seen = Vec::new();
                    l.retain(|h| { let new = !seen.contains(&h.id); seen.push(h.id); new });
                    let s = self.lang.t(FINISH[c.finish as usize]);
                    let sw = self.ui.width(s, 15.0, Face::Head);
                    let mut x = body.mid()[0] - (l.len() as f32 * 34.0 + sw + 10.0) * 0.5;
                    let y = body.y + body.h - 40.0;
                    for h in l { self.ui.slab(rect(x, y - 14.0, 28.0, 28.0), 14.0, hue_color(h)); x += 34.0; }
                    self.ui.text(&g.gl, s, x + 8.0, y, 15.0, Face::Head, Align::Left, t.soft);
                }
                // A tap or a pull downwards closes it, a finger which goes sideways turns the vase.
                if self.turn_card(body) {
                    let p = self.ui.p;
                    let (dx, dy) = ((p.at[0] - p.start[0]).abs(), p.at[1] - p.start[1]);
                    if p.at[0] > -999.0 && (dx.max(dy.abs()) < 10.0 || dy > 90.0 && dy > dx) { self.sheet(Sheet::None); }
                }
            }
            Sheet::None => {}
        }
        let outside = rect(0.0, 0.0, self.ui.w, self.ui.h);
        self.ui.grab(id("sheetbody"), rect(r.x, r.y, r.w, r.h));
        self.ui.shift = [0.0; 2];
        if open && self.ui.grab(id("outside"), outside) && self.ui.p.released && self.sheet != Sheet::None { self.sheet(Sheet::None); }
        self.ui.live = open;
    }

    /// The one vase which everybody makes today.
    fn today_sheet(&mut self, g: &mut Gfx, r: Rect) {
        let t = self.ui.theme;
        self.ui.label(&g.gl, self.lang.t("daily"), r.x, r.y + 20.0, 25.0, r.w - 60.0, Face::Head, Align::Left, t.ink);
        if self.ui.key(id("close"), rect(r.x + r.w - 42.0, r.y, 42.0, 42.0), Icon::Close, t.key, t.ink) { return self.sheet(Sheet::None) }
        let end = self.ui.paragraph(&g.gl, self.lang.t("daily_text"), rect(r.x, r.y + 50.0, r.w, 0.0), 14.5, Face::Text, Align::Left, t.soft);
        let top = r.y + 50.0 + end.max(20.0) + 8.0;
        let field = rect(r.x, top, r.w, (r.y + r.h - 144.0 - top).max(120.0));
        self.ui.slab(field, 24.0, t.key);
        if let (Some(c), true) = (&g.card, self.peek) {
            let ih = field.h - 8.0;
            self.ui.image(c.t, rect(field.mid()[0] - ih * 0.41, field.y + 4.0, ih * 0.82, ih), [0.0, 0.0, 1.0, 1.0]);
            self.turn_card(field);
        }
        let y = field.y + field.h + 24.0;
        let [last, best, row] = self.save.daily;
        let today = self.today();
        let done = last == today;
        let left = 86_400 - (self.now as u64 % 86_400);
        let row = if last + 1 >= today { row } else { 0 };
        let lines = [
            if done { format!("{}: {best}%", self.lang.t("daily_best")) } else { format!("+{}", self.daily.pay) },
            format!("{}: {row}", self.lang.t("daily_row")),
        ];
        let half = r.w * 0.5;
        for (i, s) in lines.iter().enumerate() {
            let x = r.x + half * i as f32;
            self.ui.icon([if done { Icon::Star } else { Icon::Coin }, Icon::Flame][i], [x + 12.0, y], 22.0, [t.gold, t.main][i]);
            self.ui.label(&g.gl, s, x + 28.0, y, 14.5, half - 34.0, Face::Head, Align::Left, t.ink);
        }
        let s = format!("{} {}:{:02}", self.lang.t("daily_next"), left / 3600, left / 60 % 60);
        self.ui.label(&g.gl, &s, r.mid()[0], y + 27.0, 13.5, r.w - 10.0, Face::Text, Align::Center, t.soft);
        if self.ui.button(&g.gl, id("dailygo"), rect(r.x, r.y + r.h - 72.0, r.w, 60.0), Some(if done { Icon::Refresh } else { Icon::Wheel }), self.lang.t("daily_go"), t.main, t.on_main) {
            // Whoever is at it already goes on with it.
            match self.save.work.as_ref().map(|w| w.order.as_ref().is_some_and(|o| o.day == today)) {
                Some(true) => { self.sheet(Sheet::None); self.go(Screen::Work); }
                Some(false) => { self.leaving = Some(self.daily.clone()); self.sheet(Sheet::Leave); }
                None => { self.sheet(Sheet::None); self.begin(Some(self.daily.clone())); }
            }
        }
    }

    /// The kept vases: tapping two of them lets them change places.
    fn shelf_sheet(&mut self, g: &mut Gfx, r: Rect) {
        let t = self.ui.theme;
        self.ui.label(&g.gl, self.lang.t("shelf"), r.x, r.y + 20.0, 25.0, r.w - 60.0, Face::Head, Align::Left, t.ink);
        if self.ui.key(id("close"), rect(r.x + r.w - 42.0, r.y, 42.0, 42.0), Icon::Close, t.key, t.ink) { return self.sheet(Sheet::None) }
        let n = self.save.shelf.iter().flatten().count();
        self.ui.paragraph(&g.gl, self.lang.t(if n == 6 { "shelf_full" } else { "shelf_text" }), rect(r.x, r.y + 50.0, r.w, 0.0), 14.5, Face::Text, Align::Left, t.soft);
        let top = r.y + 98.0;
        let (gw, gh) = ((r.w - 20.0) / 3.0, (r.y + r.h - 84.0 - top - 10.0) * 0.5);
        for i in 0..6 {
            let q = rect(r.x + (gw + 10.0) * (i % 3) as f32, top + (gh + 10.0) * (i / 3) as f32, gw, gh);
            let (p, click) = self.ui.press(id("kept") ^ (i as u64 + 1) << 8, q);
            let on = self.ui.spring(id("kepton") ^ (i as u64 + 1) << 8, if self.chosen == Some(i) { 1.0 } else { 0.0 }, SNAPPY).clamp(0.0, 1.0);
            let k = q.scale(1.0 - 0.05 * p);
            if on > 0.02 { self.ui.flat(k.grow(3.0 * on), 21.0, t.accent); }
            self.ui.slab(k, 18.0, t.key);
            let full = self.save.shelf[i].is_some();
            match &g.shelf {
                Some((pic, _)) if full => {
                    let s = k.w.min(k.h) - 4.0;
                    let (u, v) = ((i % 4) as f32 * 0.25, (i / 4) as f32 * 0.5);
                    self.ui.image(pic.t, rect(k.mid()[0] - s * 0.5, k.mid()[1] - s * 0.5, s, s), [u, v, u + 0.25, v + 0.5]);
                }
                _ => self.ui.icon(Icon::Vase, k.mid(), 38.0, mix(t.key, t.ink, 0.14)),
            }
            if click {
                match self.chosen {
                    Some(c) if c != i => { self.save.shelf.swap(c, i); self.chosen = None; self.store = 9.0; self.ui.cue(Cue::Stamp); }
                    Some(_) => self.chosen = None,
                    None => if full { self.chosen = Some(i); self.ui.cue(Cue::Toggle); },
                }
            }
        }
        let b = rect(r.x, r.y + r.h - 72.0, r.w, 60.0);
        let some = self.chosen.filter(|c| self.save.shelf[*c].is_some());
        let (back, ink) = if some.is_some() { (t.main, t.on_main) } else { (mix(t.key, t.panel, 0.4), t.soft) };
        if self.ui.button(&g.gl, id("keptsell"), b, Some(Icon::Gavel), self.lang.t("to_auction"), back, ink) {
            if let Some(v) = some.and_then(|c| self.save.shelf[c].take()) {
                self.chosen = None;
                self.sheet(Sheet::None);
                self.to_hall(v);
            } else { self.ui.cue(Cue::Refuse); }
        }
    }

    fn settings(&mut self, g: &mut Gfx, r: Rect) {
        let t = self.ui.theme;
        self.ui.label(&g.gl, self.lang.t("settings"), r.x, r.y + 20.0, 25.0, r.w - 60.0, Face::Head, Align::Left, t.ink);
        if self.ui.key(id("close"), rect(r.x + r.w - 42.0, r.y, 42.0, 42.0), Icon::Close, t.key, t.ink) { return self.sheet(Sheet::None) }
        let items = [(Some(Icon::Sun), self.lang.t("light")), (Some(Icon::Moon), self.lang.t("dark"))];
        let seg = rect(r.x, r.y + 56.0, r.w, 54.0);
        if self.ui.choice(&g.gl, id("theme"), seg, &items, usize::from(self.save.dark)).is_some() { self.flip = Some((self.ui.p.at, Flip::Theme)); }
        let items = [(Some(Icon::Tree), self.lang.t("nature")), (Some(Icon::House), self.lang.t("workshop"))];
        if self.ui.choice(&g.gl, id("place"), rect(r.x, r.y + 118.0, r.w, 54.0), &items, usize::from(self.save.indoors)).is_some() { self.flip = Some((self.ui.p.at, Flip::Place)); }
        let seasons = [Icon::Day, Icon::Flower, Icon::Sun, Icon::Leaf, Icon::Snow].map(|i| (Some(i), ""));
        if let Some(i) = self.ui.choice(&g.gl, id("season"), rect(r.x, r.y + 180.0, r.w, 48.0), &seasons, self.save.season as usize) { self.save.season = i as u8; self.told.1 = 0.0; }
        let y = r.y + 240.0;
        let half = (r.w - 18.0) * 0.5;
        for (i, (icon, s)) in [(Icon::Note, "music"), (Icon::Sound, "sound")].into_iter().enumerate() {
            let q = rect(r.x + (half + 18.0) * i as f32, y, half, 40.0);
            let v = if i == 0 { self.save.music } else { self.save.sound };
            self.ui.icon(icon, [q.x + 13.0, q.y + 24.0], 27.0, t.accent);
            if let Some(v) = self.ui.slider(&g.gl, id("volume") ^ (i as u64) << 8, rect(q.x + 34.0, q.y, q.w - 34.0, 40.0), self.lang.t(s), v, 0, None) { if i == 0 { self.save.music = v } else { self.save.sound = v } }
        }
        let mut y = r.y + 296.0;
        // Rows which open something.
        let name = LANGS[self.lang.at].1;
        let rows = [(Icon::Globe, "language", 0), (Icon::Shake, "haptics", 1), (Icon::Finger, "again", 2)];
        for (icon, s, what) in rows {
            // The first two share a row.
            let q = if what == 2 { rect(r.x, y, r.w, 52.0) } else { rect(r.x + (half + 18.0) * what as f32 - 4.0 * what as f32, y, half + 4.0, 52.0) };
            let (p, click) = self.ui.press(id("row") ^ (what as u64) << 8, q);
            self.ui.slab(q.scale(1.0 - 0.025 * p), 20.0, t.key);
            self.ui.icon(icon, [q.x + 26.0, q.mid()[1]], 27.0, t.accent);
            self.ui.label(&g.gl, if what == 0 { name } else { self.lang.t(s) }, q.x + 47.0, q.mid()[1], 15.5, q.w - if what == 1 { 116.0 } else { 80.0 }, Face::Head, Align::Left, t.ink);
            match what {
                                1 => {
                    let on = self.ui.spring(id("switch"), if self.save.haptics { 1.0 } else { 0.0 }, BOUNCY);
                    let b = rect(q.x + q.w - 68.0, q.mid()[1] - 15.0, 54.0, 30.0);
                    self.ui.flat(b, 15.0, mix(mix(t.key, t.ink, 0.25), t.accent, on.clamp(0.0, 1.0)));
                    self.ui.slab(rect(b.x + 3.0 + 24.0 * on, b.y + 3.0, 24.0, 24.0), 12.0, t.panel);
                }
                _ => self.ui.icon(Icon::Forward, [q.x + q.w - 22.0, q.mid()[1]], 18.0, t.soft),
            }
            if click {
                match what {
                    0 => self.sheet(Sheet::Languages),
                    1 => { self.save.haptics = !self.save.haptics; self.ui.cue(Cue::Toggle); }
                    _ => { self.save.lesson = 0; self.sheet(Sheet::None); self.go(Screen::Story(0)); }
                }
            }
            if what > 0 { y += 60.0; }
        }
        if self.check.is_some() { self.update_pill(g, rect(r.x, y, r.w, 48.0)); }
        y += 60.0;
        let bw = (r.w - 60.0) * 0.5;
        for (i, (icon, s)) in [(Icon::Github, "GitHub"), (Icon::Telegram, "Telegram")].into_iter().enumerate() {
            if self.ui.button(&g.gl, id("link") ^ (i as u64) << 8, rect(r.x + (bw + 10.0) * i as f32, y, bw, 42.0), Some(icon), s, t.key, t.ink) { self.open = Some([GITHUB, TELEGRAM][i]); }
        }
        self.ui.text(&g.gl, env!("CARGO_PKG_VERSION"), r.x + r.w, y + 21.0, 13.0, Face::Text, Align::Right, t.soft);
    }

    fn languages(&mut self, g: &mut Gfx, r: Rect) {
        let t = self.ui.theme;
        self.ui.label(&g.gl, self.lang.t("language"), r.x + 54.0, r.y + 20.0, 25.0, r.w - 60.0, Face::Head, Align::Left, t.ink);
        if self.ui.key(id("lback"), rect(r.x, r.y, 42.0, 42.0), Icon::Back, t.key, t.ink) { return self.sheet(Sheet::Settings) }
        let half = (r.w - 10.0) * 0.5;
        for i in 0..LANGS.len() {
            let q = rect(r.x + (half + 10.0) * (i % 2) as f32, r.y + 62.0 + 72.0 * (i / 2) as f32, half, 62.0);
            let (p, click) = self.ui.press(id("lang") ^ (i as u64) << 8, q);
            let on = self.ui.spring(id("langon") ^ (i as u64) << 8, if i == self.lang.at { 1.0 } else { 0.0 }, SNAPPY).clamp(0.0, 1.0);
            self.ui.slab(q.scale(1.0 - 0.04 * p), 22.0, mix(t.key, t.accent, on));
            self.ui.label(&g.gl, LANGS[i].1, q.mid()[0], q.mid()[1], 18.0, half - 20.0, Face::Head, Align::Center, mix(t.ink, t.on_accent, on));
            if click && i != self.lang.at {
                self.lang = Lang::new(i);
                self.save.lang = LANGS[i].0.into();
                self.ui.language(LANGS[i].0);
                self.ui.cue(Cue::Toggle);
            }
        }
    }

    fn shop(&mut self, g: &mut Gfx, r: Rect) {
        let live = self.ui.live;
        self.ui.live = live && self.trying.is_none();
        self.goods(g, r);
        self.ui.live = live && self.trying.is_some();
        self.offer(g, r);
        self.ui.live = live;
    }

    fn goods(&mut self, g: &mut Gfx, r: Rect) {
        let t = self.ui.theme;
        self.ui.label(&g.gl, self.lang.t(SHELVES[self.shop.min(6)].1), r.x, r.y + 21.0, 27.0, r.w - 170.0, Face::Head, Align::Left, t.ink);
        if self.ui.key(id("close"), rect(r.x + r.w - 42.0, r.y, 42.0, 42.0), Icon::Close, t.key, t.ink) { self.learn("l_shop"); return self.sheet(Sheet::None) }
        let s = format!("{}", self.coins.round() as u32);
        let cw = self.ui.width(&s, 18.0, Face::Head);
        self.ui.text(&g.gl, &s, r.x + r.w - 56.0, r.y + 21.0, 18.0, Face::Head, Align::Right, t.ink);
        self.ui.icon(Icon::Coin, [r.x + r.w - 72.0 - cw, r.y + 21.0], 26.0, t.gold);
        let items = SHELVES.map(|p| (Some(p.0), ""));
        if let Some(i) = self.ui.choice(&g.gl, id("shoptab"), rect(r.x, r.y + 54.0, r.w, 46.0), &items, self.shop) { self.shop = i; self.ui.set(id("shopin"), 0.0); }
        // Kind, number, price.
        let goods: Vec<(usize, u8, u32)> = match self.shop {
            0 => (0..PIGMENTS.len() as u8).map(|i| (0, i, price::pigment(i))).collect(),
            1 => (0..PATTERNS as u8).map(|i| (1, i, price::pattern(i))).collect(),
            2 => (0..tattoo::COUNT as u8).map(|i| (7, i, price::tattoo(i))).collect(),
            3 => (0..7).map(|i| (2, i, price::finish(i))).collect(),
            4 => (0..RELIEFS as u8).map(|i| (8, i, price::relief(i))).collect(),
            6 => (0..paint::CLAYS as u8).map(|i| (9, i, price::clay(i))).collect(),
            _ => (0..4).flat_map(|k| (1..PARTS[k] as u8).map(move |i| (3 + k, i, price::part(k, i)))).collect(),
        };
        let goods: Vec<_> = { let mut g = goods; g.sort_by_key(|x| self.owns(x.0, x.1)); g };
        let cols = ((r.w / 104.0) as usize).max(3);
        let gap = 10.0;
        let cell = (r.w - gap * (cols - 1) as f32) / cols as f32;
        let high = cell + 34.0;
        let area = rect(r.x - 8.0, r.y + 110.0, r.w + 16.0, r.h - 110.0);
        let total = goods.len().div_ceil(cols) as f32 * (high + gap) + 16.0;
        let off = self.ui.scroll(id("goods") ^ (self.shop as u64) << 8, area, total - area.h, 1);
        let come = self.ui.spring(id("shopin"), 1.0, SNAPPY);
        self.ui.clip(area);
        let alpha = self.ui.alpha;
        self.ui.alpha = alpha * come.clamp(0.0, 1.0);
        for (n, (kind, i, cost)) in goods.into_iter().enumerate() {
            let q = rect(r.x + (cell + gap) * (n % cols) as f32, area.y + 8.0 + (high + gap) * (n / cols) as f32 - off + 24.0 * (1.0 - come), cell, high);
            if q.y > area.y + area.h || q.y + q.h < area.y { continue }
            let own = self.owns(kind, i);
            let name = id("good") ^ ((kind as u64) << 16 | (i as u64 + 1) << 8);
            let (p, click) = self.ui.press(name, q);
            let k = q.scale(1.0 - 0.05 * p);
            self.ui.slab(k, 24.0, if own { mix(t.panel, t.key, 0.5) } else { t.key });
            let pic = rect(k.x + k.w * 0.18, k.y + 10.0, k.w * 0.64, k.w * 0.64);
            self.ware(g, kind, i, pic);
            if matches!(kind, 2 | 9) { self.ui.label(&g.gl, self.lang.t(if kind == 9 { CLAY[i as usize] } else { FINISH[i as usize] }), k.mid()[0], k.y + k.w * 0.80, 13.0, k.w - 12.0, Face::Head, Align::Center, t.ink); }
            let y = k.y + k.h - 20.0;
            self.ui.icon(Icon::Eye, [k.x + k.w - 19.0, y], 21.0, t.soft);
            if own {
                self.ui.icon(Icon::Check, [k.mid()[0], y], 20.0, t.accent);
            } else {
                let s = cost.to_string();
                let sw = self.ui.width(&s, 16.0, Face::Head);
                let c = if self.save.coins >= cost { t.ink } else { t.soft };
                self.ui.icon(Icon::Coin, [k.mid()[0] - sw * 0.5 - 14.0, y], 20.0, t.gold);
                self.ui.text(&g.gl, &s, k.mid()[0] - 1.0, y, 16.0, Face::Head, Align::Center, c);
            }
            if click { self.try_on(kind, i, cost); }
        }
        self.ui.alpha = alpha;
        self.ui.unclip();
    }

    /// The picture of something in the shop.
    fn ware(&mut self, g: &mut Gfx, kind: usize, i: u8, pic: Rect) {
        let t = self.ui.theme;
        match kind {
            0 => { self.ui.shadow(pic, pic.w * 0.5, 8.0, 0.25); self.ui.slab(pic, pic.w * 0.5, hue_color(Hue::new(i))); }
            1 => self.ui.pattern(i, pic.grow(5.0), t.ink),
            2 => self.ui.icon([Icon::Ball, Icon::Drop, Icon::Sparkle, Icon::Pattern, Icon::Coin, Icon::Moon, Icon::Star][i as usize], pic.mid(), pic.w * 0.85, t.accent),
            7 => self.ui.tattoo(i, pic.grow(6.0), t.ink),
            8 => self.ui.relief(i, pic.grow(4.0), t.ink),
            9 => {
                let c = paint::clay_rgb(i);
                self.ui.shadow(pic, pic.w * 0.5, 8.0, 0.25);
                self.ui.slab(pic, pic.w * 0.5, [c[0], c[1], c[2], 1.0]);
                if i == 3 { for (x, y, s) in [(-0.2, -0.16, 0.36), (0.17, 0.05, 0.28), (-0.08, 0.24, 0.24)] { self.ui.icon(Icon::Sparkle, [pic.mid()[0] + pic.w * x, pic.mid()[1] + pic.w * y], pic.w * s, rgb(0xFFF0C8)); } }
            }
            _ => self.thumb(g, pic.grow(9.0), kind - 3, i),
        }
    }

    /// Shows a thing on the vase and asks whether to buy it.
    fn try_on(&mut self, kind: usize, i: u8, cost: u32) {
        let own = self.save.work.as_ref().map(|w| w.vase.clone());
        self.trying = Some((kind, i, cost));
        self.tried = Some(((kind, i, cost), wearing(own, kind, i)));
        self.rewish = true;
        self.card_touched = false;
        self.ui.cue(Cue::Open);
    }

    fn put_back(&mut self) {
        self.trying = None;
        self.ui.cue(Cue::Close);
    }

    /// The card over the shop with the vase, the price and the question.
    fn offer(&mut self, g: &mut Gfx, r: Rect) {
        let k = self.ui.spring(id("offer"), if self.trying.is_some() { 1.0 } else { 0.0 }, (320.0, 27.0));
        if k < 0.004 && self.trying.is_none() {
            // The picture belongs to the wish again.
            if self.tried.take().is_some() { self.rewish = true; }
            return;
        }
        let Some((kind, i, cost)) = self.tried.as_ref().map(|t| t.0) else { return };
        let t = self.ui.theme;
        let own = self.owns(kind, i);
        let rich = self.save.coins >= cost;
        let (alpha, shift) = (self.ui.alpha, self.ui.shift);
        let e = k.clamp(0.0, 1.0);
        self.ui.flat(rect(0.0, -200.0, self.ui.w, self.ui.h + 260.0), 0.0, [0.05, 0.05, 0.04, 0.50 * e]);
        self.ui.alpha = alpha * e;
        self.ui.shift = [shift[0] + self.ui.spring_at(id("cardside")), shift[1] + 60.0 * (1.0 - k)];
        let w = r.w.min(380.0);
        let h = (r.h - 24.0).min(520.0);
        let c = rect(r.mid()[0] - w * 0.5, r.y + (r.h - h) * 0.5 - 8.0, w, h);
        self.ui.shadow(c, 32.0, 30.0, 0.4);
        self.ui.slab(c, 32.0, t.panel);
        // The vase on its own field, the thing itself in the corner.
        let field = rect(c.x + 12.0, c.y + 12.0, w - 24.0, h - 186.0);
        self.ui.slab(field, 24.0, t.key);
        if let Some(p) = &g.card {
            let ih = field.h - 40.0;
            self.ui.image(p.t, rect(field.mid()[0] - ih * 0.41, field.y + 4.0, ih * 0.82, ih), [0.0, 0.0, 1.0, 1.0]);
            self.turn_card(field);
        }
        let chip = rect(field.x + 10.0, field.y + 10.0, 54.0, 54.0);
        self.ui.slab(chip, 17.0, t.panel);
        self.ware(g, kind, i, rect(chip.x + 12.0, chip.y + 12.0, 30.0, 30.0));
        let s = self.lang.t("on_vase");
        let sw = self.ui.width(s, 14.0, Face::Text).min(field.w - 60.0);
        let y = field.y + field.h - 20.0;
        self.ui.icon(Icon::Eye, [field.mid()[0] - sw * 0.5 - 4.0, y], 20.0, t.soft);
        self.ui.label(&g.gl, s, field.mid()[0] - sw * 0.5 + 12.0, y, 14.0, field.w - 60.0, Face::Text, Align::Left, t.soft);
        let y = field.y + field.h;
        let keys = rect(c.x + 14.0, c.y + h - 74.0, w - 28.0, 60.0);
        let what = self.lang.t(match kind { 9 => CLAY[i as usize], 2 => FINISH[i as usize], 3..=6 => PART[kind - 3], 0 => "color", 1 => "pattern", 7 => "tattoo", _ => "carve" });
        if own {
            self.ui.label(&g.gl, what, c.mid()[0], y + 34.0, 21.0, w - 40.0, Face::Head, Align::Center, t.ink);
            self.ui.icon(Icon::Check, [c.mid()[0], y + 66.0], 24.0, t.accent);
            if self.ui.button(&g.gl, id("offerok"), keys, None, self.lang.t("close"), t.key, t.ink) { self.put_back(); }
        } else {
            self.ui.label(&g.gl, self.lang.t("buy_ask"), c.mid()[0], y + 30.0, 21.0, w - 40.0, Face::Head, Align::Center, t.ink);
            let s = cost.to_string();
            let m = c.mid()[0];
            let pw = self.ui.width(&s, 22.0, Face::Head);
            let note = if rich { format!("{} {}", self.lang.t("left"), self.save.coins - cost) } else { self.lang.t("poor").to_owned() };
            let nw = self.ui.width(&note, 14.0, Face::Text).min(w - 130.0);
            let shake = self.ui.spring(id("offerno"), 0.0, (900.0, 12.0));
            let x = m - (30.0 + pw + 14.0 + nw) * 0.5 + shake;
            self.ui.icon(Icon::Coin, [x + 12.0, y + 66.0], 26.0, t.gold);
            self.ui.text(&g.gl, &s, x + 30.0, y + 66.0, 22.0, Face::Head, Align::Left, t.ink);
            self.ui.label(&g.gl, &note, x + 44.0 + pw, y + 66.0, 14.0, w - 130.0, Face::Text, Align::Left, if rich { t.soft } else { t.main });
            let bw = (keys.w - 10.0) * 0.5;
            if self.ui.button(&g.gl, id("offerno"), rect(keys.x, keys.y, bw, keys.h), None, self.lang.t("cancel"), t.key, t.ink) { self.put_back(); }
            let (back, ink) = if rich { (t.main, t.on_main) } else { (mix(t.key, t.panel, 0.4), t.soft) };
            if self.ui.button(&g.gl, id("offeryes"), rect(keys.x + bw + 10.0, keys.y, bw, keys.h), None, self.lang.t("buy"), back, ink) && self.trying.is_some() { self.purchase(kind, i, cost); }
        }
        // Beside the card one goes back to the shelves.
        self.ui.grab(id("offerbody"), c);
        if self.ui.grab(id("offerout"), rect(0.0, 0.0, self.ui.w, self.ui.h)) && self.ui.p.released && self.trying.is_some() { self.put_back(); }
        (self.ui.alpha, self.ui.shift) = (alpha, shift);
    }

    fn purchase(&mut self, kind: usize, i: u8, cost: u32) {
        if self.owns(kind, i) { return }
        if self.save.coins < cost {
            self.ui.cue(Cue::Refuse);
            self.ui.kick(id("offerno"), 260.0);
            return;
        }
        self.save.coins -= cost;
        match kind { 0 => self.save.pigments.push(i), 1 => self.save.patterns.push(i), 2 => self.save.finishes.push(i), 7 => self.save.tattoos.push(i), 8 => self.save.carves.push(i), 9 => self.save.clays.push(i), k => self.save.parts[k - 3].push(i) }
        self.ui.cue(Cue::Coin);
        self.ui.cue(Cue::Pop);
        self.store = 9.0;
        if kind == 0 { self.hue = Hue::new(i); }
        self.trying = None;
    }

    fn owns(&self, kind: usize, i: u8) -> bool {
        match kind { 0 => self.save.pigments.contains(&i), 1 => self.save.patterns.contains(&i), 2 => self.save.finishes.contains(&i), 7 => self.save.tattoos.contains(&i), 8 => self.save.carves.contains(&i), 9 => self.save.clays.contains(&i), k => self.save.parts[k - 3].contains(&i) }
    }

    // Lessons on the screen ----------------------------------------------------

    fn teach(&mut self, g: &mut Gfx) {
        let Some(l) = self.lesson() else { return };
        if self.lesson_time < 0.7 { return }
        let t = self.ui.theme;
        let k = ease((self.lesson_time - 0.7) / 0.35);
        let (x, w) = self.column();
        let panel = self.ui.h - 260.0 - self.ui.safe[3];
        let time = self.ui.time;
        // Where the finger points, and how it moves.
        let mid = [self.ui.w * (0.5 + 0.5 * self.ui.spring_at(id("aside"))), panel * 0.62];
        let tab = |i: f32, n: f32| [x + 10.0 + (w - 20.0) * (i + 0.5) / n, panel + 200.0];
        let (point, way): ([f32; 2], [f32; 2]) = match l {
            "l_wheel" => ([mid[0] + 62.0, mid[1]], [30.0, 0.0]),
            "l_wish" => { let r = self.wish_card(); (r.mid(), [0.0, 0.0]) }
            "l_form" => (if self.tool == Tool::Form { [x + w * 0.62, panel + 112.0] } else { tab(3.0, 6.0) }, if self.tool == Tool::Form { [26.0, 0.0] } else { [0.0; 2] }),
            "l_kiln" | "l_give" => (self.next_key(150.0, panel).mid(), [0.0; 2]),
            "l_zone" => (if self.tool == Tool::Color { [x + 18.0 + (w - 36.0) * 0.375, panel + 30.0] } else { tab(0.0, 5.0) }, [0.0; 2]),
            "l_color" => (if self.tool == Tool::Color { [x + 130.0, panel + 82.0] } else { tab(0.0, 5.0) }, [0.0; 2]),
            "l_pattern" => (if self.tool == Tool::Pattern { if self.band.is_some() { mid } else { [x + 145.0, panel + 40.0] } } else { tab(1.0, 5.0) }, if self.band.is_some() && self.tool == Tool::Pattern { [0.0, 34.0] } else { [0.0; 2] }),
            "l_spin" => ([self.ui.w * 0.5, panel - 96.0], [60.0, 0.0]),
            _ => ([mid[0], self.ui.h * 0.42], [0.0; 2]),
        };
        let s = self.lang.t(l);
        let bw = (w - 116.0).min(340.0);
        let lines = self.ui.wrap(s, 14.5, Face::Text, bw - 28.0).len() as f32;
        let bh = lines * 19.5 + 62.0;
        // Beside the wish, above the vase.
        let by = if l == "l_shop" { self.ui.h * 0.5 } else { self.ui.safe[1] + 66.0 };
        let bx = if l == "l_shop" { (self.ui.w - bw) * 0.5 } else { x + w - bw };
        self.ui.alpha = k;
        self.ui.shift = [0.0, -16.0 * (1.0 - k)];
        let b = rect(bx, by, bw, bh);
        self.ui.live = true;
        self.ui.shadow(b, 18.0, 20.0, 0.4);
        self.ui.slab(b, 18.0, t.accent);
        self.ui.paragraph(&g.gl, s, rect(b.x + 14.0, b.y + 12.0, b.w - 28.0, 0.0), 14.5, Face::Text, Align::Left, t.on_accent);
        let next = rect(b.x + b.w - 112.0, b.y + b.h - 44.0, 100.0, 34.0);
        let done = self.ui.button(&g.gl, id("teach"), next, None, self.lang.t("next"), t.on_accent, t.accent);
        let skip = rect(b.x + 6.0, b.y + b.h - 44.0, 96.0, 34.0);
        let (_, stop) = self.ui.press(id("noteach"), skip);
        if k > 0.5 { self.bubble = Some([next, skip, b]); }
        self.ui.label(&g.gl, self.lang.t("skip"), b.x + 16.0, skip.mid()[1], 13.5, 90.0, Face::Text, Align::Left, fade(t.on_accent, 0.75));
        self.ui.shift = [0.0; 2];
        let beat = (time * 0.7).fract();
        let ring = 16.0 + 26.0 * beat;
        if way == [0.0; 2] { self.ui.ring(point, ring, 4.0, 0.0, 1.0, fade(t.gold, 1.0 - beat)); }
        let move_ = (time * 2.4).sin();
        let tap = if way == [0.0; 2] { (time * 0.7 * TAU).cos().max(0.0) * 7.0 } else { 0.0 };
        let p = [point[0] + way[0] * move_ + 9.0, point[1] + way[1] * move_ + 17.0 + tap];
        self.ui.shadow(rect(p[0] - 12.0, p[1] - 10.0, 26.0, 30.0), 13.0, 12.0, 0.3);
        self.ui.icon_turned(Icon::Finger, p, 46.0, -0.25, t.gold);
        self.ui.alpha = 1.0;
        if done { self.learn(l); }
        if stop { self.save.lesson = (1 << LESSONS.len()) - 1; self.store = 9.0; }
    }

    // Picture ------------------------------------------------------------------

    fn paint(&mut self, g: &mut Gfx, to: Option<glow::Framebuffer>) {
        let (w, h) = self.size;
        if self.remesh || self.repaint { g.main.canvas.shape(&self.shown); }
        if self.remesh { g.main.shape(&g.gl, &self.shown); }
        if self.repaint { g.main.canvas.redraw(&self.shown.coat); }
        // Relief takes longer, so a moving finger does not ask for it in every frame.
        self.cut_wait -= self.ui.dt;
        if self.recut && self.cut_wait <= 0.0 {
            g.main.canvas.carve(&self.shown);
            self.recut = false;
            self.cut_wait = if g.scene.good { 0.03 } else { 0.12 };
        }
        (self.remesh, self.repaint) = (false, false);
        let wish = if let Some((_, v)) = &self.tried { Some(v.clone()) } else if self.peek { Some(self.daily.vase.clone()) } else if self.screen == Screen::Work { self.save.work.as_ref().and_then(|w| w.order.as_ref()).map(|o| o.vase.clone()) } else { None };
        if let Some(v) = &wish {
            if self.rewish {
                g.wish.dress(&g.gl, v);
                self.rewish = false;
            }
            self.portrait(g, v);
        }
        let asked = self.score.as_ref().map(|s| &s.2).or(self.save.work.as_ref().and_then(|w| w.order.as_ref())).is_some_and(|o| o.vase.parts.iter().any(|p| *p != 0));
        if g.thumbs.is_none() && (matches!(self.tool, Tool::Parts | Tool::Form) || self.sheet == Sheet::Shop || asked) { self.draw_thumbs(g); }
        if self.last_sheet == Sheet::Shelf && self.sheet == Sheet::Shelf && g.shelf.as_ref().is_none_or(|s| s.1 != self.save.shelf) && g.scene.settled(&self.save.shelf) {
            let t = g.shelf.take().map(|s| s.0).or_else(|| Target::new(&g.gl, 1024, 512));
            if let Some(t) = t { g.scene.portraits(&g.gl, &t); g.shelf = Some((t, self.save.shelf.clone())); }
        }
        let view = self.view();
        let gl = &g.gl;
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, to);
            gl.viewport(0, 0, w, h);
            let c = self.ui.theme.start;
            gl.clear_color(c[0], c[1], c[2], 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
        // Behind the closed curtain there is nothing to see.
        let intro = self.screen == Screen::Intro;
        if !intro || self.since > self.opens - 0.1 || self.frames < 3 {
            g.scene.draw(gl, &view, (w, h), to, &mut g.life, &mut g.crowd, self.soft);
            self.pot(g, &view);
            if !g.life.leg.i.is_empty() { g.scene.furry(&g.gl, &view, &g.life.leg, vec3(0.4, -0.7, 0.0)); }
        }
        self.ui.end(&g.gl);
        if intro {
            // The wheel and its clay stand before the curtain, on the very place where the room has them.
            unsafe {
                g.gl.enable(glow::DEPTH_TEST);
                g.gl.depth_mask(true);
                g.gl.clear(glow::DEPTH_BUFFER_BIT);
            }
            let come = 1.0 - ease((self.since - 0.05) / 0.6);
            let mut view = view;
            view.shift[1] -= 1.3 * come * come;
            self.pot(g, &view);
        }
    }

    /// The head of the wheel and what stands on it.
    fn pot(&self, g: &mut Gfx, view: &View) {
        let gl = &g.gl;
        g.scene.turning(gl, view, self.angle);
        let k = self.squash.x.clamp(-0.4, 0.4) * 0.22;
        let shade = (1.0 - self.lift.x * 3.0).clamp(0.0, 1.0) * 0.62;
        if shade > 0.01 { g.scene.shadow(gl, view, vec3(0.0, room::TABLE, 0.0), self.shown.r[0].max(0.05), shade); }
        g.scene.vase(gl, view, &mut g.main, &self.shown, &self.look, turn(self.table(), self.angle), [1.0 + k, 1.0 - k * 0.5], 0.0);
    }

    /// The wish on its card, in a small picture of its own.
    fn portrait(&mut self, g: &mut Gfx, v: &Vase) {
        if g.card.is_none() { let n = if g.scene.good { 1024 } else { 512 }; g.card = Target::new(&g.gl, n, n); }
        let Some(c) = &g.card else { return };
        // On slow phones every second frame is enough.
        if !g.scene.good && self.frames % 2 == 1 { return }
        unsafe {
            g.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(c.fbo));
            g.gl.viewport(0, 0, c.w, c.h);
            g.gl.clear_color(0.0, 0.0, 0.0, 0.0);
            g.gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
        let mid = room::TABLE + (v.foot() + v.height) * 0.5;
        let far = 1.75 * ((v.foot() + v.height) / 0.62).max(0.8);
        let view = View { eye: vec3(0.0, mid + 0.22, far), at: vec3(0.0, mid + 0.01, 0.0), fov: 0.42, aspect: 0.82, shift: [0.0; 2] };
        g.scene.vase(&g.gl, &view, &mut g.wish, v, &Look::DONE, turn(vec3(0.0, room::TABLE, 0.0), self.card_angle), [1.0; 2], 0.0);
        c.smooth(&g.gl);
    }

    fn draw_thumbs(&mut self, g: &mut Gfx) {
        let Some(c) = Target::new(&g.gl, 2048, 1536) else { return };
        unsafe {
            g.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(c.fbo));
            g.gl.clear_color(0.0, 0.0, 0.0, 0.0);
            g.gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
        let mut m = Model::new(&g.gl);
        for k in 0..4 {
            for i in 1..PARTS[k] as u8 {
                let mut v = Vase::lump();
                for (j, r) in v.r.iter_mut().enumerate() { let t = j as f32 / (RINGS - 1) as f32; *r = 0.10 + 0.045 * (t * PI * 1.1).sin(); }
                v.height = 0.36;
                v.parts[k] = i;
                v.coat.accent = Some(Hue::new(2));
                v.coat.base = Some(Hue { id: 0, tint: -0.08 });
                m.dress(&g.gl, &v);
                unsafe { g.gl.viewport(i as i32 * 256, k as i32 * 256, 256, 256) };
                // Close to what matters.
                let (y, far) = [(0.20, 1.35), (0.22, 0.95), (0.06, 0.95), (0.36, 0.95)][k];
                let view = View { eye: vec3(0.0, room::TABLE + y + 0.26, far), at: vec3(0.0, room::TABLE + y, 0.0), fov: 0.42, aspect: 1.0, shift: [0.0; 2] };
                g.scene.vase(&g.gl, &view, &mut m, &v, &Look::DONE, turn(vec3(0.0, room::TABLE, 0.0), if k == 0 && i == 3 { 0.5 } else { 0.0 }), [1.0; 2], 0.0);
            }
        }
        for i in 0..vase::FORMS.len() {
            let mut v = Vase::lump();
            v.form(i);
            m.dress(&g.gl, &v);
            unsafe { g.gl.viewport((i % 8) as i32 * 256, (4 + i / 8) as i32 * 256, 256, 256) };
            let view = View { eye: vec3(0.0, room::TABLE + 0.42, 1.85), at: vec3(0.0, room::TABLE + v.height * 0.5 + 0.005, 0.0), fov: 0.42, aspect: 1.0, shift: [0.0; 2] };
            g.scene.vase(&g.gl, &view, &mut m, &v, &Look { print: 0.35, ..Look::RAW }, turn(vec3(0.0, room::TABLE, 0.0), 0.0), [1.0; 2], 0.0);
        }
        c.smooth(&g.gl);
        g.thumbs = Some(c);
    }

    // For screenshots and tests --------------------------------------------------

    pub fn debug(&mut self, what: &str) {
        self.save.met = true;
        let all = |a: &mut App| {
            a.save.pigments = (0..PIGMENTS.len() as u8).collect();
            a.save.patterns = (0..PATTERNS as u8).collect();
            a.save.finishes = (0..7).collect();
            a.save.tattoos = (0..tattoo::COUNT as u8).collect();
            a.save.carves = (0..RELIEFS as u8).collect();
            a.save.parts = PARTS.map(|n| (0..n as u8).collect());
            a.save.clays = (0..paint::CLAYS as u8).collect();
        };
        let (what, extra) = what.split_once(':').unwrap_or((what, ""));
        if what != "lesson" && what != "story" { self.save.lesson = (1 << LESSONS.len()) - 1; }
        if extra.contains("rich") { all(self); self.save.coins = 640; self.save.done = 9; self.save.orders.clear(); for _ in 0..3 { let o = Order::random(&mut self.rng, &self.save); self.save.orders.push(o); } }
        if extra.contains("cat") { self.cat = Some(extra.to_string()); }
        if extra.contains("indoors") { self.save.indoors = true; if let Some(g) = &mut self.gfx { g.scene.place = Place::Workshop; } }
        for (i, name) in ["spring", "summer", "autumn", "winter"].into_iter().enumerate() { if extra.contains(name) {
            self.save.season = i as u8 + 1;
            self.forced = Some(nature::weather(i as u8, (0..).map(|k| k * 420).find(|k| nature::weather(i as u8, *k).grey() == 0.0).unwrap()));
        } }
        if let Some(w) = &mut self.forced { if extra.contains("rain") { w.rain = 1.0; } if extra.contains("snow") { w.snow = 1.0; } self.weather = *w; }
        if extra.contains("kept") { for i in 0..if extra.contains("some") { 3 } else { 6 } { let v = Order::daily(20_000 + i as u32 * 7).vase; self.save.shelf[i] = Some(v); } }
        let order = self.save.orders.first().cloned();
        match what {
            "daily" => { self.go(Screen::Home); (self.peek, self.rewish) = (true, true); if extra.contains("done") { self.save.daily = [self.today(), 94, 3]; } self.sheet(Sheet::Daily); }
            "shelf" => { self.go(Screen::Home); self.chosen = Some(1); self.sheet(Sheet::Shelf); }
            "intro" => return,
            "story" => self.screen = Screen::Story(0),
            "home" => { self.save.done += extra.chars().find_map(|c| c.to_digit(10)).unwrap_or(0); self.go(Screen::Home) }
            "orders" => self.go(Screen::Orders),
            "empty" => { self.save.orders.clear(); self.save.wait = 90.0; self.go(Screen::Orders); }
            "shop" => { self.go(Screen::Home); self.shop = extra.chars().find_map(|c| c.to_digit(10)).unwrap_or(0) as usize; self.sheet(Sheet::Shop); if extra.contains("try") { let (k, i, c) = [(0, 13, 45), (1, 7, 54), (7, 9, 67), (2, 5, 160), (8, 6, 86), (3, 2, 77), (9, 3, 220)][self.shop.min(6)]; self.try_on(k, i, c); } }
            "settings" => { self.go(Screen::Home); self.sheet(Sheet::Settings); }
            "languages" => { self.go(Screen::Home); self.sheet(Sheet::Languages); }
            "leave" => { self.go(Screen::Home); self.sheet(Sheet::Leave); }
            "work" | "lesson" | "kiln" | "paint" | "wish" | "result" | "auction" | "mend" => {
                self.begin(if what == "auction" || extra.contains("free") { None } else { order.clone() });
                let i = extra.chars().find_map(|c| c.to_digit(10)).unwrap_or(0) as usize;
                if what == "wish" { self.sheet(Sheet::Wish); }
                if extra.contains("shop") { self.sheet(Sheet::Shop); self.try_on(0, 13, 45); }
                if matches!(what, "work" | "lesson") {
                    self.lift.x = 0.0;
                    self.tool = SHAPING[i % 6].0;
                    if extra.contains("rich") && !extra.contains("bare") { let v = order.clone().unwrap().vase; self.alter(true, |w| { w.r = v.r; w.height = v.height; w.sides = v.sides; w.facet = v.facet; w.twist = v.twist; w.parts = v.parts; w.carve = v.carve; }); self.recut = true; }
                    self.band = self.last_of();
                }
                if extra.contains("paw") { (self.cat_due, self.spin) = (Some(0.3), 0.0); }
                if extra.contains("clay") { self.form_tab = 2; let k = order.as_ref().map_or(1, |_| i as u8 % 4); self.alter(true, |w| { w.form(1); w.clay = k; }); self.tool = Tool::Form; }
                if what == "kiln" { self.lift.x = 0.0; self.start_baking(); }
                if matches!(what, "paint" | "result" | "auction" | "mend") {
                    let mut v = order.unwrap().vase;
                    if what == "paint" && !extra.contains("done") { v.coat = Default::default(); }
                    // Something is missing.
                    if extra.contains("lost") { (v.parts, v.coat.layers) = ([0; 4], Vec::new()); v.carve.clear(); }
                    if extra.contains("clay") { (v.clay, v.coat) = (i as u8 % 4, Default::default()); v.carve.clear(); }
                    if extra.contains("gold") || what == "mend" { v.cracks = kiln::split(&v, -self.angle / TAU, &mut self.rng); }
                    if extra.contains("gold") { for c in &mut v.cracks { c.gold = if what == "mend" { 0b11111 } else { u32::MAX }; } v.paw = Some([0.5, 0.4]); }
                    let w = self.save.work.as_mut().unwrap();
                    (w.vase, w.stage) = (v, if what == "mend" { Stage::Mend } else { Stage::Paint });
                    self.lift.x = 0.0;
                    self.show_work();
                    self.tool = PAINTING[i % 5].0;
                    if extra.contains("zone") { self.layer_of_color = 1; }
                    self.band = self.last_of();
                    if !matches!(what, "paint" | "mend") { self.hand_over(); }
                }
            }
            _ => {}
        }
        let c = self.goal();
        for (s, v) in self.camera.iter_mut().zip(c) { s.x = v; }
    }

    /// As on devices which are too slow for everything.
    pub fn plain(&mut self) {
        if let Some(g) = &mut self.gfx { g.scene.good = false; }
    }

    /// The icon of the app: a vase in front of a plain wall, over the whole surface.
    pub fn draw_icon(&mut self, dark: bool) {
        let Some(mut g) = self.gfx.take() else { return };
        let mut v = Vase::lump();
        for (j, r) in v.r.iter_mut().enumerate() {
            let t = j as f32 / (RINGS - 1) as f32;
            *r = 0.075 + 0.115 * (-((t - 0.36) / 0.26).powi(2)).exp() + 0.035 * ((t - 0.86) / 0.14).max(0.0).powi(2);
        }
        v.height = 0.47;
        v.parts = [1, 0, 0, 0];
        let (base, mark) = if dark { (Hue { id: 2, tint: 0.0 }, Hue::new(0)) } else { (Hue::new(2), Hue::new(0)) };
        v.coat.base = Some(base);
        v.coat.finish = 2;
        v.coat.layers = vec![Layer::Band { pattern: 0, hue: mark, at: 0.60, width: 0.05, count: 12 }, Layer::Band { pattern: 3, hue: mark, at: 0.38, width: 0.16, count: 10 }];
        g.main.dress(&g.gl, &v);
        let (w, h) = self.size;
        let c = if dark { [0.165, 0.137, 0.114] } else { [0.918, 0.851, 0.753] };
        unsafe {
            g.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            g.gl.viewport(0, 0, w, h);
            g.gl.clear_color(c[0], c[1], c[2], 1.0);
            g.gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
        g.scene.night = false;
        let at = vec3(0.0, room::TABLE, 0.0);
        let view = View { eye: vec3(0.0, room::TABLE + 0.46, 2.35), at: vec3(0.0, room::TABLE + 0.225, 0.0), fov: 0.42, aspect: 1.0, shift: [0.0; 2] };
        g.scene.shadow(&g.gl, &view, at, 0.12, 0.5);
        g.scene.vase(&g.gl, &view, &mut g.main, &v, &Look::DONE, turn(at, 0.0), [1.0; 2], 0.0);
        self.gfx = Some(g);
    }

    pub fn state(&self) -> (Screen, Sheet, Option<Stage>, u32) {
        (self.screen, self.sheet, self.stage(), self.save.coins)
    }
}

/// Seconds since 1970 by the clock of the device.
fn clock() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

/// What is paid on top: gold in the cracks for everybody, the print of a paw for those who love cats.
fn gifts(v: &Vase, o: &Order) -> Vec<(Icon, f32)> {
    let gold = (!v.cracks.is_empty()).then_some((Icon::Sparkle, 0.30));
    let paw = (v.paw.is_some() && o.loves_cats()).then_some((Icon::Paw, 0.20));
    gold.into_iter().chain(paw).collect()
}

/// Where on the wall is most room next to what is there already.
fn roomy(taken: &[f32]) -> f32 {
    let room = |v: f32| taken.iter().map(|t| (t - v).abs()).fold(0.6, f32::min) + 0.001 * (1.0 - (v - 0.5).abs());
    [0.5, 0.25, 0.75, 0.38, 0.62, 0.12, 0.88].into_iter().max_by(|a: &f32, b: &f32| room(*a).total_cmp(&room(*b))).unwrap()
}

const NAMES: [&str; PEOPLE] = ["c0", "c1", "c2", "c3", "c4", "c5", "c6", "c7", "c8", "c9"];
const STORY: [&str; order::STORIES + 4 * order::SEASONAL] = ["s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10", "s11", "s12", "s13", "s14", "s15", "s16", "s17", "s18", "s19", "s20", "s21", "s22", "s23", "s24", "s25", "s26", "s27"];

#[cfg(test)]
mod tests {
    use super::*;

    /// A swipe over the big picture of the wish turns its vase, and nothing else.
    #[test]
    fn a_swipe_turns_the_vase_in_the_picture() {
        let mut a = App::new("en", "", 1);
        let r = rect(0.0, 300.0, 380.0, 400.0);
        let step = |a: &mut App, kind, x: f32, y: f32| {
            a.ui.touch(kind, 0, x, y);
            a.ui.begin(1.0 / 60.0);
            a.turn_by_itself(1.0 / 60.0);
            let back = a.ui.aside();
            (a.turn_card(r), back)
        };
        step(&mut a, Touch::Down, 300.0, 500.0);
        let from = a.card_angle;
        for i in 1..=20 { assert_eq!(step(&mut a, Touch::Move, 300.0 - 10.0 * i as f32, 500.0), (false, false)); }
        assert!((a.card_angle - from + 2.2).abs() < 1e-3, "{}", a.card_angle - from);
        assert!(step(&mut a, Touch::Up, 100.0, 500.0).0);
        // It glides on the same way.
        let end = a.card_angle;
        a.ui.begin(1.0 / 60.0);
        a.turn_by_itself(1.0 / 60.0);
        assert!(a.card_spin < -1.0 && a.card_angle < end);
    }

    #[test]
    fn nothing_is_bought_without_a_yes() {
        let mut a = App::new("en", "", 1);
        a.save.coins = 100;
        let new = (0..PIGMENTS.len() as u8).find(|i| !a.owns(0, *i)).unwrap();
        a.sheet(Sheet::Shop);
        // Looking at it costs nothing, and "back" only closes the card.
        a.try_on(0, new, 60);
        assert!(a.save.coins == 100 && !a.owns(0, new) && a.trying.is_some());
        assert!(a.back() && a.trying.is_none() && a.sheet == Sheet::Shop);
        a.try_on(0, new, 60);
        a.purchase(0, new, 60);
        assert!(a.save.coins == 40 && a.owns(0, new) && a.trying.is_none());
        // Not twice, and not without coins.
        a.purchase(0, new, 60);
        assert_eq!(a.save.coins, 40);
        let tattoo = (0..tattoo::COUNT as u8).find(|i| !a.owns(7, *i)).unwrap();
        a.purchase(7, tattoo, 41);
        assert!(a.save.coins == 40 && !a.owns(7, tattoo));
    }

    #[test]
    fn gold_and_paws_only_add() {
        let mut a = App::new("en", "", 4);
        let mut rng = Rng::new(9);
        for k in 0..40 {
            let mut o = Order::random(&mut rng, &a.save);
            o.who = k % PEOPLE as u8;
            let mut pay = [0; 2];
            for (i, p) in pay.iter_mut().enumerate() {
                let mut v = o.vase.clone();
                if i == 1 { v.cracks = kiln::split(&v, 0.2, &mut rng); v.paw = Some([0.1, 0.5]); }
                a.save.work = Some(Work { vase: v, stage: Stage::Paint, order: Some(o.clone()) });
                let before = a.save.coins;
                a.hand_over();
                *p = a.save.coins - before;
                assert_eq!(a.score.as_ref().unwrap().0.stars(), 5);
            }
            assert!(pay[1] as f32 > pay[0] as f32 * 1.25, "{pay:?}");
        }
    }

    #[test]
    fn the_vase_of_the_day_is_paid_once_and_counts_days() {
        let mut a = App::new("en", "", 5);
        let mut make = |day: u32| {
            let o = Order::daily(day);
            a.save.work = Some(Work { vase: o.vase.clone(), stage: Stage::Paint, order: Some(o.clone()) });
            // Whatever it needs is there, also for a beginner.
            assert!(o.vase.coat.layers.iter().all(|l| a.have(0).contains(&l.hue().id)) && a.have(2).contains(&o.vase.coat.finish) && a.have(9).contains(&o.vase.clay));
            for k in 0..4 { assert!(a.have(3 + k).contains(&o.vase.parts[k])); }
            let before = a.save.coins;
            a.hand_over();
            (a.save.coins - before, a.save.daily)
        };
        let (first, again, next, late) = (make(20_500), make(20_500), make(20_501), make(20_510));
        assert!(again.0 * 4 < first.0 && first.1 == [20_500, 100, 1] && again.1[2] == 1);
        assert!(next.1[2] == 2 && late.1[2] == 1);
        // Afterwards it is given back.
        assert_eq!(a.have(9), vec![0]);
    }

    #[test]
    fn a_burst_vase_waits_for_gold() {
        let mut a = App::new("en", "", 7);
        // Never the first ones.
        for _ in 0..60 { a.begin(None); a.start_baking(); assert!(!a.burst && a.cat_due.is_none()); }
        a.save.done = 3;
        let mut bursts = 0;
        for _ in 0..200 {
            a.begin(None);
            a.start_baking();
            for _ in 0..400 { if a.stage() == Some(Stage::Bake) { a.bake(1.0 / 60.0); } }
            let w = a.save.work.as_ref().unwrap();
            assert_eq!(w.stage, if a.burst { Stage::Mend } else { Stage::Paint });
            assert_eq!(w.vase.cracks.is_empty(), !a.burst);
            bursts += usize::from(a.burst);
            // Whoever goes away finds it as it was.
            if a.burst { assert_eq!(Save::read(&a.save.text(), "en").work.unwrap().stage, Stage::Mend); }
        }
        assert!((20..65).contains(&bursts), "{bursts}");
        // And all alike for the vase of the day.
        for d in 0..60 { a.begin(Some(Order::daily(20_000 + d))); a.start_baking(); assert!(!a.burst); }
    }

    #[test]
    fn vases_can_be_kept_until_the_shelf_is_full() {
        let mut a = App::new("en", "", 6);
        for i in 0..7 {
            let mut v = Vase::lump();
            v.form(i);
            a.save.work = Some(Work { vase: v, stage: Stage::Paint, order: None });
            a.keep();
        }
        // The seventh is not lost.
        assert!(a.save.shelf.iter().all(Option::is_some) && a.save.work.is_some() && a.sheet == Sheet::Shelf);
        let v = a.save.shelf[2].take().unwrap();
        a.to_hall(v);
        assert!(a.screen == Screen::Auction && a.save.work.is_some());
    }

    #[test]
    fn everything_can_be_tried_on() {
        let plain = |kind, i| wearing(None, kind, i);
        for i in 0..PIGMENTS.len() as u8 { assert_eq!(plain(0, i).coat.base, Some(Hue::new(i))); }
        for i in 0..PATTERNS as u8 { assert!(plain(1, i).coat.layers.len() == 1); }
        for i in 0..RELIEFS as u8 { assert!(plain(8, i).carve.len() == 1); }
        for (k, n) in PARTS.iter().enumerate() { for i in 1..*n as u8 { assert_eq!(plain(3 + k, i).parts[k], i); } }
        // The vase in work keeps what it has.
        let mine = plain(1, 3);
        assert_eq!(wearing(Some(mine), 7, 2).coat.layers.len(), 2);
    }
}
