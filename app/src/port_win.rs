// Окно для Mac: winit держит окно, glutin держит OpenGL. Снаружи то же, что win.rs. На Windows собирается только для проверки.
pub use crate::os::*;
use crate::ui::Key;
use glutin::{config::ConfigTemplateBuilder, context::{ContextApi, ContextAttributesBuilder, GlProfile, PossiblyCurrentContext, Version}, display::{Display, DisplayApiPreference}, prelude::*, surface::{Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface}};
use std::{cell::{Cell, RefCell}, num::NonZeroU32, path::PathBuf, sync::{Mutex, OnceLock}, time::{Duration, Instant}};
use winit::{application::ApplicationHandler, dpi::{LogicalSize, PhysicalPosition, PhysicalSize}, event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, StartCause, WindowEvent}, event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy}, keyboard::{Key as WKey, KeyCode, ModifiersState, NamedKey, PhysicalKey}, platform::pump_events::{EventLoopExtPumpEvents, PumpStatus}, raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawWindowHandle}, window::{Fullscreen, UserAttentionType, Window, WindowAttributes, WindowId}};
#[derive(Default)] pub struct Ev { pub x: i32, pub y: i32, pub inside: bool, pub down: bool, pub press: bool, pub rel: bool, pub back: bool, pub wheel: f32, pub keys: Vec<Key>, pub held: Vec<Key>, pub drop: Vec<PathBuf>, pub drag: bool, pub moved: bool, pub size: (u32, u32), pub sized: bool, pub min: bool, pub max: bool, pub focus: bool, pub quit: bool, pub shown: bool, pub any: bool, pub sizing: bool }
struct Gl { d: Display, s: Surface<WindowSurface>, c: PossiblyCurrentContext }
thread_local! {
    static EV: RefCell<Ev> = RefCell::default(); static BAR: Cell<(i32, f32)> = const { Cell::new((0, 0.0)) }; static STEP: RefCell<Option<Box<dyn FnMut()>>> = const { RefCell::new(None) }; static LOOP: RefCell<Option<EventLoop<()>>> = const { RefCell::new(None) };
    static WIN: OnceLock<&'static Window> = const { OnceLock::new() }; static GL: RefCell<Option<Gl>> = const { RefCell::new(None) }; static HIDDEN: Cell<bool> = const { Cell::new(false) }; static COVER: Cell<bool> = const { Cell::new(false) }; static RATE: Cell<f32> = const { Cell::new(60.0) };
}
static BELL: Mutex<Option<EventLoopProxy<()>>> = Mutex::new(None);
fn win() -> &'static Window { WIN.with(|w| *w.get().expect("окна ещё нет")) }
fn ev(f: impl FnOnce(&mut Ev)) { EV.with(|e| if let Ok(mut e) = e.try_borrow_mut() { e.any = true; f(&mut e) }) }
fn step() { let f = STEP.with(|s| s.borrow_mut().take()); if let Some(mut f) = f { f(); STEP.with(|s| *s.borrow_mut() = Some(f)); } }
// ---------- то, что нужно рисованию ----------
pub fn log(s: &str) { eprintln!("{s}"); } pub fn covered() -> bool { COVER.get() } pub fn rate() -> f32 { RATE.get() }
pub fn swap() { if HIDDEN.get() { return; } GL.with(|g| if let Some(g) = &*g.borrow() { let _ = g.s.swap_buffers(&g.c); }) }
pub fn surface(w: u32, h: u32) { GL.with(|g| if let (Some(g), Some(w), Some(h)) = (&*g.borrow(), NonZeroU32::new(w), NonZeroU32::new(h)) { g.s.resize(&g.c, w, h); }) }
fn open_gl(w: &'static Window) -> Result<Gl, String> { unsafe {
    let e = |e: glutin::error::Error| e.to_string(); let rd = w.display_handle().map_err(|e| e.to_string())?.as_raw(); let rw = w.window_handle().map_err(|e| e.to_string())?.as_raw();
    #[cfg(target_os = "macos")] let api = DisplayApiPreference::Cgl; #[cfg(windows)] let api = DisplayApiPreference::Wgl(Some(rw));
    let d = Display::new(rd, api).map_err(e)?; let t = |fast| ConfigTemplateBuilder::new().with_alpha_size(8).with_depth_size(0).with_stencil_size(0).prefer_hardware_accelerated(fast).compatible_with_native_window(rw).build(); let c = match d.find_configs(t(Some(true))).ok().and_then(|mut c| c.next()) { Some(c) => c, None => d.find_configs(t(None)).map_err(e)?.next().ok_or("видеокарта не даёт холст")? };
    let c1 = d.create_context(&c, &ContextAttributesBuilder::new().with_profile(GlProfile::Core).with_context_api(ContextApi::OpenGl(Some(Version::new(4, 1)))).build(Some(rw))).map_err(e)?; let z = w.inner_size(); let n = |v: u32| NonZeroU32::new(v.max(1)).unwrap(); let s = d.create_window_surface(&c, &SurfaceAttributesBuilder::<WindowSurface>::new().build(rw, n(z.width), n(z.height))).map_err(e)?; let c = c1.make_current(&s).map_err(e)?; let _ = s.set_swap_interval(&c, SwapInterval::Wait(NonZeroU32::MIN));
    crate::gfx::attach(&|n| d.get_proc_address(&std::ffi::CString::new(n).unwrap()))?; Ok(Gl { d, s, c })
} }
// ---------- события ----------
// где открыть: на старом месте, если такой экран ещё есть, иначе посередине
fn put(l: &ActiveEventLoop, mut a: WindowAttributes, place: Option<([i32; 4], bool)>) -> WindowAttributes {
    let hidden = HIDDEN.get(); let mon: Vec<_> = l.available_monitors().map(|m| (m.position(), m.size())).collect(); let old = place.filter(|(p, _)| p[2] > 200 && p[3] > 200 && (hidden || mon.iter().any(|(q, z)| p[0] < q.x + z.width as i32 && p[0] + p[2] > q.x && p[1] < q.y + z.height as i32 && p[1] + p[3] > q.y)));
    if let Some((p, z)) = old { a = a.with_inner_size(PhysicalSize::new(p[2] as u32, p[3] as u32)).with_position(PhysicalPosition::new(p[0], p[1])).with_maximized(z && !hidden); if hidden { a = a.with_min_inner_size(PhysicalSize::new(100, 100)); } return a; }
    let (w, h, x, y) = l.primary_monitor().map_or((1280.0, 760.0, 60.0, 60.0), |m| { let s = m.scale_factor(); let z = m.size().to_logical::<f64>(s); let p = m.position().to_logical::<f64>(s); let (w, h) = (1280f64.min(z.width * 0.9), 760f64.min(z.height * 0.85)); (w, h, p.x + (z.width - w) / 2.0, p.y + (z.height - h) / 2.0) }); a.with_inner_size(LogicalSize::new(w, h)).with_position(winit::dpi::LogicalPosition::new(x, y))
}
#[derive(Default)] struct Hand { want: Option<(WindowAttributes, bool, Option<([i32; 4], bool)>)>, fail: Option<String>, mods: ModifiersState, click: Option<(Instant, i32, i32)>, resized: bool }
fn held(p: PhysicalKey) -> Option<Key> { let PhysicalKey::Code(c) = p else { return None }; Some(match c { KeyCode::KeyW => Key::Char('w'), KeyCode::KeyA => Key::Char('a'), KeyCode::KeyS => Key::Char('s'), KeyCode::KeyD => Key::Char('d'), KeyCode::KeyB => Key::Char('b'), KeyCode::ArrowLeft => Key::Left, KeyCode::ArrowRight => Key::Right, KeyCode::ArrowUp => Key::Up, KeyCode::ArrowDown => Key::Down, _ => return None }) }
impl Hand {
    fn cmd(&self) -> bool { if cfg!(target_os = "macos") { self.mods.super_key() } else { self.mods.control_key() } }
    fn key(&self, e: &KeyEvent) { let PhysicalKey::Code(c) = e.physical_key else { return }; if self.cmd() { let k = match c { KeyCode::KeyC => Key::Copy, KeyCode::KeyV => Key::Paste, KeyCode::KeyX => Key::Cut, KeyCode::KeyA => Key::All, KeyCode::KeyF if self.mods.control_key() && cfg!(target_os = "macos") => Key::F11, KeyCode::KeyW if cfg!(target_os = "macos") => return ev(|e| e.quit = true), KeyCode::KeyM if cfg!(target_os = "macos") => return win().set_minimized(true), KeyCode::ArrowLeft => Key::Home, KeyCode::ArrowRight => Key::End, _ => return }; return ev(|e| e.keys.push(k)); }
        let once = |k: Key| (!e.repeat).then_some(k); let k = match &e.logical_key { WKey::Named(n) => match n { NamedKey::ArrowLeft => Some(Key::Left), NamedKey::ArrowRight => Some(Key::Right), NamedKey::ArrowUp => Some(Key::Up), NamedKey::ArrowDown => Some(Key::Down), NamedKey::Backspace => Some(Key::Back), NamedKey::Delete => Some(Key::Del), NamedKey::Home => Some(Key::Home), NamedKey::End => Some(Key::End), NamedKey::Tab => Some(Key::Tab), NamedKey::Escape => once(Key::Esc), NamedKey::Enter => once(Key::Enter), NamedKey::Space => once(Key::Space), NamedKey::F11 => once(Key::F11), _ => None }, _ => None };
        ev(|v| { v.keys.extend(k); if let Some(t) = &e.text { v.keys.extend(t.chars().filter(|c| !c.is_control()).map(Key::Char)); } }); }
}
impl ApplicationHandler<()> for Hand {
    fn new_events(&mut self, _: &ActiveEventLoop, _: StartCause) {} fn user_event(&mut self, _: &ActiveEventLoop, _: ()) { ev(|_| {}) }
    fn resumed(&mut self, l: &ActiveEventLoop) { let Some((a, bottom, p)) = self.want.take() else { return }; let a = put(l, a, p); let w: &'static Window = match l.create_window(a) { Ok(w) => Box::leak(Box::new(w)), Err(e) => { self.fail = Some(e.to_string()); return; } }; WIN.with(|x| { let _ = x.set(w); }); tune(w); if bottom { w.set_window_level(winit::window::WindowLevel::AlwaysOnBottom); } match open_gl(w) { Ok(g) => GL.with(|x| *x.borrow_mut() = Some(g)), Err(e) => self.fail = Some(e) } }
    // Mac закрывает программу сам: из меню, из дока, при выключении. Надо успеть записать настройки
    fn exiting(&mut self, _: &ActiveEventLoop) { ev(|e| e.quit = true); step(); }
    fn about_to_wait(&mut self, _: &ActiveEventLoop) { self.resized = false; }
    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, e: WindowEvent) { match e {
        WindowEvent::Resized(z) => { let max = win().is_maximized(); ev(|e| { e.max = max; if z.width > 0 && z.height > 0 { e.size = (z.width, z.height); e.sized = true; } }); if self.resized { step(); } self.resized = true; }
        WindowEvent::ScaleFactorChanged { .. } => ev(|e| e.sized = true), WindowEvent::CloseRequested | WindowEvent::Destroyed => ev(|e| e.quit = true), WindowEvent::Occluded(o) => { COVER.set(o); ev(|e| e.shown = !o); } WindowEvent::RedrawRequested => ev(|e| e.shown = true),
        WindowEvent::Focused(f) => ev(|e| { e.focus = f; if !f { e.held.clear(); if e.down { e.down = false; e.rel = true; } } }), WindowEvent::ModifiersChanged(m) => { self.mods = m.state(); if self.cmd() { ev(|e| e.held.clear()); } }
        WindowEvent::HoveredFile(_) => ev(|e| e.drag = true), WindowEvent::HoveredFileCancelled => ev(|e| e.drag = false), WindowEvent::DroppedFile(p) => { ev(|e| { e.drag = false; e.drop.push(p); }); win().focus_window(); }
        WindowEvent::CursorMoved { position: p, .. } => { let p = (p.x.floor() as i32, p.y.floor() as i32); ev(|e| { if p != (e.x, e.y) || !e.inside { e.moved = true; } e.x = p.0; e.y = p.1; e.inside = true; }) } WindowEvent::CursorLeft { .. } => ev(|e| { if !e.down { e.inside = false; } e.moved = true; }),
        WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => { let (x, y) = EV.with(|e| { let e = e.borrow(); (e.x, e.y) }); if state == ElementState::Released { return ev(|e| if e.down { e.down = false; e.rel = true; }); }
            // шапка: тянуть окно, двойной щелчок разворачивает
            let (bar, right) = BAR.get(); if y < bar && !(right > 0.0 && x as f32 > win().inner_size().width as f32 - right) { let two = self.click.is_some_and(|(t, a, b)| t.elapsed() < Duration::from_millis(400) && (a - x).abs() < 6 && (b - y).abs() < 6); if two { self.click = None; win().set_maximized(!win().is_maximized()); } else { self.click = Some((Instant::now(), x, y)); let _ = win().drag_window(); } return; } ev(|e| { e.inside = true; e.down = true; e.press = true; }) }
        WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Back, .. } => ev(|e| e.back = true),
        // колесо щёлкает строками, тачпад едет точками
        WindowEvent::MouseWheel { delta, .. } => { let d = match delta { MouseScrollDelta::LineDelta(_, y) => y, MouseScrollDelta::PixelDelta(p) => (p.y / win().scale_factor() / 40.0) as f32 }; ev(|e| e.wheel -= d) }
        WindowEvent::KeyboardInput { event: e, .. } => { if let Some(k) = held(e.physical_key) { ev(|v| if e.state == ElementState::Pressed { if !v.held.contains(&k) && !self.cmd() { v.held.push(k) } } else { v.held.retain(|q| *q != k) }); } if e.state == ElementState::Pressed { self.key(&e); } }
        _ => {} } }
}
thread_local! { static HAND: RefCell<Hand> = RefCell::default(); }
// прочитать все события; ms: сколько ждать, если их нет
pub fn pump(ms: u32) -> bool { let Some(mut l) = LOOP.with(|l| l.borrow_mut().take()) else { return true }; let r = HAND.with(|h| l.pump_app_events(Some(Duration::from_millis(ms as u64)), &mut *h.borrow_mut())); LOOP.with(|x| *x.borrow_mut() = Some(l)); !matches!(r, PumpStatus::Exit(_)) }
fn behind() -> bool { std::env::args().any(|a| a == "--behind") }
pub struct Win { pub h: Hw, before: ([i32; 4], bool) }
impl Win {
    // place: где окно стояло в прошлый раз (x, y, ширина, высота, развёрнуто)
    pub fn new(title: &str, place: Option<([i32; 4], bool)>, hidden: bool) -> Result<Win, String> {
        let l = EventLoop::with_user_event().build().map_err(|e| e.to_string())?; *BELL.lock().unwrap() = Some(l.create_proxy()); HIDDEN.set(hidden); let quiet = behind();
        #[allow(unused_mut)] let mut a = Window::default_attributes().with_title(title).with_decorations(false).with_visible(!hidden).with_active(!hidden && !quiet).with_min_inner_size(LogicalSize::new(420.0, 420.0));
        #[cfg(windows)] { use winit::platform::windows::WindowAttributesExtWindows; a = a.with_skip_taskbar(quiet || hidden).with_class_name(if hidden { "PromiscuityTest" } else { "PromiscuityLauncher" }); }
        LOOP.with(|x| *x.borrow_mut() = Some(l)); HAND.with(|h| h.borrow_mut().want = Some((a, quiet, place))); let t = Instant::now(); loop { pump(5); if let Some(e) = HAND.with(|h| h.borrow_mut().fail.take()) { log(&e); return Err(e); } if GL.with(|g| g.borrow().is_some()) { break; } if t.elapsed() > Duration::from_secs(20) { return Err("окно не открылось".into()); } }
        let w = win(); let z = w.inner_size(); EV.with(|e| { let mut e = e.borrow_mut(); e.size = (z.width, z.height); e.focus = true; });
        let h = match w.window_handle().map(|h| h.as_raw()) { #[cfg(windows)] Ok(RawWindowHandle::Win32(h)) => windows::Win32::Foundation::HWND(h.hwnd.get() as _), #[cfg(target_os = "macos")] Ok(RawWindowHandle::AppKit(h)) => Hw(h.ns_view.as_ptr() as isize), _ => Hw::default() };
        let r = Win { h, before: ([0; 4], false) }; r.hz(); Ok(r)
    }
    pub fn events(&self) -> Ev { let min = self.iconic(); EV.with(|e| { let mut e = e.borrow_mut(); let n = Ev { x: e.x, y: e.y, inside: e.inside, down: e.down, held: e.held.clone(), drag: e.drag, size: e.size, max: e.max, focus: e.focus, sizing: e.sizing, ..Default::default() }; e.min = min; std::mem::replace(&mut *e, n) }) }
    pub fn fake(&self, f: impl FnOnce(&mut Ev)) { EV.with(|e| f(&mut e.borrow_mut())) }
    pub fn on_step(&self, f: Box<dyn FnMut()>) { STEP.with(|s| *s.borrow_mut() = Some(f)) }
    // шапка: высота в точках и ширина кнопок справа
    pub fn area(&self, bar: i32, right: f32) { BAR.set((bar, right)) }
    pub fn minimize(&self) { win().set_minimized(true) } pub fn restore(&self) { win().set_minimized(false); if !HIDDEN.get() && !behind() { win().focus_window(); } } pub fn iconic(&self) -> bool { win().is_minimized().unwrap_or(false) }
    pub fn zoom(&self) { win().set_maximized(!win().is_maximized()) }
    pub fn full(&mut self) { if win().fullscreen().is_some() { win().set_fullscreen(None); } else { self.before = self.place(); win().set_fullscreen(Some(Fullscreen::Borderless(None))); } }
    pub fn place(&self) -> ([i32; 4], bool) { if win().fullscreen().is_some() { return self.before; } let (p, z) = (win().outer_position().unwrap_or_default(), win().inner_size()); ([p.x, p.y, z.width as i32, z.height as i32], win().is_maximized()) }
    pub fn hz(&self) -> f32 { let h = win().current_monitor().and_then(|m| m.refresh_rate_millihertz()).map_or(60.0, |h| h as f32 / 1000.0); let h = if h > 20.0 { h } else { 60.0 }; RATE.set(h); h }
    // пока идёт игра, мира в видеопамяти нет, а картинку интерфейса показываем как есть
    pub fn sheet(&mut self, px: Option<(&[u32], i32, i32, i32)>) { if let Some((px, w, h, k)) = px { let z = self.client(); surface(z.0, z.1); crate::gfx::sheet(px, w, h, k, z); } }
    pub fn flash(&self) { win().request_user_attention(Some(UserAttentionType::Informational)) }
    pub fn scale(&self) -> f32 { win().scale_factor() as f32 } pub fn client(&self) -> (u32, u32) { let z = win().inner_size(); (z.width, z.height) } pub fn title(&self, s: &str) { win().set_title(s) }
}
#[derive(Clone, Copy)] pub struct Bell; impl Bell { pub fn new(_: &Win) -> Bell { Bell } pub fn ring(self) { if let Some(p) = &*BELL.lock().unwrap() { let _ = p.send_event(()); } } }
