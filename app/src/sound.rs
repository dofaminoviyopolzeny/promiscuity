// Весь звук считается на лету: ни одного файла. Поток молчит и ничего не ест, пока нечего играть.
use crate::math::*;
use std::{sync::mpsc::*, time::{Duration, Instant}};
#[cfg(windows)] use windows::Win32::{Foundation::CloseHandle, Media::Audio::*, System::{Com::*, Threading::*}};
const SR: f32 = 48000.0;
#[derive(Clone, Copy, PartialEq)] enum Wave { Sine, Tri, Square } #[derive(Clone, Copy, PartialEq)] enum Pass { Band, Low }
#[derive(Clone, Copy)] enum Kind { Tone { w: Wave, ph: f32, a: f32, wet: f32 }, Hiss { q: f32, ty: Pass, s: [f32; 4] } }
#[derive(Clone, Copy)] struct Voice { t: f32, d: f32, v: f32, f: f32, to: f32, k: Kind }
enum Cmd { Play(Vec<Voice>), Wind(f32) }
pub struct Sound { pub on: bool, tx: Sender<Cmd>, last: Vec<(&'static str, Instant)>, k: f32, buf: Vec<Voice>, wind: f32 }
impl Sound {
    pub fn new(on: bool, live: bool) -> Sound { let (tx, rx) = channel(); if live { let _ = std::thread::Builder::new().stack_size(256 << 10).name("sound".into()).spawn(move || run(rx)); } Sound { on, tx, last: vec![], k: 1.0, buf: vec![], wind: 0.0 } }
    // громкость каждого звука, выровнена по замеру
    fn ok(&mut self, k: &'static str, gap: f32) -> bool { if !self.on { return false; } let n = Instant::now(); match self.last.iter_mut().find(|l| l.0 == k) { Some(l) => { if n.duration_since(l.1).as_secs_f32() < gap { return false; } l.1 = n; } None => self.last.push((k, n)) } self.k = match k { "tick" | "step" => 5.0, "tap" => 4.5, "scrape" => 8.0, "chain" => 2.8, "pop" => 3.2, "whoosh" => 3.0, "clang" => 1.6, "boom" => 1.2, _ => 1.0 }; true }
    fn tone(&mut self, f: f32, t: f32, d: f32, v: f32, w: Wave, to: f32, wet: f32) { self.buf.push(Voice { t: -t, d, v: v * self.k, f, to, k: Kind::Tone { w, ph: 0.0, a: 0.004, wet } }); }
    fn hiss(&mut self, t: f32, d: f32, v: f32, f: f32, q: f32, ty: Pass, to: f32) { self.buf.push(Voice { t: -t, d, v: v * self.k, f, to, k: Kind::Hiss { q, ty, s: [0.0; 4] } }); }
    fn go(&mut self) { let b = std::mem::take(&mut self.buf); let _ = self.tx.send(Cmd::Play(b)); }
    pub fn play(&mut self, k: &str) { match k { "tick" => self.tick(), "tap" => self.tap(), "level" => self.level(), _ => {} } }
    // нотный блок: пентатоника, чем выше блок, тем выше нота
    pub fn note(&mut self, i: i32, v: f32, t: f32) { if !self.ok("note", if t > 0.0 { 0.0 } else { 0.02 }) { return; } let f = 261.63 * 2f32.powf(([0, 2, 4, 7, 9][i.rem_euclid(5) as usize] + 12 * i.div_euclid(5)) as f32 / 12.0); self.tone(f, t, 0.9, v, Wave::Tri, 0.0, 0.7); self.tone(f * 2.0, t, 0.35, v * 0.35, Wave::Sine, 0.0, 0.5); self.hiss(t, 0.018, v * 0.4, 2600.0, 1.2, Pass::Band, 0.0); self.go(); }
    pub fn tick(&mut self) { if self.ok("tick", 0.03) { self.hiss(0.0, 0.022, 0.34, 1500.0, 2.0, Pass::Band, 0.0); self.tone(520.0, 0.0, 0.05, 0.07, Wave::Tri, 0.0, 0.1); self.go(); } }
    pub fn tap(&mut self) { if self.ok("tap", 0.03) { self.hiss(0.0, 0.03, 0.3, 700.0, 1.4, Pass::Band, 0.0); self.tone(230.0, 0.0, 0.07, 0.16, Wave::Tri, 150.0, 0.1); self.go(); } }
    pub fn scrape(&mut self) { if self.ok("scrape", 0.055) { self.hiss(0.0, 0.05, 0.07 + rnd() * 0.06, 3200.0 + rnd() * 2200.0, 3.0, Pass::Band, 0.0); self.go(); } }
    pub fn clang(&mut self) { if !self.ok("clang", 0.08) { return; } for (k, v, d) in [(1.0, 0.2, 0.9), (2.76, 0.11, 0.6), (5.4, 0.06, 0.32), (8.9, 0.03, 0.18)] { self.tone(392.0 * k, 0.0, d, v, Wave::Sine, 0.0, 0.6); } self.hiss(0.0, 0.03, 0.4, 2400.0, 1.2, Pass::Band, 0.0); self.tone(98.0, 0.0, 0.16, 0.3, Wave::Sine, 60.0, 0.1); self.go(); }
    pub fn level(&mut self) { if !self.ok("level", 0.09) { return; } for (f, t) in [(784.0, 0.0), (1174.7, 0.07), (1568.0, 0.14)] { self.tone(f, t, 0.4, 0.13, Wave::Sine, 0.0, 0.7); } self.go(); }
    pub fn done(&mut self) { if !self.ok("done", 0.0) { return; } for (i, f) in [523.25, 659.25, 783.99, 1046.5].into_iter().enumerate() { let t = i as f32 * 0.06; self.tone(f, t, 1.6, 0.13, Wave::Tri, 0.0, 1.0); self.tone(f * 2.0, t, 0.8, 0.05, Wave::Sine, 0.0, 0.8); } self.go(); }
    pub fn boom(&mut self) { if !self.ok("boom", 0.0) { return; } self.tone(150.0, 0.0, 0.7, 0.75, Wave::Sine, 38.0, 0.2); self.hiss(0.0, 0.14, 0.5, 900.0, 0.6, Pass::Band, 0.0); self.tone(55.0, 0.02, 0.9, 0.5, Wave::Sine, 36.0, 0.1); self.go(); }
    pub fn step(&mut self, i: i32) { if self.ok("step", 0.0) { self.tone(196.0 * 2f32.powf(-i as f32 / 12.0), 0.0, 0.12, 0.12, Wave::Square, 0.0, 0.1); self.go(); } }
    pub fn pop(&mut self) { if !self.ok("pop", 0.04) { return; } self.hiss(0.0, 0.5, 0.3, 600.0, 0.4, Pass::Low, 200.0); for _ in 0..7 { self.hiss(0.12 + rnd() * 0.5, 0.03, 0.1, 4000.0 + rnd() * 3000.0, 2.0, Pass::Band, 0.0); } self.go(); }
    pub fn chain(&mut self) { if !self.ok("chain", 0.1) { return; } for i in 0..4 { self.hiss(i as f32 * 0.035, 0.03, 0.13, 4200.0 + rnd() * 2500.0, 6.0, Pass::Band, 0.0); } self.tone(170.0, 0.02, 0.09, 0.12, Wave::Tri, 110.0, 0.1); self.go(); }
    pub fn whoosh(&mut self) { if self.ok("whoosh", 0.2) { self.hiss(0.0, 0.9, 0.5, 300.0, 0.7, Pass::Band, 1700.0); self.go(); } }
    pub fn ring(&mut self, n: usize) { if !self.ok("ring", 0.05) { return; } let f = 523.25 * 2f32.powf([0.0, 2.0, 4.0, 7.0, 9.0][n % 5] / 12.0 + (n / 5 % 2) as f32); self.tone(f, 0.0, 0.7, 0.2, Wave::Tri, 0.0, 0.8); self.tone(f * 1.5, 0.07, 0.7, 0.14, Wave::Tri, 0.0, 0.8); self.tone(f * 3.0, 0.07, 0.3, 0.05, Wave::Sine, 0.0, 0.5); self.go(); }
    // ветер в ушах: громче и выше с набором скорости
    pub fn wind(&mut self, k: f32) { let k = if self.on { k } else { 0.0 }; if k == self.wind || ((k - self.wind).abs() < 0.015 && k > 0.0) { return; } self.wind = k; let _ = self.tx.send(Cmd::Wind(k)); }
}
// гулкое эхо из четырёх задержек, как в большом зале
struct Hall { b: [Vec<f32>; 4], i: [usize; 4], lp: [f32; 4] }
impl Hall { fn new() -> Hall { Hall { b: [1687, 2311, 2903, 3571].map(|n| vec![0.0; n]), i: [0; 4], lp: [0.0; 4] } }
    fn go(&mut self, x: f32) -> [f32; 2] { let r: [f32; 4] = std::array::from_fn(|k| self.b[k][self.i[k]]); let s = r.iter().sum::<f32>() * 0.5; for k in 0..4 { let v = (r[k] - s) * -0.86 + x * 0.35; self.lp[k] += (v - self.lp[k]) * 0.62; self.b[k][self.i[k]] = self.lp[k]; self.i[k] = (self.i[k] + 1) % self.b[k].len(); } [r[0] + r[2], r[1] + r[3]] } }
struct Mix { v: Vec<Voice>, hall: Hall, seed: u32, wind: [f32; 2], ws: [f32; 4], quiet: u32, gain: f32 }
fn band(s: &mut [f32; 4], x: f32, f: f32, q: f32, ty: Pass) -> f32 { let w = 2.0 * std::f32::consts::PI * (f / SR).min(0.45); let (sn, cs) = w.sin_cos(); let al = sn / (2.0 * q); let a0 = 1.0 + al; let (b0, b1, b2) = if ty == Pass::Band { (al, 0.0, -al) } else { ((1.0 - cs) / 2.0, 1.0 - cs, (1.0 - cs) / 2.0) }; let y = (b0 * x + b1 * s[0] + b2 * s[1] + 2.0 * cs * s[2] - (1.0 - al) * s[3]) / a0; *s = [x, s[0], y, s[2]]; y }
impl Mix {
    fn new() -> Mix { Mix { v: vec![], hall: Hall::new(), seed: 7, wind: [0.0; 2], ws: [0.0; 4], quiet: 0, gain: 1.0 } }
    fn fill(&mut self, out: &mut [f32]) {
        for o in out.chunks_mut(2) {
            let (mut dry, mut wet) = (0.0, 0.0); let dt = 1.0 / SR; self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223); let n = (self.seed >> 8) as f32 / 8388608.0 - 1.0; let mut j = 0u32;
            for v in &mut self.v { j += 1; v.t += dt; if v.t < 0.0 { continue; } let x = v.t / v.d; let f = if v.to > 0.0 { v.f * (v.to / v.f).powf(x) } else { v.f }; match &mut v.k {
                Kind::Tone { w, ph, a, wet: k } => { *ph = (*ph + f * dt).fract(); let s = match w { Wave::Sine => (*ph * std::f32::consts::TAU).sin(), Wave::Tri => 1.0 - 4.0 * ((*ph + 0.25).fract() - 0.5).abs(), Wave::Square => if *ph < 0.5 { 1.0 } else { -1.0 } }; let e = if v.t < *a { v.v * v.t / *a } else { v.v * (0.0004 / v.v).powf((v.t - *a) / (v.d - *a)) }; dry += s * e; wet += s * e * *k; }
                Kind::Hiss { q, ty, s } => { let n = if j & 1 > 0 { n } else { -n }; dry += band(s, n, f, *q, *ty) * v.v * (0.0005 / v.v).powf(x); } } }
            self.v.retain(|v| v.t < v.d); let k = 1.0 / (0.15 * SR); self.wind[1] += (self.wind[0] - self.wind[1]) * k; if self.wind[1] > 0.0005 { dry += band(&mut self.ws, n, 240.0 + self.wind[1] * 820.0, 0.5, Pass::Band) * self.wind[1] * 0.19; }
            let h = self.hall.go(wet); let peak = (dry.abs() + h[0].abs() * 0.32) * 0.42; let want = if peak > 0.16 { (0.16 / peak).powf(0.9) } else { 1.0 }; self.gain += (want - self.gain) * if want < self.gain { 0.006 } else { 0.00008 }; for i in 0..2 { o[i] = clamp((dry + h[i] * 0.32) * 0.42 * self.gain * 1.25, -0.98, 0.98); }
            if self.v.is_empty() && self.wind[1] < 0.0005 && h[0].abs() + h[1].abs() < 0.0002 { self.quiet += 1; } else { self.quiet = 0; }
        }
    }
}
fn run(rx: Receiver<Cmd>) { crate::os::thread(); let mut m = Mix::new(); while let Ok(c) = rx.recv() { take(&mut m, c); if m.v.is_empty() && m.wind[0] == 0.0 { continue; } m.quiet = 0; if stream(&mut m, &rx).is_err() { m.v.clear(); while rx.recv_timeout(Duration::from_secs(2)).is_ok() {} } } }
fn take(m: &mut Mix, c: Cmd) { match c { Cmd::Play(v) => if m.v.len() < 64 { m.v.extend(v) }, Cmd::Wind(k) => m.wind[0] = k } }
#[cfg(windows)] fn stream(m: &mut Mix, rx: &Receiver<Cmd>) -> windows::core::Result<()> { unsafe {
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?; let c: IAudioClient = e.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?; let f = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: SR as u32, nAvgBytesPerSec: SR as u32 * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
    c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 300000, 0, &f, None)?; let ev = CreateEventW(None, false, false, None)?; let r = (|| { c.SetEventHandle(ev)?; let size = c.GetBufferSize()?; let r: IAudioRenderClient = c.GetService()?; c.Start()?;
        loop { WaitForSingleObject(ev, 200); while let Ok(x) = rx.try_recv() { take(m, x); } let n = size - c.GetCurrentPadding()?; if n > 0 { let p = r.GetBuffer(n)? as *mut f32; m.fill(std::slice::from_raw_parts_mut(p, n as usize * 2)); r.ReleaseBuffer(n, 0)?; } if m.quiet > SR as u32 { c.Stop()?; return Ok(()); } } })(); let _ = CloseHandle(ev); r
} }
// Mac: очередь из трёх кусков. Система отдаёт пустой кусок, мы его заполняем и возвращаем
#[cfg(not(windows))] mod queue {
    use std::{ffi::c_void, sync::mpsc::Sender}; type P = *mut c_void;
    #[repr(C)] pub struct Form { pub rate: f64, pub id: u32, pub flags: u32, pub packet: u32, pub frames: u32, pub frame: u32, pub ch: u32, pub bits: u32, pub z: u32 }
    #[repr(C)] pub struct Buf { pub cap: u32, pub data: P, pub len: u32, user: P, pcap: u32, pd: P, pn: u32 }
    #[link(name = "AudioToolbox", kind = "framework")] unsafe extern "C" { pub fn AudioQueueNewOutput(f: *const Form, cb: extern "C" fn(P, P, *mut Buf), user: P, rl: P, mode: P, flags: u32, q: *mut P) -> i32; pub fn AudioQueueAllocateBuffer(q: P, n: u32, b: *mut *mut Buf) -> i32; pub fn AudioQueueEnqueueBuffer(q: P, b: *mut Buf, n: u32, d: *const c_void) -> i32; pub fn AudioQueueStart(q: P, t: *const c_void) -> i32; pub fn AudioQueueStop(q: P, now: u8) -> i32; pub fn AudioQueueDispose(q: P, now: u8) -> i32; }
    pub extern "C" fn free(u: P, _: P, b: *mut Buf) { let _ = unsafe { &*(u as *const Sender<usize>) }.send(b as usize); }
}
#[cfg(not(windows))] fn stream(m: &mut Mix, rx: &Receiver<Cmd>) -> Result<(), i32> { use queue::*; unsafe {
    let ok = |r: i32| if r == 0 { Ok(()) } else { Err(r) }; let (tx, back) = channel::<usize>(); let tx = Box::new(tx); let mut q = std::ptr::null_mut(); let n = SR as u32 / 50; ok(AudioQueueNewOutput(&Form { rate: SR as f64, id: 0x6c70636d, flags: 9, packet: 8, frames: 1, frame: 8, ch: 2, bits: 32, z: 0 }, free, &*tx as *const _ as _, std::ptr::null_mut(), std::ptr::null_mut(), 0, &mut q))?;
    let r = (|| { let put = |m: &mut Mix, b: *mut Buf| { while let Ok(x) = rx.try_recv() { take(m, x); } m.fill(std::slice::from_raw_parts_mut((*b).data as *mut f32, n as usize * 2)); (*b).len = n * 8; ok(AudioQueueEnqueueBuffer(q, b, 0, std::ptr::null())) }; for _ in 0..3 { let mut b = std::ptr::null_mut(); ok(AudioQueueAllocateBuffer(q, n * 8, &mut b))?; put(m, b)?; } ok(AudioQueueStart(q, std::ptr::null()))?; loop { let b = back.recv_timeout(Duration::from_secs(1)).map_err(|_| -1)?; if m.quiet > SR as u32 { return Ok(()); } put(m, b as *mut Buf)?; } })(); AudioQueueStop(q, 1); AudioQueueDispose(q, 1); r
} }
#[cfg(test)] mod t { use super::*;
    // каждый звук слышен, не хрипит и заканчивается
    #[test] fn sounds_are_sane() { for k in 0..14 { let (tx, rx) = channel(); let mut s = Sound { on: true, tx, last: vec![], k: 1.0, buf: vec![], wind: 0.0 }; match k { 0 => s.tick(), 1 => s.tap(), 2 => s.scrape(), 3 => s.clang(), 4 => s.level(), 5 => s.done(), 6 => s.boom(), 7 => s.step(2), 8 => s.pop(), 9 => s.chain(), 10 => s.whoosh(), 11 => s.ring(3), 12 => s.note(7, 0.2, 0.0), _ => s.wind(1.0) } let mut m = Mix::new(); while let Ok(c) = rx.try_recv() { take(&mut m, c); } let mut b = vec![0f32; 48000 * 2 * 6]; m.fill(&mut b); let pk = b.iter().fold(0f32, |a, v| a.max(v.abs())); assert!(pk > 0.012 && pk < 0.98 && b.iter().all(|v| v.is_finite()), "звук {k}: {pk}"); if k < 13 { assert!(m.v.is_empty() && m.quiet > 0, "звук {k} не кончился"); } eprintln!("{k} {pk:.3}"); } }
}
