// Скины кентов. Какой у кого стоит на сервере, записывает в игре мод promiscuity-skins (dev/mod): ник, номер картинки, форма рук.
// Картинку берём из кэша игры, а если там нет, у textures.minecraft.net по номеру. Ники никуда не уходят.
use crate::{core::util::*, img};
use std::{fs, path::Path, sync::{Arc, Mutex, OnceLock}};
pub const LIST: &str = "promiscuity-skins.txt"; const MOST: usize = 64; type Px = [u8; 4];
pub struct Skin { pub px: Vec<Px>, pub slim: bool, id: String }
static ALL: Mutex<(u32, Vec<(String, Arc<Skin>)>)> = Mutex::new((0, vec![]));

// в общей картинке сверху лежат крылья и 18 обычных скинов игры, ниже скины кентов
pub const WINGS: usize = 0; const OWN: usize = 19;
fn base() -> &'static (Vec<Px>, Vec<Arc<Skin>>) { static B: OnceLock<(Vec<Px>, Vec<Arc<Skin>>)> = OnceLock::new(); B.get_or_init(|| { let i = img::png(include_bytes!("../data/player.png")).unwrap(); let l = (1..OWN).map(|k| Arc::new(Skin { px: i.px[k * 4096..(k + 1) * 4096].to_vec(), slim: k < 10, id: String::new() })).collect(); (i.px, l) }) }
// чей скин неизвестен, получает тот же обычный, что дала бы ему игра: она считает его из ника
fn plain(n: &str) -> usize { let mut h = Hash::new(5); h.add(format!("OfflinePlayer:{n}").as_bytes()); let mut b = h.raw(16); b[6] = b[6] & 15 | 48; b[8] = b[8] & 63 | 128; let k = b.chunks(4).fold(0u32, |k, c| k ^ u32::from_be_bytes([c[0], c[1], c[2], c[3]])); (k as i32).rem_euclid(18) as usize }
// полоска в общей картинке и сам скин
pub fn of(n: &str) -> (usize, Arc<Skin>) { let a = ALL.lock().unwrap(); if let Some(i) = a.1.iter().position(|s| s.0.eq_ignore_ascii_case(n)) { return (OWN + i, a.1[i].1.clone()); } drop(a); let k = plain(n); (k + 1, base().1[k].clone()) }
#[cfg(test)] fn own(n: &str) -> Option<Arc<Skin>> { let a = ALL.lock().unwrap(); a.1.iter().find(|s| s.0.eq_ignore_ascii_case(n)).map(|s| s.1.clone()) }
pub fn stamp() -> u32 { ALL.lock().unwrap().0 + 1 }
// все скины одной картинкой, друг под другом: место в списке и есть номер полоски
pub fn sheet() -> (u32, Vec<u8>) { let a = ALL.lock().unwrap(); (64 * (OWN + a.1.len()) as u32, base().0.iter().chain(a.1.iter().flat_map(|s| &s.1.px)).flatten().copied().collect()) }
pub fn put(n: &str, s: Skin) { let mut a = ALL.lock().unwrap(); let s = Arc::new(s); match a.1.iter().position(|q| q.0.eq_ignore_ascii_case(n)) { Some(i) => a.1[i].1 = s, None if a.1.len() < MOST => a.1.push((n.into(), s)), None => return } a.0 += 1; }

fn lines(t: &str) -> Vec<(&str, &str, bool)> { t.lines().filter_map(|l| { let mut w = l.split_whitespace(); let (n, h, m) = (w.next()?, w.next()?, w.next().unwrap_or("wide")); let ok = n.len() <= 16 && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') && (32..=64).contains(&h.len()) && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)); ok.then_some((n, h, m == "slim")) }).take(MOST).collect() }
// game: папка игры, mc: файлы Minecraft, keep: куда складывать скачанное. Вернёт true, если кто-то переоделся
pub fn load(game: &Path, mc: &Path, keep: &Path) -> bool {
    let Ok(t) = fs::read_to_string(game.join(LIST)) else { return false }; let mut new = false;
    for (n, h, slim) in lines(&t) {
        if { let s = of(n).1; s.id == h && s.slim == slim } { continue; } let own = keep.join(format!("{h}.png")); let k = sha1(&h.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>()); let theirs = mc.join("assets/skins").join(&k[..2]).join(&k);
        let s = [&own, &theirs].into_iter().find_map(|p| read(&fs::read(p).ok()?, slim, h)).or_else(|| { let b = get(&format!("https://textures.minecraft.net/texture/{h}")).ok()?; let s = read(&b, slim, h)?; let _ = save(&own, &b); Some(s) }); if let Some(s) = s { put(n, s); new = true; }
    } new
}
// старые скины 64x32: левые рука и нога там зеркальные правые
pub fn read(b: &[u8], slim: bool, id: &str) -> Option<Skin> {
    let i = img::png(b)?; if i.w != 64 || (i.h != 64 && i.h != 32) { return None; } let mut p = i.px; if i.h == 32 {
        p.resize(64 * 64, [0; 4]); for (sx, tx, ty) in [(0, 16, 48), (40, 32, 48)] { for (x, y, w, h, to) in [(4, 0, 4, 4, 4), (8, 0, 4, 4, 8), (0, 4, 4, 12, 8), (4, 4, 4, 12, 4), (8, 4, 4, 12, 0), (12, 4, 4, 12, 12)] { for j in 0..h { for q in 0..w { p[(ty + y + j) * 64 + tx + to + w - 1 - q] = p[(16 + y + j) * 64 + sx + x + q]; } } } }
        // шапка без прозрачности: это просто закрашенный фон, а не шапка
        if (0..16).all(|y| (32..64).all(|x| p[y * 64 + x][3] > 127)) { for y in 0..16 { for x in 32..64 { p[y * 64 + x] = [0; 4]; } } } }
    // само тело прозрачным не бывает, прозрачны только накладки
    for (x, y, w, h) in [(0, 0, 32, 16), (0, 16, 56, 16), (16, 48, 32, 16)] { for j in y..y + h { for i in x..x + w { p[j * 64 + i][3] = 255; } } } Some(Skin { px: p, slim, id: id.into() })
}
impl Skin { pub fn face(&self, x: usize, y: usize) -> Px { let h = self.px[(8 + y) * 64 + 40 + x]; if h[3] > 127 { h } else { self.px[(8 + y) * 64 + 8 + x] } } }

#[cfg(test)] mod t { use super::*;
    // числа сверены с UUID.nameUUIDFromBytes и DefaultPlayerSkin из игры
    #[test] fn plain_skins() { assert_eq!(base().1.len(), 18); let s = of("no_such_kent").1; assert!(s.px[8 * 64 + 8][3] == 255); let d: std::collections::HashSet<usize> = (0..200).map(|i| plain(&format!("k{i}"))).collect(); assert_eq!(d.len(), 18); }
    #[test] fn list_is_checked() { let h = "ab".repeat(32); let t = format!("Kent_1 {h} slim\nx {h}\nbad!nick {h}\nq ../../etc\nz {}\n\n", "AB".repeat(32)); let l = lines(&t); assert_eq!(l, [("Kent_1", h.as_str(), true), ("x", h.as_str(), false)]); }
    #[test] fn skins_from_the_game_cache() {
        let d = std::env::temp_dir().join(format!("prom-skin-{}", std::process::id())); let h = "cd".repeat(32); let k = sha1(&h.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>());
        let f = d.join("mc/assets/skins").join(&k[..2]); fs::create_dir_all(&f).unwrap(); let px: Vec<u8> = (0..64 * 32).flat_map(|i| [(i % 64) as u8, (i / 64) as u8, 7, 255]).collect(); img::write(&f.join(&k).to_string_lossy(), 64, 32, &px).unwrap(); fs::write(d.join(LIST), format!("Abc {h} wide\n")).unwrap();
        assert!(load(&d, &d.join("mc"), &d.join("skins"))); assert!(!load(&d, &d.join("mc"), &d.join("skins"))); let s = own("abc").unwrap(); assert_eq!(s.px.len(), 4096);
        assert_eq!(s.px[(48 + 4) * 64 + 20], s.px[(16 + 4) * 64 + 7]); assert_eq!(s.px[(48 + 4) * 64 + 16], s.px[(16 + 4) * 64 + 11]); assert_eq!(s.px[40][3], 0); assert_eq!(s.face(0, 0), s.px[8 * 64 + 8]); let _ = fs::remove_dir_all(&d); }
}
