// Сцена фона: камера, свет, кенты, частицы. Видеокарты здесь нет, рисует render.rs.
use crate::{math::*, places::*};
pub const SEA: f32 = 62.8875 - 64.0;
pub const GLASSES: [&[u8; 26]; 5] = [b"##########################", b"##.#.#######..##.#.#######", b".##.#.######..###.#.#####.", b"..##.#.####....###.#.###..", b"...#######......#######..."];
pub fn glass_px(r: usize, q: usize) -> u8 { let row = GLASSES[r]; if row[q] == b'#' { return 1; } if r == 0 || r > 3 { return 0; } let l = row[..q].iter().rposition(|&c| c == b'#'); let n = row[q..].iter().position(|&c| c == b'#').map(|i| i + q); match (l, n) { (Some(l), Some(n)) if n - l < 4 => 2, _ => 0 } }

// ---------- палитры времени суток, ключ = высота солнца в градусах ----------
#[derive(Clone, Copy)]
pub struct Pal { pub e: f32, pub zen: V3, pub mid: V3, pub hor: V3, pub sun: V3, pub sky: V3, pub gnd: V3, pub cl: V3, pub cs: V3, pub cd: V3, pub lamp: f32, pub star: f32, pub fog: f32 }
fn pals() -> [Pal; 6] {
    let p = |e, zen, mid, hor, sun, sky, gnd, cl, cs, cd, lamp, star, fog| Pal { e, zen: hex(zen), mid: hex(mid), hor: hex(hor), sun, sky, gnd, cl: hex(cl), cs: hex(cs), cd: hex(cd), lamp, star, fog };
    [p(-14.0, 0x050916, 0x101a42, 0x2f4585, [0.46, 0.60, 1.06], [0.17, 0.22, 0.46], [0.12, 0.13, 0.28], 0x5c70b4, 0x33427e, 0x1c264f, 1.0, 1.0, 0.95),
     p(-6.0, 0x16235f, 0x4a3f8d, 0xf08f80, [0.55, 0.45, 0.78], [0.34, 0.33, 0.70], [0.42, 0.27, 0.40], 0xe29aae, 0x8a68a6, 0x4b4684, 0.95, 0.45, 0.8),
     p(2.0, 0x33479c, 0xc4648f, 0xff9a48, [3.1, 1.22, 0.50], [0.62, 0.52, 0.94], [0.80, 0.44, 0.44], 0xffc086, 0xe27f86, 0x8c619c, 0.65, 0.0, 0.85),
     p(11.0, 0x3570c4, 0xa59cd2, 0xffbf83, [3.0, 1.82, 0.92], [0.70, 0.74, 1.08], [0.74, 0.56, 0.52], 0xfff0d6, 0xf2bfa2, 0xa88cbc, 0.16, 0.0, 0.85),
     p(20.0, 0x1f69c8, 0x4ba4ee, 0xcdeef4, [2.7, 2.18, 1.50], [0.80, 0.92, 1.24], [0.66, 0.62, 0.62], 0xfffdf6, 0xd3def0, 0x9db8e0, 0.04, 0.0, 0.74),
     p(30.0, 0x1560c4, 0x3a95ec, 0xa9e0fb, [2.45, 2.20, 1.78], [0.84, 1.00, 1.30], [0.62, 0.64, 0.66], 0xffffff, 0xcfe0f5, 0xa4c3ea, 0.0, 0.0, 0.72)]
}
fn palette(e: f32) -> Pal {
    let p = pals(); let mut i = 0; while i < 4 && e > p[i + 1].e { i += 1; } let (a, b) = (p[i], p[i + 1]); let t = sat((e - a.e) / (b.e - a.e)); let m = |x, y| mix3(x, y, t);
    Pal { e, zen: m(a.zen, b.zen), mid: m(a.mid, b.mid), hor: m(a.hor, b.hor), sun: m(a.sun, b.sun), sky: m(a.sky, b.sky), gnd: m(a.gnd, b.gnd), cl: m(a.cl, b.cl), cs: m(a.cs, b.cs), cd: m(a.cd, b.cd), lamp: mix(a.lamp, b.lamp, t), star: mix(a.star, b.star, t), fog: mix(a.fog, b.fog, t) }
}
// восход и закат по месяцам (широта около 50), местное время
const RISE: [f32; 12] = [7.9, 7.2, 6.2, 6.1, 5.2, 4.8, 5.0, 5.7, 6.5, 7.2, 7.1, 7.8];
const SET: [f32; 12] = [16.4, 17.2, 18.0, 19.8, 20.6, 21.1, 21.0, 20.2, 19.1, 18.0, 16.3, 16.0];
pub struct SunAt { pub elev: f32, pub k: f32, pub night: bool }
pub fn sun_at(hour: f32, month: usize) -> SunAt {
    let (r, s) = (RISE[month], SET[month]); let day = (hour - r) / (s - r); let pi = std::f32::consts::PI;
    if (0.0..=1.0).contains(&day) { return SunAt { elev: (day * pi).sin() * 48.0, k: day, night: false }; }
    let n = (hour - s + 24.0).rem_euclid(24.0) / (24.0 - (s - r)); SunAt { elev: -(n * pi).sin() * 40.0, k: n, night: true }
}
#[derive(Clone, Copy)] pub struct Light { pub p: Pal, pub sun: V3, pub dir: V3, pub disc: V3, pub disc_vis: f32, pub glow: f32, pub moon: V3 }

// ---------- кенты ----------
#[derive(Clone)] pub struct Body { pub skin: [V3; 2], pub hair: [V3; 2], pub shirt: [V3; 2], pub legs: [V3; 2], pub cape: V3, pub pack: u8, pub face: [&'static [u8; 8]; 8], pub hat: bool, pub wear: Option<(usize, bool)> }
#[derive(Clone)] pub struct Person { pub id: String, pub me: bool, pub no: usize, pub look: Body, pub part: f32, pub t: f32, pub p: V3, pub rot: f32, pub pitch: f32, pub roll: f32, pub prone: bool, pub soar: bool, pub wings: f32, pub still: bool, pub ph: f32, pub hop: f32, pub wave: f32, pub glass: Option<f32> }
pub struct Mate { pub id: String, pub me: bool, pub look: Body, pub part: f32 }
impl Person { pub fn new(id: &str, look: Body) -> Person { Person { id: id.into(), me: false, no: 0, look, part: 1.0, t: 0.0, p: [0.0, -999.0, 0.0], rot: 0.0, pitch: 0.0, roll: 0.0, prone: false, soar: false, wings: 0.0, still: false, ph: 0.0, hop: 0.0, wave: 0.0, glass: None } } }

#[derive(Clone, Copy, PartialEq)] pub enum Kind { Plain, Smoke, Petal, Fly, Snow }
#[derive(Clone, Copy)] pub struct Part { pub p: V3, pub v: V3, pub life: f32, pub age: f32, pub size: f32, pub grow: f32, pub col: V3, pub e: f32, pub a: f32, pub g: f32, pub rot: f32, pub kind: Kind }
pub const PART: Part = Part { p: [0.0; 3], v: [0.0; 3], life: 1.0, age: 0.0, size: 1.0, grow: 0.0, col: [1.0; 3], e: 0.0, a: 1.0, g: 0.0, rot: 0.0, kind: Kind::Plain };
#[derive(Clone, Copy)] pub struct Extra { pub p: V3, pub s: V3, pub col: V3, pub e: f32, pub rot: f32 }
#[derive(Clone, Copy)] pub struct Glass { pub p: V3, pub y: f32, pub rot: f32, pub s: f32 }
#[repr(C)] #[derive(Clone, Copy)] pub struct Cube { pub p: V3, pub e: f32, pub c: V3, pub a: f32, pub s: V3, pub rot: f32 }

// ---------- камера ----------
#[derive(Clone, Copy, Default, PartialEq)] pub struct View { pub at: V3, pub focus: V3, pub az: f32, pub el: f32, pub dist: f32, pub fov: f32, pub sway: f32, pub rise: f32 }
#[derive(Clone, Copy, Default)] pub struct Pose { pub eye: V3, pub yaw: f32, pub pitch: f32, pub roll: f32, pub fov: f32, pub base: Option<f32> }
#[derive(Clone, Copy)] pub struct Cam { pub eye: V3, pub f: V3, pub r: V3, pub u: V3, pub vp: M4, pub rp: M4, pub eye2: V3, pub tan: [f32; 2], pub near: f32, pub far: f32 }
struct Fly { fix: Option<Pose>, base: f32, from: View, az: f32, el: f32, t: f32, tt: f32, h: f32, l: f32, seated: bool }
fn ease_fly(x: f32) -> f32 { x * x * x * (x * (x * 6.0 - 15.0) + 10.0) }
pub fn at(p: V3) -> V3 { [p[0] - 2016.0, p[1] - 64.0, p[2] - 352.0] }

pub struct Scene {
    pub w: u32, pub h: u32, pub time: f32, pub hour: f32, pub month: usize, pub snow: f32, pub veil: f32, pub build: f32, pub pokes: [[f32; 4]; 4], pub poke_k: [f32; 4], poke_i: usize,
    pub az: f32, pub az_v: f32, pub el: f32, pub shift: [f32; 2], pub shift_to: [f32; 2], pub foot: [f32; 4], pub people: Vec<Person>, mates: Vec<Mate>, pub dim: f32, pub flash: f32, pub mouse: [f32; 2], mouse_s: [f32; 2], pub parts: Vec<Part>, pub glass: Option<Glass>, pub moon: f32,
    pub view: View, fly: Option<Fly>, pub free: Option<Pose>, pub sun_az: f32, sun_top: f32, pub cfg: Place, pub hold: bool, pub off: [f32; 2], pub flyer: Option<Person>, pub extra: Vec<Extra>, pub hc: Vec<f32>, pub hcs: [f32; 2], pub cam: Option<Cam>, pub cut: bool, pub cubes: Vec<Cube>, pub landed: bool,
}
impl Scene {
    pub fn new() -> Scene {
        let c = PLACES[0]; let mut s = Scene { w: 640, h: 360, time: 0.0, hour: 12.0, month: 0, snow: 0.0, veil: NO_VEIL, build: 1.0, pokes: [[0.0, 0.0, 0.0, -99.0]; 4], poke_k: [1.0; 4], poke_i: 0, az: 0.0, az_v: 0.0, el: 0.0, shift: [0.0; 2], shift_to: [0.0; 2], foot: [1.0, 1.0, 0.0, 1.0], people: vec![], mates: vec![], dim: 1.0, flash: 0.0, mouse: [0.0; 2], mouse_s: [0.0; 2], parts: vec![], glass: None, moon: 0.5,
            view: View::default(), fly: None, free: None, sun_az: 0.0, sun_top: 20.0, cfg: c, hold: false, off: [0.0; 2], flyer: None, extra: vec![], hc: vec![], hcs: [576.0, 704.0], cam: None, cut: true, cubes: vec![], landed: false }; s.view = s.orbit(&c); s
    }
    // место задано глазами и точкой взгляда; камера качается вокруг опоры в piv блоках перед глазами
    pub fn orbit(&self, c: &Place) -> View { let (e, a) = (at(c.eye), at(c.at)); let d = sub(e, a); let l = len(d); let dist = if c.piv > 0.0 { c.piv } else { l }; View { at: mad(e, d, -dist / l), focus: a, az: d[0].atan2(d[2]) / RAD, el: (d[1] / l).asin() / RAD, dist, fov: c.fov, sway: c.sway, rise: c.rise } }
    pub fn flying(&self) -> bool { self.fly.is_some() }
    pub fn see(&mut self, c: &Place, cut: bool, t: f32) {
        self.cfg = *c; let to = self.orbit(c); self.parts.retain(|p| p.kind != Kind::Plain); self.glass = None;
        if cut { self.view = to; self.fly = None; self.free = None; self.az = 0.0; self.el = 0.0; self.az_v = 0.0; self.sun_az = to.az + 180.0; self.cut = true; self.seat(); return; }
        let fix = self.free.take(); let a = fix.unwrap_or_else(|| self.pose(&self.view, 0.0, 0.0).0); let b = self.pose(&to, 0.0, 0.0).0; let l = (b.eye[0] - a.eye[0]).hypot(b.eye[2] - a.eye[2]); let mut h = (l * 0.16).max(6.0);
        for _ in 0..9 { let ok = (1..32).all(|i| { let s = ease_fly(i as f32 / 32.0); let p = mix3(a.eye, b.eye, s); s <= 0.04 || s >= 0.96 || p[1] + h * 4.0 * s * (1.0 - s) >= self.over(p[0], p[2]) + 7.0 }); if ok { break; } h += 16.0; }
        self.fly = Some(Fly { fix, base: self.sun_az, from: self.view, az: self.az, el: self.el, t: 0.0, tt: if t > 0.0 { t } else { clamp(1.5 + l / 210.0, 1.8, 3.6) }, h, l, seated: false }); self.view = to; self.az = 0.0; self.el = 0.0; self.az_v = 0.0;
    }
    pub fn crowd(&mut self, l: Vec<Mate>) { self.mates = l; self.seat(); }
    // я всегда на нулевом месте, кто уже стоит, тот не двигается, новенький берёт первое свободное
    fn seat(&mut self) {
        let c = self.cfg; let same = |q: &Person| if c.spots.is_empty() { q.soar } else { !q.soar && c.spots.get(q.no).is_some_and(|s| { let p = at([s[0], s[1], s[2]]); (p[0] - q.p[0]).hypot(p[2] - q.p[2]) < 0.1 }) };
        let mut old: Vec<Person> = std::mem::take(&mut self.people).into_iter().filter(|q| same(q)).collect(); let mut busy: Vec<usize> = self.mates.iter().filter_map(|m| old.iter().find(|q| q.id == m.id && (q.no == 0) == m.me).map(|q| q.no)).collect(); let mut out = vec![];
        for m in &self.mates {
            if let Some(i) = old.iter().position(|q| q.id == m.id && (q.no == 0) == m.me) { let mut q = old.swap_remove(i); q.look = m.look.clone(); q.part = m.part; q.me = m.me; out.push(q); continue; }
            let mut n = if m.me { 0 } else { 1 }; while n > 0 && busy.contains(&n) { n += 1; } busy.push(n); let mut o = Person::new(&m.id, m.look.clone()); o.me = m.me; o.no = n; o.part = m.part; o.t = n as f32 * 1.7;
            if c.spots.is_empty() { o.prone = true; o.soar = true; o.wings = 1.0; o.still = true; o.ph = n as f32 * 2.4; } else { let Some(s) = c.spots.get(n) else { continue }; o.p = at([s[0], s[1], s[2]]); o.rot = s[3] * RAD; } out.push(o);
        }
        self.people = out;
    }
    pub fn me(&mut self) -> Option<&mut Person> { self.people.iter_mut().find(|p| p.me) }
    fn soar(&mut self, i: usize) { let [x, y, z, r] = self.cfg.air; let t = self.time; let h = &mut self.people[i]; if r == 0.0 { return; } let a = h.ph + t * 8.5 / r; let c = at([x, y, z]); h.p = [c[0] + a.cos() * r, c[1] + (t * 0.45 + h.ph * 2.0).sin() * 2.2, c[2] + a.sin() * r]; h.rot = -a; h.roll = -0.42; h.pitch = (t * 0.45 + h.ph * 2.0).cos() * 0.16; }
    fn over(&self, x: f32, z: f32) -> f32 { let (w, h) = ((self.hcs[0] / 16.0) as i32, (self.hcs[1] / 16.0) as i32); let (i, j) = (((x + self.hcs[0] / 2.0) / 16.0).floor() as i32, ((z + self.hcs[1] / 2.0) / 16.0).floor() as i32); let mut m = 0f32; for a in -1..2 { for b in -1..2 { let (q, r) = (i + a, j + b); if q >= 0 && r >= 0 && q < w && r < h { m = m.max(self.hc.get((r * w + q) as usize).copied().unwrap_or(0.0)); } } } m }
    pub fn pose(&self, w: &View, az: f32, el: f32) -> (Pose, [f32; 2]) { let t = self.time; let a = az + (t * 0.11).sin() * w.sway + self.mouse_s[0] * w.sway * 0.9; let e = el + (t * 0.083 + 1.0).sin() * w.rise * 0.5 - self.mouse_s[1] * 0.7; (self.spot(w, a, e), [a, e]) }
    pub fn spot(&self, w: &View, az: f32, el: f32) -> Pose { let a = (w.az + az) * RAD; let e = clamp(w.el + el, -24.0, 80.0) * RAD; let d = w.dist; Pose { eye: [w.at[0] + a.sin() * e.cos() * d, w.at[1] + e.sin() * d, w.at[2] + a.cos() * e.cos() * d], yaw: a / RAD + 180.0, pitch: -e / RAD, roll: 0.0, fov: w.fov, base: None } }
    fn camera(&mut self, dt: f32) -> Cam {
        let (mut p, off) = self.pose(&self.view, self.az, self.el); self.off = off; let mut roll = 0.0; let mut base = self.view.az + 180.0; let mut seat = false;
        if let Some(f) = self.free { p = f; roll = f.roll; base = f.base.unwrap_or(f.yaw); }
        else if let Some(mut f) = self.fly.take() {
            f.t += dt; if !f.seated && f.t > f.tt * 0.5 { f.seated = true; seat = true; } let x = sat(f.t / f.tt); let s = ease_fly(x); let a = f.fix.unwrap_or_else(|| self.pose(&f.from, f.az, f.el).0); let arc = 4.0 * s * (1.0 - s); let dy = wrap(p.yaw - a.yaw); base = f.base + wrap(self.view.az + 180.0 - f.base) * s;
            let mut e = mix3(a.eye, p.eye, s); e[1] += f.h * arc; p = Pose { eye: e, yaw: a.yaw + dy * s, pitch: mix(a.pitch, p.pitch, s) - arc * (4.0 + f.l * 0.06).min(22.0), fov: mix(a.fov, p.fov, s) + arc * 7.0, roll: 0.0, base: None }; roll = clamp(dy / 90.0, -1.0, 1.0) * arc * -7.0; if x < 1.0 { self.fly = Some(f); } else { self.landed = true; }
        }
        if seat { self.seat(); } self.sun_az = base; self.sun_top = clamp(p.pitch + p.fov * 0.5 - 7.0, 6.0, 22.0); self.lens(&p, roll, 1.0, 1.0, -self.shift[0], -self.shift[1])
    }
    // hx, hy: во сколько раз кадр шире обычного; ox, oy: сдвиг центра
    pub fn lens(&self, p: &Pose, roll: f32, hx: f32, hy: f32, ox: f32, oy: f32) -> Cam {
        let asp = self.w as f32 / self.h as f32; let ty = (p.fov * RAD / 2.0).tan() * clamp(1.6 / asp, 1.0, 1.4); let (y, r) = (p.yaw * RAD, roll * RAD); let f = dir_of(p.yaw, p.pitch); let up = [r.sin() * y.cos(), r.cos(), -r.sin() * y.sin()]; let (m, r, u, f) = look_at(p.eye, add(p.eye, f), up);
        let (near, far) = (1.2, 9500.0); let vp = mul(&persp(ty * asp * hx, ty * hy, near, far, ox, oy), &m); let mir = [1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 2.0 * SEA, 0.0, 1.0]; Cam { eye: p.eye, f, r, u, vp, rp: mul(&vp, &mir), eye2: [p.eye[0], 2.0 * SEA - p.eye[1], p.eye[2]], tan: [ty * asp, ty], near, far }
    }
    pub fn light(&self) -> Light {
        let s = sun_at(self.hour, self.month); let k = s.k; let p = palette(s.elev); let vec = |a: f32, e: f32| dir_of(self.sun_az + a, e); let pi = std::f32::consts::PI;
        // солнце встаёт слева от взгляда, в полдень светит из-за спины, садится справа
        let dir = if !s.night { vec(62.0 + 236.0 * k, s.elev.max(8.0)) } else { vec(mix(58.0, -58.0, k), mix(28.0, 50.0, (k * pi).sin())) }; let lit = 1.0 - smooth(-6.0, 0.0, s.elev) * smooth(3.0, 0.0, s.elev.abs()) * 0.55;
        let c = &self.cfg; let (sm, se) = (c.rise0, c.set0); let low = if !s.night { if k < 0.5 { mix(sm, sm + 24.0, k * 2.0) } else { mix(se - 24.0, se, k * 2.0 - 1.0) } } else if k < 0.5 { se } else { sm }; let disc = vec(low, self.sun_top.min((s.elev * 0.7).max(2.8)));
        Light { p, sun: scale(p.sun, lit), dir, disc, disc_vis: smooth(-3.0, 1.5, s.elev) * (1.0 - smooth(24.0, 32.0, s.elev)), glow: smooth(-13.0, 0.0, s.elev) * (1.0 - smooth(14.0, 32.0, s.elev) * 0.8), moon: vec(c.moon_az, c.moon_el * mix(0.62, 1.0, (k * pi).sin())) }
    }
    pub fn poked(&self) -> bool { self.pokes.iter().any(|p| self.time - p[3] < 4.0) }
    // один шаг: всё, что движется само. ready: мир уже в видеопамяти
    pub fn step(&mut self, dt: f32, ready: bool) -> (Cam, Light) {
        self.time += dt; for i in 0..2 { self.mouse_s[i] += (self.mouse[i] - self.mouse_s[i]) * (dt * 2.5).min(1.0); self.shift[i] += (self.shift_to[i] - self.shift[i]) * ease(4.5, dt); }
        self.az = clamp(self.az + self.az_v * dt, -34.0, 34.0); self.az_v *= (-dt * 2.2).exp(); if !self.hold { self.az *= (-dt * 0.35).exp(); self.el *= (-dt * 0.6).exp(); } self.flash *= (-dt * 9.0).exp();
        let c = self.camera(dt); self.cam = Some(c); let l = self.light(); self.fill(dt, &l, ready); (c, l)
    }
    // ---------- частицы ----------
    pub fn spawn(&mut self, p: Part) { if self.parts.len() < 1500 { self.parts.push(p); } }
    fn fill(&mut self, dt: f32, l: &Light, ready: bool) {
        let cam = self.cam.unwrap(); let e = cam.eye; let mut d = std::mem::take(&mut self.cubes); d.clear(); let live = dt > 0.0;
        let front = |a: f32, b: f32, w: f32, h: f32| { let z = mix(a, b, rnd().sqrt()); let x = (rnd() - 0.5) * 2.0 * w * z * cam.tan[0]; let y = (rnd() - 0.5) * 2.0 * h * z * cam.tan[1]; mad(mad(mad(e, cam.f, z), cam.r, x), cam.u, y) };
        if live && ready && self.build > 0.97 {
            for s in SMOKE { let s = at(s); if (s[0] - e[0]).hypot(s[2] - e[2]) < 520.0 && rnd() < dt * 1.6 { self.spawn(Part { p: [s[0] + rnd() - 0.5, s[1], s[2] + rnd() - 0.5], v: [0.9 + rnd() * 0.8, 2.6 + rnd() * 1.4, 0.4 + rnd() * 0.5], life: 6.0 + rnd() * 4.0, size: 1.3, grow: 0.7, col: [0.5, 0.5, 0.56], a: 0.8, kind: Kind::Smoke, ..PART }); } }
            if self.cfg.petals && self.snow < 0.3 && rnd() < dt * 12.0 { self.spawn(Part { p: front(8.0, 70.0, 1.0, 0.9), v: [1.6 + rnd() * 1.4, -1.5 - rnd(), 0.8 + rnd()], life: 7.0, size: 0.16 + rnd() * 0.1, col: [0.95, 0.5, 0.68], kind: Kind::Petal, rot: rnd() * 6.0, ..PART }); }
            if l.p.lamp > 0.6 && self.snow < 0.3 && rnd() < dt * 5.0 { self.spawn(Part { p: front(8.0, 60.0, 0.9, 0.35), v: [rnd() - 0.5, rnd() * 0.4, rnd() - 0.5], life: 6.0, size: 0.14, col: [0.9, 0.85, 0.25], e: 1.6, kind: Kind::Fly, ..PART }); }
        }
        if live && self.snow > 0.05 { let mut k = self.snow * dt * 130.0; while k > 0.0 { if rnd() < k { let mut p = front(5.0, 95.0, 1.15, 1.1); p[1] += 6.0; self.spawn(Part { p, v: [1.4 + rnd(), -5.0 - rnd() * 2.5, 0.6 + rnd()], life: 7.0, size: 0.10 + rnd() * 0.16, col: [0.9, 0.95, 1.05], e: 0.10, kind: Kind::Snow, ..PART }); } k -= 1.0; } }
        self.parts.retain_mut(|p| {
            p.age += dt; if p.age > p.life { return false; } p.v[1] -= p.g * dt; let w = match p.kind { Kind::Petal => (p.age * 2.4 + p.rot).sin() * 1.3, Kind::Snow => (p.age * 1.3 + p.p[0]).sin() * 0.8, _ => 0.0 }; p.p = [p.p[0] + (p.v[0] + w) * dt, p.p[1] + p.v[1] * dt, p.p[2] + (p.v[2] + w * 0.6) * dt];
            let k = p.age / p.life; let s = p.size + p.grow * p.age; let pet = p.kind == Kind::Petal; let fin = if pet || p.kind == Kind::Snow { (p.age * 2.0).min(1.0) } else { 1.0 }; let a = if p.kind == Kind::Smoke { p.a * (1.0 - k) * (p.age * 3.0).min(1.0) } else { fin * if k > 0.8 { (1.0 - k) * 5.0 } else { 1.0 } };
            d.push(Cube { p: p.p, s: if pet { [s, s * 0.35, s] } else { [s; 3] }, c: p.col, a, e: if p.kind == Kind::Fly { p.e * (0.5 + 0.5 * (p.age * 5.0 + p.p[0]).sin()) } else { p.e }, rot: p.rot + if pet { p.age * 2.0 } else { 0.0 } }); true });
        for b in BEACONS { let b = at(b); let q = (b[0] - e[0]).hypot(b[2] - e[2]); let w = (q * cam.tan[1] / self.h as f32 * 1.9).max(0.5); let t = 420.0 - b[1]; d.push(Cube { p: [b[0], b[1] + t / 2.0, b[2]], s: [w, t, w], c: [0.55, 0.62, 0.8], a: 1.0, e: 0.2 + l.p.lamp * 0.3, rot: 0.0 }); }
        for i in 0..self.people.len() { if self.people[i].soar { self.soar(i); } person(&mut self.people[i], &mut d, dt); }
        if let Some(f) = &mut self.flyer { person(f, &mut d, dt); }
        d.extend(self.extra.iter().map(|q| Cube { p: q.p, s: q.s, c: q.col, a: 1.0, e: q.e, rot: q.rot }));
        // пиксельные очки «deal with it»
        if let Some(g) = self.glass { let (s, ca, sa) = (g.s, g.rot.cos(), g.rot.sin()); for r in 0..5 { for q in 0..26 { let k = glass_px(r, q); if k == 0 { continue; } let (x, y) = ((q as f32 - 12.5) * s, (2.0 - r as f32) * s); for z in 0..if r == 0 { 3 } else { 1 } { let z = z as f32 * s * 0.98; d.push(Cube { p: [g.p[0] + x * ca - z * sa, g.p[1] + g.y + y, g.p[2] - x * sa - z * ca], s: [s * 1.002; 3], c: if k == 2 { [0.95, 0.97, 1.0] } else { [0.012, 0.012, 0.018] }, a: 1.0, e: if k == 2 { 0.25 } else { 0.0 }, rot: g.rot }); } } } }
        d.truncate(2600); self.cubes = d;
    }
    // точка мира -> арт-пиксели окна и глубина
    pub fn project(&self, p: V3) -> Option<V3> { let m = &self.cam?.vp; let g = |i: usize| m[i] * p[0] + m[4 + i] * p[1] + m[8 + i] * p[2] + m[12 + i]; let w = g(3); if w <= 0.0 { None } else { Some([(g(0) / w * 0.5 + 0.5) * self.w as f32, (0.5 - g(1) / w * 0.5) * self.h as f32, w]) } }
    pub fn ray(&self, x: f32, y: f32) -> V3 { let c = self.cam.unwrap(); let (x, y) = (x / self.w as f32 * 2.0 - 1.0 - self.shift[0], 1.0 - y / self.h as f32 * 2.0 - self.shift[1]); norm(mad(mad(c.f, c.r, x * c.tan[0]), c.u, y * c.tan[1])) }
    pub fn chips(&mut self, p: V3, t: f32, col: V3, n: usize) { let s = clamp(t / 110.0, 0.35, 1.4); for _ in 0..n { let r = || rnd() - 0.5; self.spawn(Part { p: add(p, [r() * 2.0, r() * 2.0, r() * 2.0]), v: [r() * 14.0 * s, (9.0 + rnd() * 12.0) * s, r() * 14.0 * s], g: 30.0 * s, life: 0.9 + rnd() * 0.5, size: (0.6 + rnd() * 0.6) * s, col: col.map(|c| c * (0.8 + rnd() * 0.5)), rot: rnd() * 6.0, ..PART }); } }
    pub fn firework(&mut self, p: V3) { let col = [[1.0, 0.35, 0.2], [1.0, 0.75, 0.2], [0.35, 1.0, 0.7], [0.5, 0.65, 1.0], [1.0, 0.45, 0.8]][pick(5)]; for _ in 0..80 { let (a, z) = (rnd() * 6.283, rnd() * 2.0 - 1.0); let (r, s) = ((1.0 - z * z).sqrt(), 24.0 + rnd() * 9.0); self.spawn(Part { p, v: [a.cos() * r * s, z * s + 4.0, a.sin() * r * s], g: 13.0, life: 1.1 + rnd() * 0.7, size: 1.5, col, e: 2.4, ..PART }); } self.flash = 0.05; }
    pub fn poke(&mut self, p: V3, k: f32) { self.poke_i = (self.poke_i + 1) % 4; self.pokes[self.poke_i] = [p[0], p[1], p[2], self.time]; self.poke_k[self.poke_i] = k; }
}
// человек из кубиков в пропорциях игрока. prone: летит на элитрах, part: сколько тела уже собрано
fn person(h: &mut Person, out: &mut Vec<Cube>, dt: f32) {
    const S: f32 = 0.94 / 16.0; h.t += dt; h.hop = (h.hop - dt).max(0.0); if dt > 0.0 && h.hop == 0.0 && !h.prone && !h.still && rnd() < dt * 0.07 { h.hop = 0.45; } h.wave = (h.wave - dt).max(0.0); let l = &h.look;
    let y0 = h.p[1] + if h.hop > 0.0 { ((0.45 - h.hop) / 0.45 * std::f32::consts::PI).sin() * 0.75 } else { 0.0 }; let (n, k) = h.rot.sin_cos(); let (sp, cp) = h.pitch.sin_cos(); let (sr, cr) = h.roll.sin_cos(); let up = if h.wave > 0.0 { 9.0 + (h.t * 14.0).sin() * 2.0 } else { 0.0 }; let br = (h.t * 1.7).sin() * 0.25; let part = if h.part < 1.0 { h.part * 32.0 } else { 99.0 };
    let mut bx = |mut x: f32, mut y: f32, mut z: f32, w: f32, mut hh: f32, mut d: f32, c: V3, e: f32| {
        let a = if y - hh / 2.0 > part { 0.3 } else { 1.0 }; let (a, e) = if e < 0.0 { (a + 2.0, -1.0 - e) } else { (a, e) }; if h.prone { let (yy, zz) = (-z, y - 16.0); let (xx, v) = (x * cr + yy * sr, yy * cr - x * sr); y = v * cp + zz * sp; z = zz * cp - v * sp; x = xx; std::mem::swap(&mut hh, &mut d); }
        out.push(Cube { p: [h.p[0] + (k * x + n * z) * S, y0 + y * S, h.p[2] + (-n * x + k * z) * S], s: [w * S, hh * S, d * S], c, a, e, rot: h.rot }); };
    // настоящий скин: угол развёртки тела, угол накладки, размеры, место. Накладка чуть больше тела, как в игре. Минус в свечении значит «бери цвет из скина»
    if let Some((no, slim)) = l.wear {
        let v0 = no as f32 * 64.0; let aw = if slim { 3.0 } else { 4.0 }; let ax = 4.0 + aw / 2.0; let lie = if h.prone { -2.0 } else { -1.0 }; let (ay, am) = if h.wave > 0.0 && !h.prone { (17.0 + up, -3.0) } else { (18.0 + br, lie) };
        for (a, b, s, x, y, m, o) in [([0, 0], [32, 0], [8.0, 8.0, 8.0], 0.0, 28.0, lie, 1.0), ([16, 16], [16, 32], [8.0, 12.0, 4.0], 0.0, 18.0, lie, 0.5), ([0, 16], [0, 32], [4.0, 12.0, 4.0], -1.98, 6.0, lie, 0.4), ([16, 48], [0, 48], [4.0, 12.0, 4.0], 1.98, 6.0, lie, 0.4), ([40, 16], [40, 32], [aw, 12.0, 4.0], -ax, 18.0 + br, lie, 0.45), ([32, 48], [48, 48], [aw, 12.0, 4.0], ax, ay, am, 0.45)] {
            for (uv, o) in [(a, 0.0), (b, o)] { bx(x, y, 0.0, s[0] + o, s[1] + o, s[2] + o, [uv[0] as f32, uv[1] as f32 + v0, s[0] + s[1] * 16.0 + s[2] * 256.0], m); }
        }
    } else {
    let boot = [0.02, 0.018, 0.022]; let sk = l.skin[0];
    for (i, q) in [(0, -1.0f32), (1, 1.0)] { bx(q * 2.0, 7.0, 0.0, 3.9, 10.0, 4.0, l.legs[i], 0.0); bx(q * 2.0, 1.0, 0.0, 4.1, 2.0, 4.4, boot, 0.0); bx(q * 6.0, 21.0 + if i > 0 { up } else { br }, 0.0, 3.9, 6.0, 4.0, l.shirt[1], 0.0); bx(q * 6.0, 15.0 + if i > 0 { up * 1.5 } else { br }, 0.0, 3.7, 6.0, 3.8, sk, 0.0); }
    bx(0.0, 18.5, 0.0, 8.0, 11.0, 4.0, l.shirt[0], 0.0); bx(0.0, 12.6, 0.0, 8.2, 1.2, 4.2, boot, 0.0);
    match l.pack {
        1 => { bx(0.0, 19.0, -3.4, 6.0, 7.0, 2.8, [0.19, 0.085, 0.035], 0.0); bx(0.0, 21.6, -3.7, 6.4, 2.4, 3.0, [0.27, 0.13, 0.055], 0.0); bx(0.0, 18.6, -5.0, 1.4, 1.6, 0.6, [0.75, 0.52, 0.12], 0.0); }
        2 => for i in 0..4 { let f = i as f32; bx(0.0, 22.0 - f * 4.0, -2.7 - f * (0.35 + 0.25 * (h.t * 1.9 + f * 0.6).sin()), 8.4, 4.1, 0.8, if i % 2 > 0 { l.hair[1] } else { l.cape }, 0.0); },
        3 => for i in 0..9 { let f = i as f32; bx(-4.5 + f * 1.1, 13.5 + f * 1.25, -2.9, 1.5, 1.5, 0.9, [0.16, 0.08, 0.035], 0.0); if i > 5 { bx(-1.0 + (f - 5.0) * 0.6, 25.0 - (f - 6.0) * 0.2, -2.9, 2.0, 1.6, 1.0, [0.12, 0.62, 0.58], 0.0); bx(6.2, 21.0 - (f - 6.0) * 1.6, -2.9, 1.6, 2.0, 1.0, [0.12, 0.62, 0.58], 0.0); } }, _ => {}
    }
    bx(0.0, 28.0, 0.0, 8.0, 8.0, 8.0, sk, 0.0); bx(0.0, 30.7, -0.1, 8.7, 3.0, 8.6, l.hair[0], 0.0); bx(0.0, 27.6, -4.05, 8.6, 4.6, 0.8, l.hair[1], 0.0); for q in [-1.0, 1.0] { bx(q * 4.15, 28.6, -1.6, 0.6, 3.6, 5.0, l.hair[0], 0.0); }
    if !h.prone { for j in 2..8 { for i in 0..8 { let mut c = l.face[j][i]; if h.glass.is_some() && (c == b'k' || c == b'w') { c = if j == 3 { b'H' } else if j == 4 && (i == 2 || i == 5) { b'k' } else if j == 4 && (i == 1 || i == 6) { b'w' } else { b's' }; } let col = match c { b'h' => l.hair[0], b'H' => l.hair[1], b'S' => l.skin[1], b'k' => [0.012, 0.012, 0.02], b'w' => [0.85, 0.9, 1.0], b'm' => [0.33, 0.08, 0.06], _ => continue }; bx(i as f32 - 3.5, 31.5 - j as f32, 4.05, 1.02, 1.02, 0.5, col, 0.0); } } }
    }
    if l.hat { let (r, w) = ([0.58, 0.025, 0.05], [0.86, 0.9, 0.98]); bx(0.0, 32.2, 0.0, 9.4, 1.8, 9.4, w, 0.0); bx(0.0, 34.6, 0.0, 8.0, 3.6, 8.0, r, 0.0); bx(0.8, 37.4, 0.0, 4.6, 2.8, 4.6, r, 0.0); bx(3.0, 38.6, 0.0, 2.6, 2.6, 2.6, w, 0.0); }
    if let Some(v) = h.glass { let g = 0.44; for r in 0..5 { for q in 0..26 { let w = glass_px(r, q); if w > 0 { bx((q as f32 - 12.5) * g, 28.9 - r as f32 * g + v, 4.8, g * 1.02, g * 1.02, g, if w == 2 { [0.95, 0.97, 1.0] } else { [0.008, 0.008, 0.014] }, if w == 2 { 0.3 } else { 0.0 }); } } } }
    if h.wings > 0.0 { let o = h.wings; for q in [-1.0f32, 1.0] { for i in 0..8 { let f = i as f32; let len = (19.0 - (f - 2.0).abs() * 1.7) * (0.45 + 0.55 * o); let c = if i % 3 == 2 { 0.20 } else { 0.33 + (i & 1) as f32 * 0.05 }; bx(q * (2.0 + f * 2.5 * o), 23.0 - len / 2.0 - f * 0.5, -2.8 - f * 0.35 * o + (h.t * 5.0 + f * 0.4).sin() * 0.12 * f, 2.6, len, 0.9, [c, c * 1.02, c * 1.22], 0.0); } } }
}
