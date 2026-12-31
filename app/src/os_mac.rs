// Мелочи macOS, которые нужны и окну, и программе. Снаружи то же, что os.rs у Windows.
use std::{ffi::{c_char, c_void, CStr, CString}, fs, io::Write, path::{Path, PathBuf}, process::{Command, Stdio}, sync::OnceLock};
#[derive(Default, Clone, Copy)] pub struct Hw(pub isize);
type P = *mut c_void;
#[repr(C)] #[derive(Default, Clone, Copy)] struct Rect { x: f64, y: f64, w: f64, h: f64 }
#[link(name = "CoreFoundation", kind = "framework")] unsafe extern "C" { fn CFArrayGetCount(a: P) -> isize; fn CFArrayGetValueAtIndex(a: P, i: isize) -> P; fn CFDictionaryGetValue(d: P, k: P) -> P; fn CFNumberGetValue(n: P, t: isize, o: P) -> u8; fn CFStringGetCString(s: P, b: *mut c_char, n: isize, e: u32) -> u8; fn CFRelease(p: P); }
#[link(name = "CoreGraphics", kind = "framework")] unsafe extern "C" { fn CGWindowListCopyWindowInfo(o: u32, w: u32) -> P; fn CGRectMakeWithDictionaryRepresentation(d: P, r: *mut Rect) -> bool; static kCGWindowOwnerPID: P; static kCGWindowBounds: P; }
#[link(name = "IOKit", kind = "framework")] unsafe extern "C" { fn IOPSCopyPowerSourcesInfo() -> P; fn IOPSGetProvidingPowerSourceType(p: P) -> P; }
#[link(name = "AppKit", kind = "framework")] unsafe extern "C" {}
#[link(name = "objc")] unsafe extern "C" { fn objc_getClass(n: *const c_char) -> P; fn sel_registerName(n: *const c_char) -> P; fn objc_msgSend(); fn objc_autoreleasePoolPush() -> P; fn objc_autoreleasePoolPop(p: P); }
// сообщения системе: без ответа и с ответом
unsafe fn say(o: P, s: &CStr) -> P { unsafe { std::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(P, P) -> P>(objc_msgSend)(o, sel_registerName(s.as_ptr())) } }
unsafe fn say1(o: P, s: &CStr, a: P) -> P { unsafe { std::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(P, P, P) -> P>(objc_msgSend)(o, sel_registerName(s.as_ptr()), a) } }
unsafe fn class(n: &CStr) -> P { unsafe { objc_getClass(n.as_ptr()) } }
fn user() -> PathBuf { PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())) }
// вывод чужой команды. Из Finder программа стартует без языка, и кириллица без этого ломается
fn run(c: &str, a: &[&str]) -> Option<String> { let o = Command::new(c).args(a).env("LANG", "en_US.UTF-8").env("LC_ALL", "en_US.UTF-8").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?; o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned()) }
fn script(l: &[&str]) -> Option<String> { let a: Vec<&str> = l.iter().flat_map(|s| ["-e", *s]).collect(); run("/usr/bin/osascript", &a) }
pub fn dpi() -> u32 { 96 }
// второй запуск той же программы: замок держит файл, пока мы живы
pub fn single(name: &str) -> bool { let Ok(f) = fs::OpenOptions::new().create(true).truncate(false).write(true).open(std::env::temp_dir().join(format!("{name}.lock"))) else { return true }; use std::os::fd::AsRawFd; let ok = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0; if ok { std::mem::forget(f); } ok }
// ---------- буфер обмена ----------
pub enum Clip { None, Text(String), Files(Vec<PathBuf>), Dib(Vec<u8>) }
pub fn paste(_: Hw, pic: bool) -> Clip {
    if !pic { return run("/usr/bin/pbpaste", &[]).filter(|s| !s.is_empty()).map_or(Clip::None, Clip::Text); }
    if let Some(s) = script(&["if (clipboard info for «class furl») is {} then error", "POSIX path of (the clipboard as «class furl»)"]) { let p = PathBuf::from(s.trim_end_matches('\n')); if p.is_file() { return Clip::Files(vec![p]); } }
    let p = std::env::temp_dir().join("promiscuity-paste.png"); let _ = fs::remove_file(&p); let o = format!("set f to open for access POSIX file \"{}\" with write permission", p.display()); let ok = script(&["set d to the clipboard as «class PNGf»", &o, "write d to f", "close access f"]).is_some(); if ok && p.is_file() { Clip::Files(vec![p]) } else { Clip::None }
}
pub fn copy(_: Hw, s: &str) { if let Ok(mut c) = Command::new("/usr/bin/pbcopy").env("LANG", "en_US.UTF-8").env("LC_ALL", "en_US.UTF-8").stdin(Stdio::piped()).spawn() { if let Some(mut i) = c.stdin.take() { let _ = i.write_all(s.as_bytes()); } let _ = c.wait(); } }
#[derive(Clone, Copy, PartialEq)] pub enum Ask { Picture, Folder, Java, Mod, Zip }
pub fn choose(_: isize, k: Ask) -> Vec<PathBuf> {
    let q = match k { Ask::Picture => "choose file with prompt \"Картинка на фон\" of type {\"public.image\"}", Ask::Folder | Ask::Java => if k == Ask::Java { "choose folder with prompt \"Где Java\"" } else { "choose folder with prompt \"Выбери папку\"" }, Ask::Mod => "choose file with prompt \"Добавить моды\" of type {\"com.sun.java-archive\", \"public.zip-archive\", \"jar\"} with multiple selections allowed", Ask::Zip => "choose file with prompt \"Добавить\" of type {\"public.zip-archive\", \"zip\"} with multiple selections allowed" };
    script(&["activate", &format!("set l to ({q}) as list"), "set o to \"\"", "repeat with f in l", "set o to o & POSIX path of f & linefeed", "end repeat", "o"]).unwrap_or_default().lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect()
}
// открыть папку или страницу
fn go(a: &[&str]) { if let Ok(mut c) = Command::new("/usr/bin/open").args(a).stdin(Stdio::null()).spawn() { std::thread::spawn(move || { let _ = c.wait(); }); } }
pub fn open(s: &str) { if s.starts_with("https://") || s.starts_with("http://") || s.starts_with('/') { go(&[s]); } }
pub fn reveal(p: &Path) { go(&["-R", &p.to_string_lossy()]); }
pub fn ram() -> f32 { let mut v = 0u64; let mut n = 8usize; unsafe { libc::sysctlbyname(c"hw.memsize".as_ptr(), &mut v as *mut u64 as P, &mut n, std::ptr::null_mut(), 0); } v as f32 / (1u64 << 30) as f32 }
pub fn battery() -> bool { unsafe { let i = IOPSCopyPowerSourcesInfo(); if i.is_null() { return false; } let s = IOPSGetProvidingPowerSourceType(i); let mut b = [0 as c_char; 64]; let on = !s.is_null() && CFStringGetCString(s, b.as_mut_ptr(), 64, 0x08000100) != 0 && CStr::from_ptr(b.as_ptr()).to_bytes() == b"Battery Power"; CFRelease(i); on } }
// год, месяц от нуля, день, час с долями
pub fn now() -> (i32, usize, i32, f32) { unsafe { let t = libc::time(std::ptr::null_mut()); let mut m: libc::tm = std::mem::zeroed(); libc::localtime_r(&t, &mut m); (m.tm_year + 1900, m.tm_mon as usize, m.tm_mday, m.tm_hour as f32 + m.tm_min as f32 / 60.0 + m.tm_sec as f32 / 3600.0) } }
// игра уже показала окно
pub fn has_window(pid: u32) -> bool { unsafe { let l = CGWindowListCopyWindowInfo(1 | 16, 0); if l.is_null() { return false; } let mut ok = false; for i in 0..CFArrayGetCount(l) { let d = CFArrayGetValueAtIndex(l, i); let n = CFDictionaryGetValue(d, kCGWindowOwnerPID); let mut p = 0i32; if n.is_null() || CFNumberGetValue(n, 3, &mut p as *mut i32 as P) == 0 || p as u32 != pid { continue; } let b = CFDictionaryGetValue(d, kCGWindowBounds); let mut r = Rect::default(); if !b.is_null() && CGRectMakeWithDictionaryRepresentation(b, &mut r) && r.w > 200.0 { ok = true; break; } } CFRelease(l); ok } }
fn usage() -> libc::rusage { unsafe { let mut u = std::mem::zeroed(); libc::getrusage(libc::RUSAGE_SELF, &mut u); u } }
pub fn mem() -> f64 { usage().ru_maxrss as f64 / 1048576.0 }
pub fn cpu() -> f64 { let u = usage(); let s = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6; s(u.ru_utime) + s(u.ru_stime) }
pub fn console() {} pub fn thread() {}
pub fn roam() -> PathBuf { user().join("Library/Application Support") }
pub fn home() -> PathBuf { roam().join("promiscuity") }
// цвета как на Windows: без этого на экранах Mac с широкой палитрой всё кислотное
pub fn tune(w: &winit::window::Window) { use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle}; let Ok(h) = w.window_handle() else { return }; if let RawWindowHandle::AppKit(h) = h.as_raw() { unsafe { let n = say(h.ns_view.as_ptr(), c"window"); let c = say(class(c"NSColorSpace"), c"sRGBColorSpace"); if !n.is_null() && !c.is_null() { say1(n, c"setColorSpace:", c); } } } }
pub fn bye() -> ! { let _ = std::io::stdout().flush(); std::process::exit(0) }
// ---------- вход ----------
// связки ключей тут нет: у программы без подписи Apple она спрашивала бы пароль после каждого обновления. Файл закрыт для других пользователей
pub fn seal(b: &[u8], _: bool) -> Option<Vec<u8>> { Some(b.to_vec()) }
pub fn random(b: &mut [u8]) { use std::io::Read; fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(b)).expect("нет /dev/urandom"); }
// ---------- сеть ----------
pub fn library(n: &str) -> Option<impl Fn(&str) -> P> { let h = unsafe { libc::dlopen(CString::new(n).ok()?.as_ptr(), libc::RTLD_NOW) } as usize; (h != 0).then_some(move |s: &str| CString::new(s).map_or(std::ptr::null_mut(), |s| unsafe { libc::dlsym(h as P, s.as_ptr()) })) }
// прокси из настроек системы: сам libcurl их не читает
pub fn proxy() -> Option<String> { static S: OnceLock<Option<String>> = OnceLock::new(); S.get_or_init(|| { let t = run("/usr/sbin/scutil", &["--proxy"])?; let g = |k: &str| t.lines().find_map(|l| l.trim().strip_prefix(k)?.strip_prefix(" : ").map(|v| v.trim().to_string())); for (k, s) in [("HTTPS", "http"), ("SOCKS", "socks5h")] { if g(&format!("{k}Enable")).as_deref() == Some("1") { if let (Some(h), Some(p)) = (g(&format!("{k}Proxy")), g(&format!("{k}Port"))) { return Some(format!("{s}://{h}:{p}")); } } } None }).clone() }
pub fn certs() -> Option<String> { None }
// порт сервера из DNS: ответ вида «0 5 25565 mc.example.ru.»
pub fn srv(h: &str) -> Option<(String, u16)> { crate::core::ping::srv_line(&run("/usr/bin/dig", &["+short", "+time=2", "+tries=1", "SRV", &format!("_minecraft._tcp.{h}")])?) }
// ---------- файлы и программы ----------
pub fn trash(p: &Path) -> Result<(), String> { unsafe { let pool = objc_autoreleasePoolPush(); let ok = (|| { let s = CString::new(p.to_string_lossy().as_bytes()).ok()?; let s = say1(class(c"NSString"), c"stringWithUTF8String:", s.as_ptr() as P); if s.is_null() { return None; } let u = say1(class(c"NSURL"), c"fileURLWithPath:", s); let f = std::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(P, P, P, P, P) -> i8>(objc_msgSend); (f(say(class(c"NSFileManager"), c"defaultManager"), sel_registerName(c"trashItemAtURL:resultingItemURL:error:".as_ptr()), u, std::ptr::null_mut(), std::ptr::null_mut()) != 0).then_some(()) })().is_some(); objc_autoreleasePoolPop(pool); if ok { Ok(()) } else { Err("Не вышло убрать: файл занят".into()) } } }
pub fn free(p: &Path) -> Option<u64> { use std::os::unix::ffi::OsStrExt; let mut d = p; while !d.is_dir() { d = d.parent()?; } let c = CString::new(d.as_os_str().as_bytes()).ok()?; unsafe { let mut s: libc::statvfs = std::mem::zeroed(); (libc::statvfs(c.as_ptr(), &mut s) == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64) } }
pub fn quiet(c: &mut Command) -> &mut Command { c }
pub fn stop(pid: u32, force: bool) { if pid > 1 { unsafe { libc::kill(pid as i32, if force { libc::SIGKILL } else { libc::SIGTERM }); } } }
// подождать, пока другой процесс закроется
pub fn wait(pid: u32) { if pid > 1 { for _ in 0..160 { if unsafe { libc::kill(pid as i32, 0) } != 0 { break; } std::thread::sleep(std::time::Duration::from_millis(50)); } } }
