// Сеть, хеши, zip, запись файлов. Что зависит от системы, лежит в plat_win.rs (Windows) и plat_port.rs (Mac).
use miniz_oxide::{deflate::compress_to_vec, inflate::decompress_to_vec_with_limit};
use serde_json::Value;
use std::{collections::HashMap, fs, io::{Read, Seek, SeekFrom, Write}, path::Path, sync::{atomic::{AtomicBool, Ordering::Relaxed}, OnceLock}};
#[cfg_attr(port, path = "plat_port.rs")] #[cfg_attr(not(port), path = "plat_win.rs")] mod plat; pub use plat::*; pub use crate::os::{random, seal};
pub type Res<T> = std::result::Result<T, String>;
pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
pub fn st<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
pub fn nu(v: &Value, k: &str) -> f64 { v[k].as_f64().unwrap_or(0.0) }
pub fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] { v[k].as_array().map(|a| a.as_slice()).unwrap_or(&[]) }
pub fn io(e: std::io::Error) -> String { let k = e.raw_os_error().unwrap_or(0); let (full, busy, deny): (&[i32], &[i32], &[i32]) = if cfg!(windows) { (&[112, 39], &[32, 33], &[5]) } else { (&[28, 69], &[16, 26], &[1, 13]) }; if full.contains(&k) { "Кончилось место на диске".into() } else if busy.contains(&k) { "Файл занят: закрой игру".into() } else if deny.contains(&k) { "Нет доступа к папке".into() } else { format!("Диск: {e}") } }
pub fn json(p: &Path) -> Option<Value> { serde_json::from_slice(&fs::read(p).ok()?).ok() }
// пишем рядом и переименовываем: если выключат свет, файл не останется наполовину
pub fn save(p: &Path, b: &[u8]) -> Res<()> { if let Some(d) = p.parent() { fs::create_dir_all(d).map_err(io)?; } let mut t = p.as_os_str().to_owned(); t.push(".tmp~"); let t = Path::new(&t); fs::write(t, b).map_err(io)?; fs::rename(t, p).map_err(io) }
// то же для входа и ключей: чужой пользователь этого компа файл не откроет
pub fn save_key(p: &Path, b: &[u8]) -> Res<()> { if let Some(d) = p.parent() { fs::create_dir_all(d).map_err(io)?; } let mut t = p.as_os_str().to_owned(); t.push(".tmp~"); let t = Path::new(&t); let _ = fs::remove_file(t); let mut o = fs::OpenOptions::new(); o.write(true).create_new(true); #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; o.mode(0o600); } o.open(t).and_then(|mut f| f.write_all(b)).map_err(io)?; fs::rename(t, p).map_err(io) }

// ---------- сеть ----------
impl Http { pub fn bytes(mut self) -> Res<Vec<u8>> { let mut v = vec![]; Read::by_ref(&mut self).take(200 << 20).read_to_end(&mut v).map_err(|e| e.to_string())?; Ok(v) } }
pub fn local(u: &str) -> bool { !u.starts_with("https://") && !u.starts_with("http://") }
pub fn get(u: &str) -> Res<Vec<u8>> { if local(u) { return fs::read(u).map_err(|_| format!("Не нашёл {u}")); } let mut e = String::new(); for i in 0..3 { if i > 0 { std::thread::sleep(std::time::Duration::from_millis(400 * i)); } match http("GET", u, &[], &[]) { Ok(r) if r.code == 200 => match r.bytes() { Ok(b) => return Ok(b), Err(x) => e = x }, Ok(r) if r.code == 404 => return Err("На сервере нет такого файла".into()), Ok(r) => e = format!("Сервер ответил {}", r.code), Err(x) => e = x } } Err(e) }
pub fn get_json(u: &str) -> Res<Value> { serde_json::from_slice(&get(u)?).map_err(|_| "Сервер прислал что-то не то".into()) }
pub fn ask(m: &str, u: &str, head: &[(&str, &str)], body: &[u8]) -> Res<(u32, Value)> { let r = http(m, u, head, body)?; let c = r.code; let b = r.bytes()?; Ok((c, serde_json::from_slice(&b).unwrap_or(Value::Null))) }
pub fn enc(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
// скачать в файл, на ходу считая хеш. Битое не попадёт на место никогда
pub fn fetch(u: &str, to: &Path, sha: &str, stop: &AtomicBool, step: &dyn Fn(i64)) -> Res<()> {
    let mut last = String::new(); if let Some(d) = to.parent() { fs::create_dir_all(d).map_err(io)?; } let mut t = to.as_os_str().to_owned(); t.push(".part~"); let t = Path::new(&t);
    for i in 0..4 { if stop.load(Relaxed) { return Err("Остановлено".into()); } if i > 0 { std::thread::sleep(std::time::Duration::from_millis(500 * i)); } let mut done = 0i64;
        let r = (|| -> Res<()> { let mut src: Box<dyn Read> = if local(u) { Box::new(fs::File::open(u).map_err(|_| format!("Не нашёл {u}"))?) } else { let r = http("GET", u, &[], &[])?; if r.code != 200 { return Err(format!("Сервер ответил {}", r.code)); } Box::new(r) }; let mut f = fs::File::create(t).map_err(io)?; let mut h = Hash::new(if sha.len() == 64 { 256 } else if sha.len() == 128 { 512 } else { 1 }); let mut b = vec![0u8; 128 << 10];
            loop { if stop.load(Relaxed) { return Err("Остановлено".into()); } let n = src.read(&mut b).map_err(|e| e.to_string())?; if n == 0 { break; } h.add(&b[..n]); f.write_all(&b[..n]).map_err(io)?; done += n as i64; step(n as i64); } drop(f); if !sha.is_empty() && h.end() != sha.to_lowercase() { return Err("Файл пришёл битый".into()); } fs::rename(t, to).map_err(io) })();
        match r { Ok(()) => return Ok(()), Err(e) => { step(-done); last = e; } } } let _ = fs::remove_file(t); Err(last)
}
// ---------- хеши ----------
pub fn sha1(b: &[u8]) -> String { let mut h = Hash::new(1); h.add(b); h.end() }
pub fn sha_file(p: &Path) -> Option<String> { let mut f = fs::File::open(p).ok()?; let mut h = Hash::new(1); let mut b = vec![0u8; 256 << 10]; loop { let n = f.read(&mut b).ok()?; if n == 0 { break; } h.add(&b[..n]); } Some(h.end()) }
// ---------- zip ----------
pub struct Zip<R: Read + Seek> { r: R, pub names: HashMap<String, (u64, u64, u64, u16)> }
pub fn zip(p: &Path) -> Option<Zip<fs::File>> { Zip::open(fs::File::open(p).ok()?) }
impl<R: Read + Seek> Zip<R> {
    pub fn open(mut r: R) -> Option<Zip<R>> {
        let len = r.seek(SeekFrom::End(0)).ok()?; let n = len.min(66000); r.seek(SeekFrom::Start(len - n)).ok()?; let mut t = vec![0; n as usize]; r.read_exact(&mut t).ok()?; let e = (0..t.len().checked_sub(21)?).rev().find(|&i| t[i..i + 4] == *b"PK\x05\x06")?; let u32a = |b: &[u8], i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]); let u16a = |b: &[u8], i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
        let (sz, of) = (u32a(&t, e + 12) as usize, u32a(&t, e + 16) as u64); if sz as u64 > len || of > len { return None; } r.seek(SeekFrom::Start(of)).ok()?; let mut c = vec![0; sz]; r.read_exact(&mut c).ok()?; let mut names = HashMap::new(); let mut i = 0;
        while i + 46 <= c.len() && c[i..i + 4] == *b"PK\x01\x02" { let (m, cs, us, nl, xl, kl, o) = (u16a(&c, i + 10), u32a(&c, i + 20), u32a(&c, i + 24), u16a(&c, i + 28) as usize, u16a(&c, i + 30) as usize, u16a(&c, i + 32) as usize, u32a(&c, i + 42)); if i + 46 + nl > c.len() { break; } names.insert(String::from_utf8_lossy(&c[i + 46..i + 46 + nl]).into_owned(), (o as u64, cs as u64, us as u64, m)); i += 46 + nl + xl + kl; } Some(Zip { r, names })
    }
    pub fn read(&mut self, n: &str) -> Option<Vec<u8>> { let &(o, cs, us, m) = self.names.get(n)?; if us > 512 << 20 { return None; } self.r.seek(SeekFrom::Start(o)).ok()?; let mut h = [0u8; 30]; self.r.read_exact(&mut h).ok()?; let skip = u16::from_le_bytes([h[26], h[27]]) as i64 + u16::from_le_bytes([h[28], h[29]]) as i64; self.r.seek(SeekFrom::Current(skip)).ok()?; let mut b = vec![]; Read::by_ref(&mut self.r).take(cs).read_to_end(&mut b).ok()?; match m { 0 => Some(b), 8 => decompress_to_vec_with_limit(&b, us as usize).ok(), _ => None } }
}
pub fn crc32(d: &[u8]) -> u32 { static T: OnceLock<[u32; 256]> = OnceLock::new(); let t = T.get_or_init(|| std::array::from_fn(|i| (0..8).fold(i as u32, |c, _| if c & 1 > 0 { c >> 1 ^ 0xEDB88320 } else { c >> 1 }))); !d.iter().fold(!0u32, |c, b| c >> 8 ^ t[((c ^ *b as u32) & 255) as usize]) }
pub fn pack_zip(files: &[(String, Vec<u8>)]) -> Vec<u8> { let (mut o, mut cd) = (vec![], vec![]); for (n, b) in files { let z = compress_to_vec(b, 8); let (m, z) = if z.len() < b.len() { (8u16, z) } else { (0, b.clone()) }; let at = o.len() as u32; let mut h = vec![]; h.extend([20u8, 0, 0, 8]); h.extend(m.to_le_bytes()); h.extend([0, 0, 0x21, 0]); h.extend(crc32(b).to_le_bytes()); h.extend((z.len() as u32).to_le_bytes()); h.extend((b.len() as u32).to_le_bytes()); h.extend((n.len() as u16).to_le_bytes()); h.extend([0, 0]); o.extend(b"PK\x03\x04"); o.extend(&h); o.extend(n.as_bytes()); o.extend(&z); cd.extend(b"PK\x01\x02\x14\x00"); cd.extend(&h); cd.extend([0u8; 10]); cd.extend(at.to_le_bytes()); cd.extend(n.as_bytes()); }
    let at = o.len() as u32; o.extend(&cd); o.extend(b"PK\x05\x06\0\0\0\0"); let n = (files.len() as u16).to_le_bytes(); o.extend(n); o.extend(n); o.extend((cd.len() as u32).to_le_bytes()); o.extend(at.to_le_bytes()); o.extend([0, 0]); o }
pub fn epoch() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) }
pub fn walk(root: &Path, f: &mut dyn FnMut(&Path, String)) { fn go(root: &Path, d: &Path, f: &mut dyn FnMut(&Path, String)) { let Ok(r) = fs::read_dir(d) else { return }; for e in r.flatten() { let p = e.path(); let Ok(t) = e.file_type() else { continue }; if t.is_symlink() { continue; } if t.is_dir() { go(root, &p, f); } else if let Ok(q) = p.strip_prefix(root) { f(&p, q.to_string_lossy().replace('\\', "/")); } } } go(root, root, f) }
