// Программа для Mac: папка .app, подпись без сертификата Apple и архив. Всё считается здесь же, поэтому выпускать можно и с Windows.
use crate::core::util::*;
use std::{io::{Read, Seek}, path::Path};
pub const ZIP: &str = "promiscuity-mac.zip";
pub const APP: &str = "promiscuity.app";
const ID: &str = "app.promiscuity.launcher";
const BIN: &str = "promiscuity.app/Contents/MacOS/promiscuity";
const INFO: &str = "promiscuity.app/Contents/Info.plist";
const ICON: &str = "promiscuity.app/Contents/Resources/icon.icns";
const SEAL: &str = "promiscuity.app/Contents/_CodeSignature/CodeResources";
// место под адрес сборки прямо в программе: дописать хвост, как на Windows, нельзя, подпись не сойдётся
pub const MARK: &[u8] = b"\n@promiscuity-source-mac:";
pub const ROOM: usize = 256;
pub const fn slot() -> [u8; ROOM] { let mut a = [0u8; ROOM]; let mut i = 0; while i < MARK.len() { a[i] = MARK[i]; i += 1; } a }
fn be(b: &[u8], i: usize) -> u32 { b.get(i..i + 4).map_or(0, |b| u32::from_be_bytes(b.try_into().unwrap())) }
fn le(b: &[u8], i: usize) -> u32 { be(b, i).swap_bytes() }
fn le8(b: &[u8], i: usize) -> u64 { le(b, i) as u64 | (le(b, i + 4) as u64) << 32 }
fn sha256(b: &[u8]) -> Vec<u8> { let mut h = Hash::new(256); h.add(b); h.raw(32) }
fn sha1_raw(b: &[u8]) -> Vec<u8> { let mut h = Hash::new(1); h.add(b); h.raw(20) }
pub fn b64(b: &[u8]) -> String { const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"; b.chunks(3).map(|c| { let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; (0..4).map(|i| if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }).collect::<String>() }).collect() }
// ---------- половинки: Apple Silicon и Intel ----------
pub fn split_fat(b: &[u8]) -> Vec<Vec<u8>> { if be(b, 0) != 0xcafebabe { return vec![b.to_vec()]; } (0..be(b, 4).min(8) as usize).filter_map(|i| { let q = 8 + i * 20; let (o, n) = (be(b, q + 8) as usize, be(b, q + 12) as usize); b.get(o..o.checked_add(n)?).map(|s| s.to_vec()) }).collect() }
fn join_fat(l: &[Vec<u8>]) -> Vec<u8> { if l.len() == 1 { return l[0].clone(); } let mut o = vec![]; o.extend(0xcafebabeu32.to_be_bytes()); o.extend((l.len() as u32).to_be_bytes()); let mut at = 16384usize; for s in l { for v in [le(s, 4), le(s, 8), at as u32, s.len() as u32, 14] { o.extend(v.to_be_bytes()); } at = (at + s.len()).next_multiple_of(16384); } for s in l { o.resize(o.len().next_multiple_of(16384), 0); o.extend(s); } o }
// ---------- подпись ----------
fn blob(m: u32, b: &[u8]) -> Vec<u8> { let mut o = m.to_be_bytes().to_vec(); o.extend((b.len() as u32 + 8).to_be_bytes()); o.extend(b); o }
fn sign(b: &mut Vec<u8>, info: &[u8], seal: &[u8]) -> Res<()> {
    let bad = || "Программа для Mac собрана не так".to_string(); if le(b, 0) != 0xfeedfacf { return Err(bad()); } let (mut q, mut sig, mut link, mut text) = (32, 0, 0, 0u64); for _ in 0..le(b, 16) { let n = le(b, q + 4) as usize; if n < 8 || q + n > b.len() { return Err(bad()); } match le(b, q) { 0x1d => sig = q, 0x19 => match &b[q + 8..q + 24] { s if s.starts_with(b"__LINKEDIT\0") => link = q, s if s.starts_with(b"__TEXT\0") => text = le8(b, q + 48), _ => {} }, _ => {} } q += n; }
    if sig == 0 || link == 0 || text == 0 { return Err("В программе для Mac нет места под подпись".into()); } let at = le(b, sig + 8) as usize; if at == 0 || at > b.len() || at % 16 != 0 { return Err(bad()); } b.truncate(at);
    let need = blob(0xfade0c01, &0u32.to_be_bytes()); let cms = blob(0xfade0b01, &[]); let id = format!("{ID}\0"); let pages = at.div_ceil(4096); let hash = 88 + id.len() + 3 * 32; let cd = 8 + 80 + id.len() + (3 + pages) * 32; let all = 12 + 3 * 8 + cd + need.len() + cms.len(); let room = all.next_multiple_of(16);
    // размер подписи записан в самой программе, поэтому сначала правим его, потом считаем хеши
    b[sig + 12..sig + 16].copy_from_slice(&(room as u32).to_le_bytes()); let (from, size) = (le8(b, link + 40), at as u64 + room as u64); let n = size - from; b[link + 48..link + 56].copy_from_slice(&n.to_le_bytes()); b[link + 32..link + 40].copy_from_slice(&n.next_multiple_of(16384).to_le_bytes());
    let mut c = vec![]; for v in [0x20400u32, 2, hash as u32, 88, 3, pages as u32, at as u32] { c.extend(v.to_be_bytes()); } c.extend([32, 2, 0, 12]); for _ in 0..4 { c.extend(0u32.to_be_bytes()); } for v in [0u64, 0, text, 1] { c.extend(v.to_be_bytes()); } c.extend(id.as_bytes()); for s in [seal, &need, info] { c.extend(sha256(s)); } for p in b.chunks(4096) { c.extend(sha256(p)); } let c = blob(0xfade0c02, &c); if c.len() != cd { return Err(bad()); }
    let mut s = 3u32.to_be_bytes().to_vec(); let mut o = 12 + 3 * 8; for (k, x) in [(0u32, &c), (2, &need), (0x10000, &cms)] { s.extend(k.to_be_bytes()); s.extend((o as u32).to_be_bytes()); o += x.len(); } for x in [&c, &need, &cms] { s.extend(x); } let mut s = blob(0xfade0cc0, &s); s.resize(room, 0); b.extend(s); Ok(())
}
fn seal(icon: &[u8]) -> String {
    let rules = |k: &str| format!("\t<key>{k}</key>\n\t<dict>\n"); let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n"); let (a, b) = (b64(&sha1_raw(icon)), b64(&sha256(icon)));
    o += &rules("files"); o += &format!("\t\t<key>Resources/icon.icns</key>\n\t\t<data>\n\t\t{a}\n\t\t</data>\n\t</dict>\n"); o += &rules("files2"); o += &format!("\t\t<key>Resources/icon.icns</key>\n\t\t<dict>\n\t\t\t<key>hash2</key>\n\t\t\t<data>\n\t\t\t{b}\n\t\t\t</data>\n\t\t</dict>\n\t</dict>\n");
    let yes = |k: &str| format!("\t\t<key>{k}</key>\n\t\t<true/>\n"); let dict = |k: &str, f: &str, w: u32| format!("\t\t<key>{k}</key>\n\t\t<dict>\n{}\t\t\t<key>weight</key>\n\t\t\t<real>{w}</real>\n\t\t</dict>\n", if f.is_empty() { String::new() } else { format!("\t\t\t<key>{f}</key>\n\t\t\t<true/>\n") });
    o += &rules("rules"); o += &yes("^Resources/"); o += &dict("^Resources/.*\\.lproj/", "optional", 1000); o += &dict("^Resources/.*\\.lproj/locversion.plist$", "omit", 1100); o += &dict("^Resources/Base\\.lproj/", "", 1010); o += &yes("^version.plist$"); o += "\t</dict>\n";
    o += &rules("rules2"); o += &dict(".*\\.dSYM($|/)", "", 11); o += &dict("^(.*/)?\\.DS_Store$", "omit", 2000); o += &dict("^(Frameworks|SharedFrameworks|PlugIns|Plug-ins|XPCServices|Helpers|MacOS|Library/(Automator|Spotlight|LoginItems))/", "nested", 10); o += &yes("^.*"); o += &dict("^Info\\.plist$", "omit", 20); o += &dict("^PkgInfo$", "omit", 20); o += &dict("^Resources/", "", 20); o += &dict("^Resources/.*\\.lproj/", "optional", 1000); o += &dict("^Resources/.*\\.lproj/locversion.plist$", "omit", 1100); o += &dict("^Resources/Base\\.lproj/", "", 1010); o += &dict("^[^/]+$", "nested", 10); o += &dict("^embedded\\.provisionprofile$", "", 20); o += &dict("^version\\.plist$", "", 20); o += "\t</dict>\n</dict>\n</plist>\n"; o
}
fn info(ver: u32) -> String {
    let s = |k: &str, v: &str| format!("\t<key>{k}</key>\n\t<string>{v}</string>\n"); let t = |k: &str| format!("\t<key>{k}</key>\n\t<true/>\n"); let why = "Чтобы найти сборку, которая у тебя уже стоит, и файлы, которые ты выберешь.";
    let l: String = [s("CFBundleDevelopmentRegion", "ru"), s("CFBundleDisplayName", "Promiscuity"), s("CFBundleExecutable", "promiscuity"), s("CFBundleIconFile", "icon"), s("CFBundleIdentifier", ID), s("CFBundleInfoDictionaryVersion", "6.0"), s("CFBundleName", "Promiscuity"), s("CFBundlePackageType", "APPL"), s("CFBundleShortVersionString", &format!("1.{ver}")), s("CFBundleVersion", &ver.to_string()), s("LSApplicationCategoryType", "public.app-category.games"), s("LSMinimumSystemVersion", "11.0"), t("NSAppSleepDisabled"), t("NSHighResolutionCapable"), t("NSSupportsAutomaticGraphicsSwitching"), s("NSDocumentsFolderUsageDescription", why), s("NSDownloadsFolderUsageDescription", why), s("NSDesktopFolderUsageDescription", why), s("NSRemovableVolumesUsageDescription", why), s("NSPrincipalClass", "NSApplication")].concat();
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n{l}</dict>\n</plist>\n")
}
// ---------- архив ----------
fn put(f: &[(&str, &[u8], bool)]) -> Vec<u8> {
    let (mut o, mut cd) = (vec![], vec![]); let mut n = 0u16; let dirs = [APP, "promiscuity.app/Contents", "promiscuity.app/Contents/MacOS", "promiscuity.app/Contents/Resources", "promiscuity.app/Contents/_CodeSignature"]; let l = dirs.iter().map(|d| (format!("{d}/"), &[][..], 0o40755u32)).chain(f.iter().map(|x| (x.0.to_string(), x.1, if x.2 { 0o100755 } else { 0o100644 })));
    for (name, b, mode) in l { let z = miniz_oxide::deflate::compress_to_vec(b, 8); let (m, z) = if z.len() < b.len() { (8u16, z) } else { (0, b.to_vec()) }; let at = o.len() as u32; let mut h = vec![20u8, 0, 0, 0]; h.extend(m.to_le_bytes()); h.extend([0, 0, 0x21, 0x5a]); for v in [crc32(b), z.len() as u32, b.len() as u32] { h.extend(v.to_le_bytes()); } h.extend((name.len() as u16).to_le_bytes()); h.extend([0, 0]); o.extend(b"PK\x03\x04"); o.extend(&h); o.extend(name.as_bytes()); o.extend(z); cd.extend(b"PK\x01\x02\x14\x03"); cd.extend(&h); cd.extend([0u8; 6]); cd.extend((mode << 16 | if b.is_empty() && mode >> 12 == 4 { 16 } else { 0 }).to_le_bytes()); cd.extend(at.to_le_bytes()); cd.extend(name.as_bytes()); n += 1; }
    let at = o.len() as u32; let k = cd.len() as u32; o.extend(cd); o.extend(b"PK\x05\x06\0\0\0\0"); o.extend(n.to_le_bytes()); o.extend(n.to_le_bytes()); o.extend(k.to_le_bytes()); o.extend(at.to_le_bytes()); o.extend([0, 0]); o
}
// вписать адрес сборки, подписать обе половинки и сложить программу
pub fn pack(slices: Vec<Vec<u8>>, icon: &[u8], ver: u32, src: &str) -> Res<Vec<u8>> {
    if src.len() >= ROOM - MARK.len() { return Err("Слишком длинный адрес сборки".into()); } let (info, seal) = (info(ver), seal(icon)); let mut l = vec![];
    for mut s in slices { let i = s.windows(MARK.len()).position(|w| w == MARK).ok_or("Не нашёл в программе для Mac место под адрес")? + MARK.len(); let room = s.get_mut(i..i + ROOM - MARK.len()).ok_or("Программа для Mac битая")?; room.fill(0); room[..src.len()].copy_from_slice(src.as_bytes()); sign(&mut s, info.as_bytes(), seal.as_bytes())?; l.push(s); }
    let bin = join_fat(&l); Ok(put(&[(INFO, info.as_bytes(), false), (BIN, &bin, true), (ICON, icon, false), (SEAL, seal.as_bytes(), false)]))
}
pub fn version<R: Read + Seek>(z: &mut Zip<R>) -> Option<u32> { let t = String::from_utf8(z.read(INFO)?).ok()?; t.split("<key>CFBundleVersion</key>").nth(1)?.split("<string>").nth(1)?.split("</string>").next()?.trim().parse().ok() }
// тот же архив, но со своим адресом внутри
pub fn stamp(b: &[u8], src: &str) -> Res<Vec<u8>> { let mut z = Zip::open(std::io::Cursor::new(b)).ok_or("Архив для Mac битый")?; let v = version(&mut z).ok_or("Архив для Mac битый")?; let (bin, icon) = (z.read(BIN).ok_or("В архиве для Mac нет программы")?, z.read(ICON).ok_or("В архиве для Mac нет значка")?); pack(split_fat(&bin), &icon, v, src) }
// разложить программу из архива в папку. Файлы пишем сами, поэтому система не считает их скачанными
pub fn unpack(b: &[u8], to: &Path) -> Res<()> { let mut z = Zip::open(std::io::Cursor::new(b)).ok_or("Архив для Mac битый")?; let mut l: Vec<String> = z.names.keys().filter(|n| !n.ends_with('/')).cloned().collect(); l.sort(); for n in l { let q = n.strip_prefix(APP).and_then(|q| q.strip_prefix('/')).filter(|q| crate::core::pack::safe(q)).ok_or("Архив для Mac битый")?; save(&to.join(q), &z.read(&n).ok_or("Архив для Mac битый")?)?; } #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(to.join("Contents/MacOS/promiscuity"), std::fs::Permissions::from_mode(0o755)).map_err(io)?; } Ok(()) }
#[cfg(test)] mod t { use super::*;
    // маленькая ненастоящая программа: заголовок, два куска, место под адрес и под подпись
    fn toy(cpu: u32) -> Vec<u8> { let mut b = vec![]; for v in [0xfeedfacfu32, cpu, 0, 2, 3, 72 * 2 + 16, 0, 0] { b.extend(v.to_le_bytes()); } let seg = |n: &[u8], vm: u64, off: u64, len: u64| { let mut s = vec![]; s.extend(0x19u32.to_le_bytes()); s.extend(72u32.to_le_bytes()); let mut m = n.to_vec(); m.resize(16, 0); s.extend(m); for v in [vm, 16384u64, off, len] { s.extend(v.to_le_bytes()); } s.extend([0u8; 16]); s }; b.extend(seg(b"__TEXT", 0, 0, 16384)); b.extend(seg(b"__LINKEDIT", 16384, 16384, 48)); for v in [0x1du32, 16, 16384 + 32, 16] { b.extend(v.to_le_bytes()); } b.resize(9000, 7); b.extend(slot()); b.resize(16384 + 48, 9); b }
    #[test] fn app_signed_and_stamped() {
        let z = pack(vec![toy(0x100000c), toy(0x1000007)], b"icns", 7, "").unwrap(); let a = stamp(&z, "https://a.b/manifest.json").unwrap(); assert_eq!(stamp(&a, "").unwrap(), z); assert_eq!(stamp(&a, "https://a.b/manifest.json").unwrap(), a); let mut r = Zip::open(std::io::Cursor::new(&a)).unwrap(); assert_eq!(version(&mut r), Some(7)); let l = split_fat(&r.read(BIN).unwrap()); assert_eq!(l.len(), 2);
        for s in l { let i = s.windows(MARK.len()).position(|w| w == MARK).unwrap() + MARK.len(); assert!(s[i..].starts_with(b"https://a.b/manifest.json\0")); let at = 16384 + 32; assert_eq!((be(&s, at), be(&s, at + 8), be(&s, at + 12), le8(&s, 32 + 72 + 48) as usize), (0xfade0cc0, 3, 0, s.len() - 16384)); let c = at + be(&s, at + 16) as usize; assert_eq!((be(&s, c), be(&s, c + 28), be(&s, c + 32)), (0xfade0c02, 5, at as u32)); let h = c + be(&s, c + 16) as usize; for (k, p) in s[..at].chunks(4096).enumerate() { assert_eq!(&s[h + k * 32..h + k * 32 + 32], &sha256(p)[..]); } assert_eq!(&s[h - 32..h], &sha256(&r.read(INFO).unwrap())[..]); assert_eq!(&s[h - 96..h - 64], &sha256(&r.read(SEAL).unwrap())[..]); }
        assert_eq!(b64(b"ab"), "YWI="); assert_eq!(b64(b"abc"), "YWJj"); assert_eq!(b64(b"a"), "YQ==");
    }
}
