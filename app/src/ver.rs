// Версия лаунчера и адрес сборки в его хвосте. Общее у лаунчера и панели (../panel).
pub const VER: u32 = 6;
// адрес сборки дописан в хвост самого лаунчера: кентам достаточно запустить файл, вводить ничего не надо
const TAIL: &[u8] = b"\n@promiscuity-source:";
pub fn split_tail(b: &[u8]) -> (usize, String) { let from = b.len().saturating_sub(700); match b[from..].windows(TAIL.len()).rposition(|w| w == TAIL) { Some(i) => (from + i, String::from_utf8_lossy(&b[from + i + TAIL.len()..]).trim().to_string()), None => (b.len(), String::new()) } }
pub fn with_tail(b: &[u8], src: &str) -> Vec<u8> { let mut o = b[..split_tail(b).0].to_vec(); if !src.is_empty() { o.extend_from_slice(TAIL); o.extend_from_slice(src.as_bytes()); } o }
// номер версии лежит в программе открытым текстом: по нему панель видит, что за лаунчер лежит рядом с ней
const SAY: &[u8; 25] = b"@promiscuity-version:0000";
pub static BUILT: [u8; 25] = { let mut b = *SAY; let (mut i, mut v) = (24, VER); while i > 20 { b[i] = b'0' + (v % 10) as u8; v /= 10; i -= 1; } b };
pub fn of(b: &[u8]) -> Option<u32> { let k = &SAY[..21]; let i = b.windows(21).position(|w| w[0] == b'@' && w == k)?; std::str::from_utf8(b.get(i + 21..i + 25)?).ok()?.parse().ok() }
#[cfg(test)] mod t { use super::*; #[test] fn version_is_readable() { let mut f = vec![7u8; 90]; f.extend(BUILT); f.push(3); assert_eq!(of(&f), Some(VER)); assert_eq!(of(b"nothing"), None); } }
