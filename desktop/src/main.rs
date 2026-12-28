//! The game for computers. Also takes screenshots for development:
//!
//! ```text
//! glinka --shot out.png --show paint:1rich --size 1080x2340 --dark --lang ru --frames 90
//!   --show   intro story home orders empty shop settings languages leave work lesson
//!            wish kiln paint result auction, then :<tab number> and "rich" to own everything
//!   --tap    .5,.9,.2,.4   touches these places (parts of the screen) one after another
//!   --drag   .5,.4,.7,.4   and leaves the finger there
//!   --plain  as on slow devices,  --icon light|dark  draws the icon,  --seed 5
//! glinka --wav out.wav 60      writes that many seconds of music
//! glinka --atlas out.png       writes all icons, patterns and tattoos
//! ```
#![cfg_attr(windows, windows_subsystem = "windows")]

mod update;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use glinka_core::app::{App, Touch, Update};
use glinka_core::audio::{Air, Audio, Cue};
use glinka_core::glow::{self, HasContext};
use glutin::config::ConfigTemplateBuilder;
use glutin::context::{ContextApi, ContextAttributesBuilder, NotCurrentGlContext, PossiblyCurrentContext, Version};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::surface::{GlSurface, Surface, SwapInterval, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, KeyEvent, MouseButton, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::raw_window_handle::HasWindowHandle;
use winit::window::{Icon, Window, WindowId};

struct Gl { window: Window, surface: Surface<WindowSurface>, context: PossiblyCurrentContext, gl: glow::Context }

struct Shell {
    app: App,
    gl: Option<Gl>,
    args: Vec<String>,
    last: Instant,
    cursor: (f32, f32),
    sound: Arc<Mutex<Audio>>,
    stream: Option<cpal::Stream>,
    updater: update::Updater,
    file: Option<PathBuf>,
    dark: Option<bool>,
}

/// Where the game keeps its progress.
fn file() -> Option<PathBuf> {
    let base = if cfg!(windows) { std::env::var_os("APPDATA").map(PathBuf::from) } else {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    };
    Some(base?.join("Glinka").join("save.txt"))
}

fn language() -> String {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" { fn GetUserDefaultLocaleName(name: *mut u16, len: i32) -> i32; }
        let mut b = [0u16; 85];
        let n = unsafe { GetUserDefaultLocaleName(b.as_mut_ptr(), 85) };
        String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize])
    }
    #[cfg(not(windows))]
    std::env::var("LANG").unwrap_or_default()
}

fn picture(dark: bool) -> Option<Icon> {
    let data: &[u8] = if dark { include_bytes!("../icon/dark.png") } else { include_bytes!("../icon/light.png") };
    let mut r = png::Decoder::new(data).read_info().ok()?;
    let mut px = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut px).ok()?;
    Icon::from_rgba(px, i.width, i.height).ok()
}

fn start_sound(sound: &Arc<Mutex<Audio>>) -> Option<cpal::Stream> {
    let device = cpal::default_host().default_output_device()?;
    let config = device.default_output_config().ok()?;
    let channels = config.channels() as usize;
    *sound.lock().unwrap() = Audio::new(config.sample_rate().0);
    let sound = sound.clone();
    let mut stereo = Vec::new();
    let stream = device.build_output_stream(&config.config(), move |out: &mut [f32], _: &_| {
        stereo.resize(out.len() / channels * 2, 0i16);
        sound.lock().unwrap().fill(&mut stereo);
        for (o, s) in out.chunks_mut(channels).zip(stereo.chunks(2)) {
            o.fill(0.0);
            if channels == 1 { o[0] = (s[0] as f32 + s[1] as f32) / 65536.0 } else { o[0] = s[0] as f32 / 32768.0; o[1] = s[1] as f32 / 32768.0; }
        }
    }, |_| {}, None).ok()?;
    stream.play().ok()?;
    Some(stream)
}

fn open(url: &str) {
    let _ = if cfg!(windows) { std::process::Command::new("explorer").arg(url).spawn() } else { std::process::Command::new("xdg-open").arg(url).spawn() };
}

impl Shell {
    fn arg(&self, name: &str) -> Option<&str> {
        self.args.iter().position(|a| a == name).and_then(|i| self.args.get(i + 1)).map(String::as_str)
    }
    fn has(&self, name: &str) -> bool {
        self.args.iter().any(|a| a == name)
    }
    fn run(&mut self, n: usize) {
        for _ in 0..n { self.app.frame(1.0 / 60.0); }
    }
    fn numbers(&self, name: &str) -> Vec<f32> {
        self.arg(name).map(|v| v.split(',').filter_map(|v| v.parse().ok()).collect()).unwrap_or_default()
    }

    fn shot(&mut self, path: &str) {
        let s = self.gl.as_ref().unwrap().window.inner_size();
        let (w, h) = (s.width as f32, s.height as f32);
        if self.has("--plain") { self.app.plain(); }
        if let Some(s) = self.arg("--show").map(str::to_owned) { self.app.debug(&s); }
        let n: usize = self.arg("--frames").and_then(|v| v.parse().ok()).unwrap_or(90);
        self.run(n);
        for p in self.numbers("--tap").chunks(2) {
            self.app.touch(Touch::Down, 0, p[0] * w, p[1] * h);
            self.run(5);
            self.app.touch(Touch::Up, 0, p[0] * w, p[1] * h);
            self.run(45);
        }
        for d in self.numbers("--drag").chunks(4) {
            self.app.touch(Touch::Down, 0, d[0] * w, d[1] * h);
            for i in 0..=40 {
                let k = i as f32 / 40.0;
                self.app.touch(Touch::Move, 0, (d[0] + (d[2] - d[0]) * k) * w, (d[1] + (d[3] - d[1]) * k) * h);
                self.run(1);
            }
            self.run(12);
            self.app.touch(Touch::Up, 0, d[2] * w, d[3] * h);
            self.run(20);
        }
        let g = self.gl.as_ref().unwrap();
        // How long one picture takes, with the card finishing its work.
        unsafe { g.gl.finish() };
        let t = Instant::now();
        for _ in 0..20 { self.app.frame(0.0001); }
        unsafe { g.gl.finish() };
        println!("{:.2} ms {:?}", t.elapsed().as_secs_f32() * 50.0, self.app.state());
        if let Some(i) = self.arg("--icon").map(str::to_owned) { self.app.draw_icon(i == "dark"); }
        let mut px = vec![0u8; (s.width * s.height * 4) as usize];
        unsafe {
            g.gl.read_pixels(0, 0, s.width as i32, s.height as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
            let e = g.gl.get_error();
            if e != 0 { println!("OpenGL error {e:x}"); }
        }
        let px: Vec<u8> = px.chunks(s.width as usize * 4).rev().flat_map(|r| r.chunks(4).flat_map(|p| [p[0], p[1], p[2], 255])).collect();
        let mut e = png::Encoder::new(std::fs::File::create(path).expect("file"), s.width, s.height);
        e.set_color(png::ColorType::Rgba);
        e.write_header().unwrap().write_image_data(&px).unwrap();
    }

    fn resize(&mut self) {
        let Some(g) = &self.gl else { return };
        let s = g.window.inner_size();
        if let (Some(w), Some(h)) = (NonZeroU32::new(s.width), NonZeroU32::new(s.height)) {
            g.surface.resize(&g.context, w, h);
            let d = self.arg("--density").and_then(|d| d.parse().ok()).unwrap_or(g.window.scale_factor() as f32 * 1.12);
            self.app.resize(s.width as i32, s.height as i32, d, [0.0; 4]);
        }
    }

    fn store(&mut self) {
        let Some(f) = &self.file else { return };
        if let Some(s) = self.app.take_save() {
            // Never leaves half a file behind.
            let part = f.with_extension("part");
            let _ = f.parent().map(std::fs::create_dir_all);
            if std::fs::write(&part, s).is_ok() { let _ = std::fs::rename(&part, f); }
        }
    }

    fn redraw(&mut self, el: &ActiveEventLoop) {
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        self.app.frame(dt);
        {
            let mut s = self.sound.lock().unwrap();
            s.set(self.app.save.music, self.app.save.sound, self.app.air());
            self.app.ui.cues.drain(..).for_each(|c| s.cue(c));
        }
        self.store();
        if let Some(u) = self.app.take_open() { open(u); }
        if self.app.take_check() {
            if self.app.update == Update::Ready { if update::Updater::restart() { self.app.suspend(); self.store(); el.exit(); } } else { self.updater.check(); }
        }
        if let Some(u) = self.updater.poll() { self.app.update = u; }
        let g = self.gl.as_ref().unwrap();
        if self.dark != Some(self.app.save.dark) {
            self.dark = Some(self.app.save.dark);
            g.window.set_window_icon(picture(self.app.save.dark));
        }
        let _ = g.surface.swap_buffers(&g.context);
        g.window.request_redraw();
    }
}

impl ApplicationHandler for Shell {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gl.is_some() { return }
        let shot = self.arg("--shot").map(str::to_owned);
        let mut a = Window::default_attributes().with_title("Glinka").with_visible(false).with_window_icon(picture(self.app.save.dark));
        a = match self.arg("--size").and_then(|s| s.split_once('x')) {
            Some((w, h)) => a.with_inner_size(PhysicalSize::new(w.parse::<u32>().expect("width"), h.parse::<u32>().expect("height"))),
            None => {
                let high = el.primary_monitor().or(el.available_monitors().next()).map_or(900.0, |m| m.size().height as f64 / m.scale_factor());
                let h = (high * 0.86).min(900.0);
                a.with_inner_size(LogicalSize::new(h * 0.49, h)).with_min_inner_size(LogicalSize::new(300.0, 480.0))
            }
        };
        let template = ConfigTemplateBuilder::new().with_depth_size(24).with_multisampling(4);
        let (window, config) = DisplayBuilder::new().with_window_attributes(Some(a)).build(el, template, |c| c.max_by_key(|c| { use glutin::config::GlConfig; (!c.srgb_capable(), c.num_samples().min(4)) }).expect("OpenGL config")).expect("window");
        let window = window.unwrap();
        let display = config.display();
        let ctx = ContextAttributesBuilder::new().with_context_api(ContextApi::Gles(Some(Version::new(2, 0)))).build(Some(window.window_handle().unwrap().as_raw()));
        let surface = unsafe { display.create_window_surface(&config, &window.build_surface_attributes(Default::default()).unwrap()).expect("surface") };
        let context = unsafe { display.create_context(&config, &ctx).expect("OpenGL ES context") }.make_current(&surface).unwrap();
        let _ = surface.set_swap_interval(&context, if shot.is_some() { SwapInterval::DontWait } else { SwapInterval::Wait(NonZeroU32::MIN) });
        let load = || unsafe { glow::Context::from_loader_function_cstr(|s| display.get_proc_address(s)) };
        // Colours are ready for the screen, the driver must not brighten them again.
        const FRAMEBUFFER_SRGB: u32 = 0x8DB9;
        unsafe { load().disable(FRAMEBUFFER_SRGB) };
        self.app.attach(load()).unwrap_or_else(|e| panic!("{e}"));
        self.gl = Some(Gl { gl: load(), window, surface, context });
        self.resize();
        if let Some(path) = shot {
            self.shot(&path);
            el.exit();
            return;
        }
        self.app.frame(0.0);
        let g = self.gl.as_ref().unwrap();
        let _ = g.surface.swap_buffers(&g.context);
        g.window.set_visible(true);
        g.window.request_redraw();
        self.stream = start_sound(&self.sound);
        self.app.check = Some(false);
        // Quietly once at the start.
        if !cfg!(debug_assertions) { self.updater.check(); }
        self.last = Instant::now();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => { self.app.suspend(); self.store(); el.exit(); }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.resize(),
            WindowEvent::Focused(false) => self.app.suspend(),
            WindowEvent::CursorMoved { position: p, .. } => {
                self.cursor = (p.x as f32, p.y as f32);
                self.app.touch(Touch::Move, 0, self.cursor.0, self.cursor.1);
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => self.app.touch(if state == ElementState::Pressed { Touch::Down } else { Touch::Up }, 0, self.cursor.0, self.cursor.1),
            WindowEvent::Touch(t) => {
                let k = match t.phase { TouchPhase::Started => Touch::Down, TouchPhase::Moved => Touch::Move, TouchPhase::Ended => Touch::Up, TouchPhase::Cancelled => Touch::Cancel };
                self.app.touch(k, 1 + t.id as i32, t.location.x as f32, t.location.y as f32);
            }
            WindowEvent::KeyboardInput { event: KeyEvent { physical_key: PhysicalKey::Code(KeyCode::Escape), state: ElementState::Pressed, .. }, .. } => { self.app.back(); }
            WindowEvent::RedrawRequested => self.redraw(el),
            _ => {}
        }
    }
}

fn wav(path: &str, seconds: usize) {
    let mut a = Audio::new(44100);
    a.set(0.8, 0.8, Air::Meadow);
    let mut out = vec![0i16; 44100 * 2 * seconds];
    // With a hall: people come, bid, wonder and clap.
    let hall = std::env::args().any(|a| a == "--hall");
    if hall { a.cue(Cue::Crowd(true)); }
    for (i, c) in out.chunks_mut(44100).enumerate() {
        if hall && i > 5 && i < 40 && i % 5 == 0 { a.cue(Cue::Bid((i / 5) as u8)); if i % 15 == 0 { a.cue(Cue::Gasp); } }
        if hall && i == 42 { a.cue(Cue::Gavel); a.cue(Cue::Applause); }
        a.fill(c);
    }
    let bytes = (out.len() * 2) as u32;
    let mut f = Vec::from(*b"RIFF");
    f.extend((36 + bytes).to_le_bytes());
    f.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    f.extend(44100u32.to_le_bytes());
    f.extend((44100u32 * 4).to_le_bytes());
    f.extend(b"\x04\0\x10\0data");
    f.extend(bytes.to_le_bytes());
    f.extend(out.iter().flat_map(|s| s.to_le_bytes()));
    std::fs::write(path, f).expect("file");
}

fn main() {
    // Laptops with two graphics cards draw with the weak one unless the driver of the other is loaded first.
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" { fn LoadLibraryA(name: *const std::ffi::c_char) -> *mut std::ffi::c_void; }
        unsafe { LoadLibraryA(c"nvapi64.dll".as_ptr()) };
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    if let Some(p) = get("--atlas") {
        let (w, h, px) = glinka_core::icons::sheet();
        let mut e = png::Encoder::new(std::fs::File::create(p).expect("file"), w as u32, h as u32);
        e.set_color(png::ColorType::Rgba);
        return e.write_header().unwrap().write_image_data(&px).unwrap();
    }
    if let Some(p) = get("--wav") { return wav(&p, args.last().and_then(|n| n.parse().ok()).unwrap_or(60)); }
    let file = if get("--shot").is_some() { None } else { get("--save").map(PathBuf::from).or_else(file) };
    let mut save = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    if args.iter().any(|a| a == "--dark") { save += "\ndark=1\n"; }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    let seed = get("--seed").and_then(|s| s.parse().ok()).unwrap_or(if file.is_none() { 5 } else { now });
    let app = App::new(&get("--lang").unwrap_or_else(language), &save, seed);
    let mut shell = Shell { app, gl: None, args, last: Instant::now(), cursor: (0.0, 0.0), sound: Arc::new(Mutex::new(Audio::new(44100))), stream: None, updater: update::Updater::new(), file, dark: None };
    EventLoop::new().unwrap().run_app(&mut shell).unwrap();
}
