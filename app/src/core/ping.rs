// Кто сейчас на сервере: тот же вопрос, что задаёт игра в списке серверов.
use super::util::*;
use serde_json::Value;
use std::{io::{Read, Write}, net::{TcpStream, ToSocketAddrs}, time::{Duration, Instant}};
#[derive(Clone, Default, Debug)] pub struct Status { pub on: usize, pub max: usize, pub names: Vec<String>, pub ms: u32 }
fn var(mut n: u32, o: &mut Vec<u8>) { loop { let b = (n & 127) as u8; n >>= 7; if n == 0 { o.push(b); break; } o.push(b | 128); } }
fn rvar(r: &mut impl Read) -> Option<u32> { let (mut v, mut s) = (0u32, 0); loop { let mut b = [0]; r.read_exact(&mut b).ok()?; v |= ((b[0] & 127) as u32) << s; if b[0] & 128 == 0 { return Some(v); } s += 7; if s > 28 { return None; } } }
// одна строка от dig: «0 5 25565 mc.example.ru.»
pub fn srv_line(s: &str) -> Option<(String, u16)> { let l: Vec<&str> = s.lines().find(|l| l.split(' ').count() == 4)?.split(' ').collect(); let h = l[3].trim_end_matches('.'); if h.is_empty() { return None; } Some((h.into(), l[2].parse().ok()?)) }
pub fn ping(addr: &str) -> Option<Status> {
    let a = addr.trim(); if a.is_empty() { return None; } let (h, p) = match a.rsplit_once(':') { Some((h, p)) => (h.to_string(), p.parse().ok()?), None => crate::os::srv(a).unwrap_or((a.into(), 25565)) }; let t = Instant::now(); let mut s = (h.as_str(), p).to_socket_addrs().ok()?.find_map(|a| TcpStream::connect_timeout(&a, Duration::from_secs(4)).ok())?; let _ = s.set_read_timeout(Some(Duration::from_secs(5))); let _ = s.set_write_timeout(Some(Duration::from_secs(5))); let _ = s.set_nodelay(true);
    let mut b = vec![0]; var(767, &mut b); var(h.len() as u32, &mut b); b.extend(h.as_bytes()); b.extend(p.to_be_bytes()); b.push(1); let mut o = vec![]; var(b.len() as u32, &mut o); o.extend(b); o.extend([1, 0]); s.write_all(&o).ok()?; rvar(&mut s)?; if rvar(&mut s)? != 0 { return None; } let n = rvar(&mut s)?; if n > 4 << 20 { return None; } let ms = t.elapsed().as_millis() as u32; let mut b = vec![0; n as usize]; s.read_exact(&mut b).ok()?; let v: Value = serde_json::from_slice(&b).ok()?; let p = &v["players"];
    Some(Status { on: nu(p, "online") as usize, max: nu(p, "max") as usize, names: arr(p, "sample").iter().map(|x| super::content::clean(st(x, "name"))).filter(|n| super::account::nick_ok(n)).collect(), ms })
}
// адреса сервера нет или он молчит об именах: кто в игре, знает и сайт с картой (squaremap)
pub fn map(url: &str) -> Option<Status> { let t = Instant::now(); let b = get(&format!("{}/tiles/players.json", url.split(['?', '#']).next()?.trim_end_matches('/'))).ok()?; read(&b, t.elapsed().as_millis() as u32) }
fn read(b: &[u8], ms: u32) -> Option<Status> { let v: Value = serde_json::from_slice(b).ok()?; let l = v["players"].as_array()?; Some(Status { on: l.len(), max: nu(&v, "max") as usize, names: l.iter().map(|x| super::content::clean(st(x, "name"))).filter(|n| super::account::nick_ok(n)).collect(), ms }) }
pub fn who(server: &str, site: &str) -> Option<Status> { let a = ping(server); if site.is_empty() || a.as_ref().is_some_and(|a| a.on == 0 || !a.names.is_empty()) { return a; } let b = map(site); match (a, b) { (Some(mut a), Some(b)) => { a.names = b.names; Some(a) } (a, b) => a.or(b) } }
#[cfg(test)] mod t { #[test] fn map_site_answer() { let r = super::read(br#"{"max":20,"players":[{"name":"Kent_1","uuid":"0","world":"minecraft_overworld","x":1},{"name":"<b>"}]}"#, 5).unwrap(); assert_eq!((r.on, r.max, r.names), (2, 20, vec!["Kent_1".to_string()])); assert!(super::read(b"<html>", 0).is_none() && super::read(b"{}", 0).is_none()); }
    #[test] fn dig_answer() { use super::srv_line as s; assert_eq!(s(";; warn\n0 5 25565 mc.example.ru.\n"), Some(("mc.example.ru".into(), 25565))); assert_eq!(s(""), None); assert_eq!(s("0 5 x mc.a.\n"), None); assert_eq!(s("0 0 0 .\n"), None); } }
