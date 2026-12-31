// Установка на Mac. Программа переезжает в «Программы», а сборка, Minecraft и Java живут в выбранной папке.
// Настройки и вход в ~/Library/Application Support/promiscuity. Ярлыков и реестра тут нет.
pub use crate::os::free;
use crate::{app::{baked_in, VER}, core::util::*, mac::{self, APP}, os};
use std::{fs, path::{Path, PathBuf}, process::Command};
fn arg(k: &str) -> Option<String> { std::env::args().skip_while(|a| a != k).nth(1) }
fn flag(k: &str) -> bool { std::env::args().any(|a| a == k) }
// куда человек решил складывать сборку. Нет файла: ещё не решил
pub fn place(home: &Path) -> Option<PathBuf> { let s = fs::read_to_string(home.join("place")).ok()?; let p = PathBuf::from(s.trim()); p.is_absolute().then_some(p) }
fn same(a: &Path, b: &Path) -> bool { matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b) }
pub fn offer(home: &Path) -> PathBuf { place(home).unwrap_or_else(|| home.into()) }
pub fn inside(p: &Path) -> PathBuf { if p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("promiscuity")) { p.into() } else { p.join("promiscuity") } }
pub fn needed(home: &Path) -> bool { if arg("--home").is_some() && !flag("--setup") { return false; } place(home).is_none() }
// сама программа: папка promiscuity.app, из которой мы запущены
fn me() -> Option<PathBuf> { let e = std::env::current_exe().ok()?; let a = e.parent()?.parent()?.parent()?; (a.extension()? == "app").then(|| a.into()) }
fn known(home: &Path) -> Option<PathBuf> { let p = PathBuf::from(fs::read_to_string(home.join("app")).ok()?.trim()); p.join("Contents/MacOS/promiscuity").is_file().then_some(p) }
// новая программа встаёт рядом, потом меняется со старой местами
fn swap(next: &Path, to: &Path) -> Res<()> { let old = to.with_extension("old"); let _ = fs::remove_dir_all(&old); if to.exists() { fs::rename(to, &old).map_err(io)?; } if let Err(e) = fs::rename(next, to) { let _ = fs::rename(&old, to); return Err(io(e)); } let _ = fs::remove_dir_all(&old); Ok(()) }
// файлы пишем сами, а не копируем вместе с метками: копия уже не «скачана из интернета»
fn carry(from: &Path, to: &Path) -> Res<()> { let next = to.with_extension("next"); let _ = fs::remove_dir_all(&next); let mut l = vec![]; walk(from, &mut |p, q| l.push((p.to_path_buf(), q))); let r = (|| { for (p, q) in &l { save(&next.join(q), &fs::read(p).map_err(io)?)?; } use std::os::unix::fs::PermissionsExt; fs::set_permissions(next.join("Contents/MacOS/promiscuity"), fs::Permissions::from_mode(0o755)).map_err(io)?; swap(&next, to) })(); if r.is_err() { let _ = fs::remove_dir_all(&next); } r }
fn dirs() -> [PathBuf; 2] { [PathBuf::from("/Applications"), PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Applications")] }
pub fn install(home: &Path, dir: &Path, _: bool, _: bool) -> Res<Vec<String>> {
    fs::create_dir_all(dir).map_err(|_| "Сюда нельзя писать. Выбери другую папку")?; let t = dir.join(".probe"); fs::write(&t, b"1").map_err(|_| "Сюда нельзя писать. Выбери другую папку")?; let _ = fs::remove_file(&t); let mut bad = vec![];
    if let Some(a) = me() { let mut at = None; for d in dirs() { let to = d.join(APP); if same(&a, &to) || (fs::create_dir_all(&d).is_ok() && carry(&a, &to).is_ok()) { at = Some(to); break; } } match at { Some(p) => save(&home.join("app"), p.to_string_lossy().as_bytes())?, None => bad.push("в «Программах»".into()) } }
    save(&home.join("place"), dir.to_string_lossy().as_bytes())?; mark(home); Ok(bad)
}
fn mark(home: &Path) { let v = VER.to_string(); if fs::read_to_string(home.join("ver")).ok().as_deref() != Some(&v) { let _ = save(&home.join("ver"), v.as_bytes()); } }
// запустить установленную. Она дождётся, пока эта закроется
pub fn start(home: &Path) -> bool { let Some(p) = known(home) else { return false }; if me().is_some_and(|m| same(&m, &p)) { return false; } run(&p) }
pub fn again() -> bool { me().is_some_and(|m| run(&m)) }
fn run(p: &Path) -> bool { let mut c = Command::new("/usr/bin/open"); c.arg("-n").arg(p).args(["--args", "--after", &std::process::id().to_string()]); let mut it = std::env::args().skip(1); while let Some(a) = it.next() { match a.as_str() { "--after" | "--for" => { it.next(); } "--setup" => {} _ => { c.arg(a); } } } c.status().is_ok_and(|s| s.success()) }
pub fn wait_old() { if let Some(p) = arg("--after").and_then(|p| p.parse().ok()) { os::wait(p); } }
// программа уже стоит, а запустили другую копию, скажем из загрузок: новее ставим на место старой и открываем установленную
pub fn handed(home: &Path) -> bool {
    if arg("--home").is_some() && !flag("--setup") { return false; } let (Some(_), Some(p), Some(m)) = (place(home), known(home), me()) else { return false }; if same(&m, &p) { mark(home); return false; }
    let was: u32 = fs::read_to_string(home.join("ver")).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0); if VER > was || (VER == was && !baked_in().is_empty()) { if carry(&m, &p).is_ok() { mark(home); } } start(home)
}
// обновить саму себя: b это архив promiscuity-mac.zip. Работать продолжаем до перезапуска
pub fn renew(b: &[u8]) -> Res<()> { let to = me().ok_or("Запущено не из программы")?; let next = to.with_extension("next"); let _ = fs::remove_dir_all(&next); let r = mac::unpack(b, &next).and_then(|_| swap(&next, &to)); if r.is_err() { let _ = fs::remove_dir_all(&next); } r }
// на Mac программу убирают в корзину руками, спрашивать нечего
pub fn remove(_: &Path) {}
