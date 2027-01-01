// То же, что plat_win.rs, без Windows: сеть через libcurl, которая есть на каждом Mac, хеши из библиотек.
// libcurl подключаем на ходу. На Windows (проверка) берём ту, что лежит у Git.
use super::*;
use std::{ffi::{c_char, c_int, c_long, c_void, CString}, sync::Mutex, time::Duration};
type P = *mut c_void; type Io = unsafe extern "C" fn(*mut u8, usize, usize, P) -> usize;
macro_rules! curl { ($($n:ident: $t:ty;)*) => { struct Curl { $($n: $t,)* } fn load(f: &dyn Fn(&str) -> P) -> Option<Curl> { unsafe { Some(Curl { $($n: { let p = f(concat!("curl_", stringify!($n))); if p.is_null() { return None; } std::mem::transmute::<P, $t>(p) },)* }) } } } }
curl! {
    global_init: unsafe extern "C" fn(c_long) -> c_int; easy_init: unsafe extern "C" fn() -> P; easy_setopt: unsafe extern "C" fn(P, c_int, ...) -> c_int; easy_getinfo: unsafe extern "C" fn(P, c_int, ...) -> c_int; easy_cleanup: unsafe extern "C" fn(P);
    slist_append: unsafe extern "C" fn(P, *const c_char) -> P; slist_free_all: unsafe extern "C" fn(P); multi_init: unsafe extern "C" fn() -> P; multi_add_handle: unsafe extern "C" fn(P, P) -> c_int; multi_remove_handle: unsafe extern "C" fn(P, P) -> c_int; multi_perform: unsafe extern "C" fn(P, *mut c_int) -> c_int; multi_wait: unsafe extern "C" fn(P, P, u32, c_int, *mut c_int) -> c_int; multi_info_read: unsafe extern "C" fn(P, *mut c_int) -> *const Note;
}
#[repr(C)] struct Note { msg: c_int, easy: P, res: c_int }
fn curl() -> Option<&'static Curl> { static C: OnceLock<Option<Curl>> = OnceLock::new(); C.get_or_init(|| { let c = load(&crate::os::library("/usr/lib/libcurl.4.dylib")?)?; unsafe { (c.global_init)(3); } Some(c) }).as_ref() }
// соединения живут в этих ручках, поэтому их не выбрасываем, а отдаём следующему
static POOL: Mutex<Vec<usize>> = Mutex::new(vec![]);
struct Job { c: &'static Curl, m: P, e: P, list: P, got: Box<Vec<u8>>, at: usize, done: Option<c_int> }
impl Drop for Job { fn drop(&mut self) { unsafe { (self.c.multi_remove_handle)(self.m, self.e); (self.c.easy_cleanup)(self.e); (self.c.slist_free_all)(self.list); } let mut p = POOL.lock().unwrap(); p.push(self.m as usize); } }
unsafe extern "C" fn take(p: *mut u8, a: usize, b: usize, u: P) -> usize { unsafe { (*(u as *mut Vec<u8>)).extend_from_slice(std::slice::from_raw_parts(p, a * b)); } a * b }
pub struct Http { pub code: u32, pub len: u64, j: Job }
fn off() -> String { "Нет связи с сервером".into() }
fn cstr(s: &str) -> Res<CString> { CString::new(s).map_err(|_| "Непонятный адрес".into()) }
fn door(m: &str, url: &str, head: &[(&str, &str)], idle: c_long) -> Res<Job> { unsafe {
    let tls = url.starts_with("https://"); if !tls && !url.starts_with("http://") { return Err(format!("Непонятный адрес: {url}")); } let c = curl().ok_or("Не нашёл в системе libcurl")?; let m0 = POOL.lock().unwrap().pop().map_or_else(|| (c.multi_init)(), |m| m as P); let e = (c.easy_init)(); if m0.is_null() || e.is_null() { return Err(off()); }
    let mut j = Job { c, m: m0, e, list: std::ptr::null_mut(), got: Box::default(), at: 0, done: None }; let set = c.easy_setopt; let n = |o: c_int, v: c_long| { set(e, o, v); }; let s = |o: c_int, v: &str| -> Res<()> { let v = cstr(v)?; set(e, o, v.as_ptr()); Ok(()) }; s(10002, url)?; s(10018, "kent-launcher/1.0")?;
    for (k, v) in head.iter().copied().chain([("Expect", "")]) { let l = cstr(&if v.is_empty() { format!("{k}:") } else { format!("{k}: {v}") })?; j.list = (c.slist_append)(j.list, l.as_ptr()); } set(e, 10023, j.list); set(e, 20011, take as Io); set(e, 10001, &mut *j.got as *mut Vec<u8> as P);
    n(99, 1); n(52, 1); n(68, 10); n(181, 3); n(182, if tls { 2 } else { 3 }); n(156, 8000); n(19, 1); n(20, idle); n(98, 128 << 10); if m == "HEAD" { n(44, 1); } else if m != "GET" { s(10036, m)?; } s(10177, "localhost,127.0.0.1")?; if let Some(p) = crate::os::proxy() { s(10004, &p)?; } if let Some(p) = crate::os::certs() { s(10065, &p)?; } Ok(j)
} }
impl Job {
    // один шаг: подождать сеть и забрать, что пришло
    fn turn(&mut self) -> Res<()> { unsafe { let mut run = 0; if (self.c.multi_perform)(self.m, &mut run) != 0 { return Err(off()); } let mut left = 0; loop { let n = (self.c.multi_info_read)(self.m, &mut left); if n.is_null() { break; } if (*n).msg == 1 { self.done = Some((*n).res); } } if self.done.is_none() && self.got.is_empty() { let mut k = 0; (self.c.multi_wait)(self.m, std::ptr::null_mut(), 0, 200, &mut k); if k == 0 { std::thread::sleep(Duration::from_millis(2)); } } Ok(()) } }
    fn answer(mut self) -> Res<Http> { unsafe { if (self.c.multi_add_handle)(self.m, self.e) != 0 { return Err(off()); } while self.done.is_none() && self.got.is_empty() { self.turn()?; } if self.done.is_some_and(|r| r != 0) { return Err(off()); } let (mut code, mut len): (c_long, i64) = (0, 0); (self.c.easy_getinfo)(self.e, 0x200002, &mut code as *mut c_long); (self.c.easy_getinfo)(self.e, 0x60000f, &mut len as *mut i64); Ok(Http { code: code as u32, len: len.max(0) as u64, j: self }) } }
}
pub fn http(m: &str, url: &str, head: &[(&str, &str)], body: &[u8]) -> Res<Http> { let j = door(m, url, head, 25)?; if !body.is_empty() || matches!(m, "POST" | "PUT" | "PATCH") { unsafe { (j.c.easy_setopt)(j.e, 30120, body.len() as i64); (j.c.easy_setopt)(j.e, 10165, body.as_ptr()); if m != "POST" { let m = cstr(m)?; (j.c.easy_setopt)(j.e, 10036, m.as_ptr()); } } } j.answer() }
impl Read for Http { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { let j = &mut self.j; while j.at >= j.got.len() { j.got.clear(); j.at = 0; match j.done { Some(0) => return Ok(0), Some(_) => return Err(std::io::Error::other("связь оборвалась")), None => j.turn().map_err(std::io::Error::other)? } } let n = b.len().min(j.got.len() - j.at); b[..n].copy_from_slice(&j.got[j.at..j.at + n]); j.at += n; Ok(n) } }
// отдать файл кусками: видно, сколько ушло, и можно остановиться
struct Up<'a> { f: fs::File, stop: &'a std::sync::atomic::AtomicBool, step: &'a dyn Fn(i64), sent: i64 }
unsafe extern "C" fn give(p: *mut u8, a: usize, b: usize, u: P) -> usize { unsafe { let u = &mut *(u as *mut Up); if u.stop.load(Relaxed) { return 0x10000000; } match u.f.read(std::slice::from_raw_parts_mut(p, a * b)) { Ok(n) => { u.sent += n as i64; (u.step)(n as i64); n } Err(_) => 0x10000000 } } }
unsafe extern "C" fn back(u: P, off: i64, _: c_int) -> c_int { unsafe { let u = &mut *(u as *mut Up); (u.step)(off - u.sent); u.sent = off; u.f.seek(SeekFrom::Start(off as u64)).is_err() as c_int } }
pub fn put_file(url: &str, head: &[(&str, &str)], from: &Path, size: u64, stop: &std::sync::atomic::AtomicBool, step: &dyn Fn(i64)) -> Res<(u32, Value)> {
    let f = fs::File::open(from).map_err(io)?; if f.metadata().map_err(io)?.len() != size { return Err("Файл поменялся, пока выкладывал. Закрой игру и CurseForge".into()); } let mut u = Up { f, stop, step, sent: 0 }; let j = door("POST", url, head, 180)?;
    unsafe { let (s, p) = (j.c.easy_setopt, &mut u as *mut Up as P); s(j.e, 47, 1 as c_long); s(j.e, 30120, size as i64); s(j.e, 20012, give as Io); s(j.e, 10009, p); s(j.e, 20167, back as unsafe extern "C" fn(P, i64, c_int) -> c_int); s(j.e, 10168, p); }
    let r = j.answer().map_err(|e| if stop.load(Relaxed) { "Остановлено".to_string() } else if u.sent > 0 { "Связь оборвалась".into() } else { e })?; let k = r.code; let b = r.bytes()?; Ok((k, serde_json::from_slice(&b).unwrap_or(Value::Null)))
}
// ---------- хеши ----------
use sha2::Digest;
pub enum Hash { Md5(md5::Md5), S1(sha1::Sha1), S256(sha2::Sha256), S512(sha2::Sha512) }
impl Hash { pub fn new(k: u32) -> Hash { match k { 256 => Hash::S256(Default::default()), 512 => Hash::S512(Default::default()), 5 => Hash::Md5(Default::default()), _ => Hash::S1(Default::default()) } }
    pub fn add(&mut self, b: &[u8]) { match self { Hash::Md5(h) => h.update(b), Hash::S1(h) => h.update(b), Hash::S256(h) => h.update(b), Hash::S512(h) => h.update(b) } }
    fn all(self) -> Vec<u8> { match self { Hash::Md5(h) => h.finalize().to_vec(), Hash::S1(h) => h.finalize().to_vec(), Hash::S256(h) => h.finalize().to_vec(), Hash::S512(h) => h.finalize().to_vec() } }
    pub fn raw(self, n: usize) -> Vec<u8> { let mut v = self.all(); v.truncate(n); v } pub fn end(self) -> String { self.all().iter().map(|b| format!("{b:02x}")).collect() } }
