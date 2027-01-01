// Сеть (WinHTTP) и хеши (BCrypt) самой Windows, лишних библиотек нет. Для Mac то же самое в plat_port.rs.
use super::*;
use std::ffi::c_void;
use windows::{core::*, Win32::{Networking::WinHttp::*, Security::Cryptography::*}};
struct H(*mut c_void); unsafe impl Send for H {} unsafe impl Sync for H {}
impl Drop for H { fn drop(&mut self) { unsafe { let _ = WinHttpCloseHandle(self.0); } } }
fn session() -> Option<&'static H> { static S: OnceLock<Option<H>> = OnceLock::new(); S.get_or_init(|| unsafe { let h = WinHttpOpen(w!("kent-launcher/1.0"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0); if h.is_null() { return None; } let _ = WinHttpSetTimeouts(h, 8000, 8000, 15000, 25000); let p = WINHTTP_PROTOCOL_FLAG_HTTP2; let _ = WinHttpSetOption(Some(h), WINHTTP_OPTION_ENABLE_HTTP_PROTOCOL, Some(&p.to_ne_bytes())); Some(H(h)) }).as_ref() }
pub struct Http { pub code: u32, pub len: u64, r: H, _c: H }
fn off() -> String { "Нет связи с сервером".into() }
fn door(m: &str, url: &str) -> Res<(H, H)> { unsafe {
    let s = session().ok_or_else(off)?; let (tls, rest) = if let Some(r) = url.strip_prefix("https://") { (true, r) } else if let Some(r) = url.strip_prefix("http://") { (false, r) } else { return Err(format!("Непонятный адрес: {url}")) }; let (host, path) = rest.split_once('/').unwrap_or((rest, "")); let (host, port) = match host.split_once(':') { Some((h, p)) => (h, p.parse().unwrap_or(443)), None => (host, if tls { 443 } else { 80 }) };
    let c = WinHttpConnect(s.0, PCWSTR(wide(host).as_ptr()), port, 0); if c.is_null() { return Err(off()); } let c = H(c); let r = WinHttpOpenRequest(c.0, PCWSTR(wide(m).as_ptr()), PCWSTR(wide(&format!("/{path}")).as_ptr()), None, None, std::ptr::null(), if tls { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }); if r.is_null() { return Err(off()); } Ok((c, H(r)))
} }
pub fn http(m: &str, url: &str, head: &[(&str, &str)], body: &[u8]) -> Res<Http> { unsafe {
    let (c, r) = door(m, url)?; let h: String = head.iter().map(|(k, v)| format!("{k}: {v}\r\n")).collect(); let hw: Vec<u16> = h.encode_utf16().collect(); WinHttpSendRequest(r.0, if hw.is_empty() { None } else { Some(&hw) }, if body.is_empty() { None } else { Some(body.as_ptr() as _) }, body.len() as u32, body.len() as u32, 0).map_err(|_| off())?; answer(c, r)
} }
fn answer(c: H, r: H) -> Res<Http> { unsafe {
    WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(|_| off())?; let q = |k: u32| { let mut v = [0u16; 32]; let mut n = 64u32; WinHttpQueryHeaders(r.0, k, None, Some(v.as_mut_ptr() as _), &mut n, std::ptr::null_mut()).ok()?; String::from_utf16_lossy(&v[..n as usize / 2]).trim().parse::<u64>().ok() }; let code = q(WINHTTP_QUERY_STATUS_CODE).unwrap_or(0) as u32; let len = q(WINHTTP_QUERY_CONTENT_LENGTH).unwrap_or(0); Ok(Http { code, len, r, _c: c })
} }
// отдать файл кусками: видно, сколько ушло, и можно остановиться
pub fn put_file(url: &str, head: &[(&str, &str)], from: &Path, size: u64, stop: &std::sync::atomic::AtomicBool, step: &dyn Fn(i64)) -> Res<(u32, Value)> { unsafe {
    let (c, r) = door("POST", url)?; let _ = WinHttpSetTimeouts(r.0, 8000, 8000, 60000, 180000); let h: String = head.iter().map(|(k, v)| format!("{k}: {v}\r\n")).collect(); let hw: Vec<u16> = h.encode_utf16().collect(); let mut f = fs::File::open(from).map_err(io)?; if f.metadata().map_err(io)?.len() != size { return Err("Файл поменялся, пока выкладывал. Закрой игру и CurseForge".into()); } WinHttpSendRequest(r.0, Some(&hw), None, 0, size as u32, 0).map_err(|_| off())?;
    let mut b = vec![0u8; 256 << 10]; loop { if stop.load(Relaxed) { return Err("Остановлено".into()); } let n = f.read(&mut b).map_err(io)?; if n == 0 { break; } let mut i = 0; while i < n { let mut k = 0; WinHttpWriteData(r.0, Some(b[i..n].as_ptr() as _), (n - i) as u32, &mut k).map_err(|_| "Связь оборвалась".to_string())?; if k == 0 { return Err("Связь оборвалась".into()); } i += k as usize; step(k as i64); } }
    let r = answer(c, r)?; let k = r.code; let b = r.bytes()?; Ok((k, serde_json::from_slice(&b).unwrap_or(Value::Null)))
} }
impl Read for Http { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { let mut n = 0; unsafe { WinHttpReadData(self.r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n).map_err(|_| std::io::Error::other("связь оборвалась"))?; } Ok(n as usize) } }
// ---------- хеши ----------
pub struct Hash(BCRYPT_HASH_HANDLE);
impl Hash { pub fn new(k: u32) -> Hash { let mut h = BCRYPT_HASH_HANDLE::default(); unsafe { let _ = BCryptCreateHash(match k { 256 => BCRYPT_SHA256_ALG_HANDLE, 512 => BCRYPT_SHA512_ALG_HANDLE, 5 => BCRYPT_MD5_ALG_HANDLE, _ => BCRYPT_SHA1_ALG_HANDLE }, &mut h, None, None, 0); } Hash(h) }
    pub fn add(&mut self, b: &[u8]) { unsafe { let _ = BCryptHashData(self.0, b, 0); } }
    pub fn raw(self, n: usize) -> Vec<u8> { let mut o = vec![0u8; n]; unsafe { let _ = BCryptFinishHash(self.0, &mut o, 0); } o }
    pub fn end(self) -> String { let mut n = 0u32.to_ne_bytes(); let mut g = 0; unsafe { let _ = BCryptGetProperty(self.0.into(), BCRYPT_HASH_LENGTH, Some(&mut n), &mut g, 0); } self.raw(u32::from_ne_bytes(n) as usize).iter().map(|b| format!("{b:02x}")).collect() } }
impl Drop for Hash { fn drop(&mut self) { unsafe { let _ = BCryptDestroyHash(self.0); } } }
