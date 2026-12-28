//! Text form of everything that is kept between games: lines of `key=value`.

use crate::order::{Order, Stage, PEOPLE, SEASONAL, STORIES};
use crate::kiln::{Crack, LONGEST};
use crate::paint::{CLAYS, Carve, Coat, Hue, Layer, FINISHES, PATTERNS, PIGMENTS, RELIEFS};
use crate::vase::{Vase, MAX_H, MAX_R, MIN_H, MIN_R, PARTS, RINGS, SIDES};

#[derive(Clone, Debug, PartialEq)]
pub struct Save {
    pub lang: String,
    pub dark: bool,
    /// Works indoors instead of in the meadow.
    pub indoors: bool,
    pub music: f32,
    pub sound: f32,
    pub haptics: bool,
    pub coins: u32,
    /// Finished orders and sold vases.
    pub done: u32,
    pub sold: u32,
    pub stars: u32,
    /// One bit for every lesson already seen.
    pub lesson: u32,
    pub met: bool,
    pub pigments: Vec<u8>,
    pub patterns: Vec<u8>,
    pub finishes: Vec<u8>,
    pub parts: [Vec<u8>; 4],
    pub tattoos: Vec<u8>,
    pub carves: Vec<u8>,
    pub clays: Vec<u8>,
    /// Vases which are kept.
    pub shelf: [Option<Vase>; 6],
    /// 0 follows the calendar, then spring, summer, autumn, winter.
    pub season: u8,
    /// The time of the year outside now, which is not kept.
    pub today: u8,
    /// The last vase of the day: its day, the best result in percent, and how many days in a row.
    pub daily: [u32; 3],
    pub orders: Vec<Order>,
    /// Seconds until the next customer.
    pub wait: f32,
    pub work: Option<Work>,
}

/// The vase in the making.
#[derive(Clone, Debug, PartialEq)]
pub struct Work {
    pub vase: Vase,
    pub stage: Stage,
    /// 1 is golden.
    pub order: Option<Order>,
}

impl Default for Save {
    fn default() -> Self {
        let first = |n: usize| (0..n as u8).collect::<Vec<u8>>();
        Save {
            lang: "en".into(), dark: false, indoors: false, music: 0.7, sound: 0.8, haptics: true, coins: 40, done: 0, sold: 0, stars: 0, lesson: 0, met: false,
            pigments: first(crate::paint::FREE_PIGMENTS), patterns: first(crate::paint::FREE_PATTERNS), finishes: first(crate::paint::FREE_FINISHES),
            tattoos: first(crate::tattoo::FREE), carves: first(crate::paint::FREE_RELIEFS), clays: vec![0], shelf: Default::default(), season: 0, today: 1, daily: [0; 3],
            parts: [vec![0, 1], vec![0], vec![0, 1], vec![0]], orders: Vec::new(), wait: 0.0, work: None,
        }
    }
}

fn hex(v: impl IntoIterator<Item = u8>) -> String {
    v.into_iter().map(|b| format!("{b:02x}")).collect()
}
fn unhex(s: &str) -> Vec<u8> {
    s.as_bytes().chunks_exact(2).filter_map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect()
}
fn pack(v: f32, a: f32, b: f32) -> [u8; 2] {
    ((((v - a) / (b - a)).clamp(0.0, 1.0) * 65535.0).round() as u16).to_be_bytes()
}

struct Reader(Vec<u8>, usize);
impl Reader {
    fn u8(&mut self) -> Option<u8> {
        self.1 += 1;
        self.0.get(self.1 - 1).copied()
    }
    fn f(&mut self, a: f32, b: f32) -> Option<f32> {
        let v = u16::from_be_bytes([self.u8()?, self.u8()?]);
        Some(a + (b - a) * v as f32 / 65535.0)
    }
    fn n(&mut self) -> Option<usize> {
        Some(u16::from_be_bytes([self.u8()?, self.u8()?]) as usize)
    }
    fn hue(&mut self) -> Option<Option<Hue>> {
        let id = self.u8()?;
        let tint = self.f(-1.0, 1.0)?;
        Some((id != 255).then_some(Hue { id: id % PIGMENTS.len() as u8, tint }))
    }
}

fn put_hue(o: &mut Vec<u8>, h: Option<Hue>) {
    o.push(h.map_or(255, |h| h.id));
    o.extend(pack(h.map_or(0.0, |h| h.tint), -1.0, 1.0));
}

pub fn vase_text(v: &Vase) -> String {
    let mut o = vec![3u8];
    v.r.iter().for_each(|r| o.extend(pack(*r, MIN_R, MAX_R)));
    o.extend(pack(v.height, MIN_H, MAX_H));
    o.push(v.sides);
    o.extend(pack(v.facet, -1.0, 1.0));
    o.extend(pack(v.twist, -1.0, 1.0));
    o.extend(v.parts);
    o.extend(pack(v.band_at, 0.0, 1.0));
    o.extend(pack(v.handle_size, 0.0, 1.0));
    o.push(u8::from(!v.dents.is_empty()));
    o.extend(v.dents.iter().map(|d| (d / 0.07 * 127.0).round() as i8 as u8));
    o.push(v.carve.len() as u8);
    for c in &v.carve {
        o.extend([c.kind, c.count]);
        o.extend(pack(c.at, 0.0, 1.0));
        o.extend(pack(c.width, 0.0, 1.0));
        o.extend(pack(c.depth, -1.0, 1.0));
    }
    let c = &v.coat;
    [c.base, c.fade, c.accent].into_iter().for_each(|h| put_hue(&mut o, h));
    o.push(c.finish);
    o.extend((c.layers.len() as u16).to_be_bytes());
    for l in &c.layers {
        match l {
            Layer::Band { pattern, hue, at, width, count } => {
                o.extend([0, *pattern, *count]);
                put_hue(&mut o, Some(*hue));
                o.extend(pack(*at, 0.0, 1.0));
                o.extend(pack(*width, 0.0, 1.0));
            }
            Layer::Zone { hue, from, to, soft } => {
                o.push(2);
                put_hue(&mut o, Some(*hue));
                for v in [from, to, soft] { o.extend(pack(*v, 0.0, 1.0)); }
            }
            Layer::Tattoo { kind, hue, at, size, turn, times } => {
                o.extend([3, *kind, *times]);
                put_hue(&mut o, Some(*hue));
                for v in [at[0], at[1], *size] { o.extend(pack(v, 0.0, 1.0)); }
                o.extend(pack(*turn, -4.0, 4.0));
            }
            Layer::Stroke { hue, size, times, points } => {
                o.extend([1, *times]);
                put_hue(&mut o, Some(*hue));
                o.extend(pack(*size, 0.0, 1.0));
                o.extend((points.len() as u16).to_be_bytes());
                for p in points { o.extend(pack(p[0], -8.0, 8.0)); o.extend(pack(p[1], 0.0, 1.0)); }
            }
        }
    }
    o.push(v.clay);
    o.push(u8::from(v.paw.is_some()));
    if let Some(p) = v.paw { for v in p { o.extend(pack(v, 0.0, 1.0)); } }
    o.push(v.cracks.len() as u8);
    for c in &v.cracks {
        o.push(c.points.len() as u8);
        o.extend(c.gold.to_be_bytes());
        for p in &c.points { o.extend(pack(p[0], -8.0, 8.0)); o.extend(pack(p[1], 0.0, 1.0)); }
    }
    hex(o)
}

pub fn read_vase(s: &str) -> Option<Vase> {
    let mut r = Reader(unhex(s), 0);
    // Vases of the first versions end after their colours.
    let version = r.u8()?;
    if !(2..=3).contains(&version) { return None }
    let mut v = Vase::lump();
    for i in 0..RINGS { v.r[i] = r.f(MIN_R, MAX_R)?; }
    v.height = r.f(MIN_H, MAX_H)?;
    v.sides = r.u8()?.min(16);
    v.facet = r.f(-1.0, 1.0)?;
    v.twist = r.f(-1.0, 1.0)?;
    for k in 0..4 { v.parts[k] = r.u8()? % PARTS[k] as u8; }
    v.band_at = r.f(0.0, 1.0)?;
    v.handle_size = r.f(0.0, 1.0)?;
    if r.u8()? == 1 {
        for _ in 0..RINGS * SIDES { v.dents.push(r.u8()? as i8 as f32 / 127.0 * 0.07); }
    }
    for _ in 0..r.u8()? {
        let (kind, count) = (r.u8()? % RELIEFS as u8, r.u8()?.clamp(1, 60));
        v.carve.push(Carve { kind, count, at: r.f(0.0, 1.0)?, width: r.f(0.0, 1.0)?, depth: r.f(-1.0, 1.0)? });
    }
    let mut c = Coat { base: r.hue()?, fade: r.hue()?, accent: r.hue()?, ..Coat::default() };
    c.finish = r.u8()? % FINISHES as u8;
    for _ in 0..r.n()? {
        let what = r.u8()?;
        if what == 0 {
            let (pattern, count) = (r.u8()? % PATTERNS as u8, r.u8()?.clamp(1, 40));
            c.layers.push(Layer::Band { pattern, count, hue: r.hue()??, at: r.f(0.0, 1.0)?, width: r.f(0.0, 1.0)? });
        } else if what == 2 {
            c.layers.push(Layer::Zone { hue: r.hue()??, from: r.f(0.0, 1.0)?, to: r.f(0.0, 1.0)?, soft: r.f(0.0, 1.0)? });
        } else if what == 3 {
            let (kind, times) = (r.u8()? % crate::tattoo::COUNT as u8, r.u8()?.clamp(1, 16));
            c.layers.push(Layer::Tattoo { kind, times, hue: r.hue()??, at: [r.f(0.0, 1.0)?, r.f(0.0, 1.0)?], size: r.f(0.0, 1.0)?.max(0.02), turn: r.f(-4.0, 4.0)? });
        } else {
            let times = r.u8()?.clamp(1, 16);
            let (hue, size) = (r.hue()??, r.f(0.0, 1.0)?);
            let n = r.n()?;
            let mut points = Vec::new();
            for _ in 0..n { points.push([r.f(-8.0, 8.0)?, r.f(0.0, 1.0)?]); }
            c.layers.push(Layer::Stroke { hue, size, times, points });
        }
    }
    v.coat = c;
    if version > 2 {
        v.clay = r.u8()? % CLAYS as u8;
        if r.u8()? == 1 { v.paw = Some([r.f(0.0, 1.0)?, r.f(0.0, 1.0)?]); }
        for _ in 0..r.u8()?.min(8) {
            let n = r.u8()? as usize;
            let gold = u32::from_be_bytes([r.u8()?, r.u8()?, r.u8()?, r.u8()?]);
            let mut points = Vec::new();
            for _ in 0..n { points.push([r.f(-8.0, 8.0)?, r.f(0.0, 1.0)?]); }
            points.truncate(LONGEST);
            if points.len() > 1 { v.cracks.push(Crack { points, gold }); }
        }
    }
    Some(v)
}

fn order_text(o: &Order) -> String {
    format!("{}|{}|{}|{}|{}", o.who, o.story, o.pay, vase_text(&o.vase), o.day)
}
fn read_order(s: &str) -> Option<Order> {
    let mut p = s.split('|');
    let (who, story): (u8, u8) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?);
    Some(Order {
        who: who % PEOPLE as u8, story: story % (STORIES + 4 * SEASONAL) as u8, pay: p.next()?.parse().ok()?, vase: read_vase(p.next()?)?,
        day: p.next().and_then(|d| d.parse().ok()).unwrap_or(0),
    })
}

impl Save {
    pub fn text(&self) -> String {
        let mut s = String::from("version=1");
        let mut line = |k: &str, v: String| { s.push('\n'); s.push_str(k); s.push('='); s.push_str(&v); };
        let yes = |b: bool| u8::from(b).to_string();
        line("lang", self.lang.clone());
        line("dark", yes(self.dark));
        line("indoors", yes(self.indoors));
        line("music", format!("{:.2}", self.music));
        line("sound", format!("{:.2}", self.sound));
        line("haptics", yes(self.haptics));
        line("coins", self.coins.to_string());
        line("done", self.done.to_string());
        line("sold", self.sold.to_string());
        line("stars", self.stars.to_string());
        line("lesson", self.lesson.to_string());
        line("met", yes(self.met));
        line("pigments", hex(self.pigments.clone()));
        line("patterns", hex(self.patterns.clone()));
        line("finishes", hex(self.finishes.clone()));
        line("tattoos", hex(self.tattoos.clone()));
        line("carves", hex(self.carves.clone()));
        line("clays", hex(self.clays.clone()));
        line("season", self.season.to_string());
        line("daily", self.daily.map(|n| n.to_string()).join("|"));
        for (i, v) in self.shelf.iter().enumerate() { if let Some(v) = v { line("shelf", format!("{i}|{}", vase_text(v))); } }
        for (i, p) in self.parts.iter().enumerate() { line(["handles", "bands", "feet", "rims"][i], hex(p.clone())); }
        line("wait", format!("{:.0}", self.wait));
        for o in &self.orders { line("order", order_text(o)); }
        if let Some(w) = &self.work {
            line("work", format!("{}|{}", w.stage as u8, vase_text(&w.vase)));
            if let Some(o) = &w.order { line("for", order_text(o)); }
        }
        s
    }

    /// Anything unreadable keeps its first value, so that no game is lost over one line.
    pub fn read(text: &str, lang: &str) -> Save {
        let mut s = Save { lang: lang.into(), ..Save::default() };
        let list = |v: &str, old: &[u8], n: usize| {
            let mut l = old.to_vec();
            for i in unhex(v) { if (i as usize) < n && !l.contains(&i) { l.push(i) } }
            l
        };
        let mut wanted = None;
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            macro_rules! num { ($f:expr) => { if let Ok(v) = v.parse() { $f = v } } }
            match k {
                "lang" => s.lang = v.into(),
                "dark" => s.dark = v == "1",
                "indoors" => s.indoors = v == "1",
                "haptics" => s.haptics = v == "1",
                "met" => s.met = v == "1",
                "music" => num!(s.music),
                "sound" => num!(s.sound),
                "coins" => num!(s.coins),
                "done" => num!(s.done),
                "sold" => num!(s.sold),
                "stars" => num!(s.stars),
                "lesson" => num!(s.lesson),
                "wait" => num!(s.wait),
                "pigments" => s.pigments = list(v, &s.pigments, PIGMENTS.len()),
                "patterns" => s.patterns = list(v, &s.patterns, PATTERNS),
                "finishes" => s.finishes = list(v, &s.finishes, FINISHES),
                "tattoos" => s.tattoos = list(v, &s.tattoos, crate::tattoo::COUNT),
                "carves" => s.carves = list(v, &s.carves, RELIEFS),
                "clays" => s.clays = list(v, &s.clays, CLAYS),
                "season" => if let Ok(n) = v.parse::<u8>() { s.season = n % 5 },
                "daily" => for (a, b) in s.daily.iter_mut().zip(v.split('|')) { *a = b.parse().unwrap_or(0); },
                "shelf" => if let Some((i, v)) = v.split_once('|') { if let Some(slot) = i.parse::<usize>().ok().and_then(|i| s.shelf.get_mut(i)) { *slot = read_vase(v); } },
                "handles" => s.parts[0] = list(v, &s.parts[0], PARTS[0]),
                "bands" => s.parts[1] = list(v, &s.parts[1], PARTS[1]),
                "feet" => s.parts[2] = list(v, &s.parts[2], PARTS[2]),
                "rims" => s.parts[3] = list(v, &s.parts[3], PARTS[3]),
                "order" => s.orders.extend(read_order(v)),
                "for" => wanted = read_order(v),
                "work" => {
                    let mut p = v.splitn(3, '|');
                    let mut get = || Some(Work { stage: Stage::from(p.next()?.parse::<u8>().ok()?), vase: read_vase(p.next()?)?, order: None });
                    s.work = get();
                }
                _ => {}
            }
        }
        (s.music, s.sound) = (s.music.clamp(0.0, 1.0), s.sound.clamp(0.0, 1.0));
        s.wait = if s.wait.is_finite() { s.wait } else { 0.0 };
        if let Some(w) = &mut s.work { w.order = wanted; }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    #[test]
    fn survives_being_written_and_read() {
        let mut rng = Rng::new(6);
        let mut s = Save { coins: 321, done: 12, met: true, lesson: 5, dark: true, wait: 30.0, ..Save::default() };
        for _ in 0..3 { let o = Order::random(&mut rng, &s); s.orders.push(o); }
        let mut vase = Vase::random(&mut rng, &s.parts, &s.carves, 4);
        vase.carve.push(Carve { kind: 5, at: 0.4, width: 0.2, count: 14, depth: -0.5 });
        vase.coat.layers.push(Layer::Zone { hue: Hue::new(1), from: 0.1, to: 0.4, soft: 0.5 });
        vase.coat.layers.push(Layer::Tattoo { kind: 3, hue: Hue::new(1), at: [0.3, 0.4], size: 0.2, turn: -1.0, times: 3 });
        vase.dent(0.5, 1.0, 0.03, 0.05);
        vase.coat.layers.push(Layer::Stroke { hue: Hue { id: 2, tint: 0.5 }, size: 0.03, times: 2, points: vec![[0.1, 0.2], [0.95, 0.5], [1.1, 0.6]] });
        (vase.clay, vase.paw) = (3, Some([0.25, 0.5]));
        vase.cracks = crate::kiln::split(&vase, 0.1, &mut rng);
        vase.cracks[0].gold = 0b1011;
        (s.shelf[4], s.clays, s.season, s.daily) = (Some(vase.clone()), vec![0, 3], 4, [20_450, 97, 5]);
        s.work = Some(Work { vase, stage: Stage::Mend, order: s.orders.first().cloned() });
        let text = s.text();
        let r = Save::read(&text, "en");
        assert_eq!(r.text(), text);
        assert_eq!((r.coins, r.orders.len(), r.dark, r.lesson), (321, 3, true, 5));
        assert_eq!((r.season, r.daily, r.clays, r.work.as_ref().unwrap().stage), (4, [20_450, 97, 5], vec![0, 3], Stage::Mend));
        assert!(r.shelf[4].as_ref().is_some_and(|v| v.cracks[0].gold == 0b1011 && v.clay == 3 && v.paw.is_some()) && r.shelf[0].is_none());
        let (a, b) = (r.work.unwrap().vase, s.work.unwrap().vase);
        assert_eq!(a.coat.layers.len(), b.coat.layers.len());
        assert!((a.height - b.height).abs() < 0.001 && !a.dents.is_empty());
    }

    /// Games of the versions before clay, cracks and paws go on.
    #[test]
    fn old_games_are_read() {
        let mut rng = Rng::new(8);
        for _ in 0..20 {
            let o = Order::random(&mut rng, &Save::default());
            let new = vase_text(&o.vase);
            // Clay, no paw, no cracks: three bytes more than before.
            let old = format!("02{}", &new[2..new.len() - 6]);
            let s = Save::read(&format!("version=1\ncoins=259\norder=3|7|80|{old}\nwork=2|{old}\nfor=3|7|80|{old}"), "ru");
            assert_eq!((s.coins, s.orders.len(), s.orders[0].day), (259, 1, 0));
            assert_eq!(vase_text(&s.orders[0].vase), new);
            assert_eq!(s.work.unwrap().order.unwrap().story, 7);
        }
    }

    #[test]
    fn broken_text_does_no_harm() {
        let mut rng = Rng::new(7);
        let mut s = Save::default();
        s.orders.push(Order::random(&mut rng, &s));
        let mut v = Vase::lump();
        v.cracks = crate::kiln::split(&v, 0.1, &mut rng);
        s.shelf[1] = Some(v);
        s.work = Some(Work { vase: Vase::lump(), stage: Stage::Shape, order: None });
        let text = s.text();
        for i in 0..text.len() {
            if text.is_char_boundary(i) { Save::read(&text[..i], "en"); }
            let mut b = text.clone().into_bytes();
            b[i] = b"0z;,|=\n-"[rng.below(8)];
            Save::read(&String::from_utf8_lossy(&b), "en");
        }
    }
}
