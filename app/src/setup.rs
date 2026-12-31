// Установка: лаунчер сам себе установщик. Скачал один файл, запустил, выбрал папку, он туда переехал и поставил ярлыки.
// Настройки и вход живут в %APPDATA%/promiscuity, всё тяжёлое (сборка, Minecraft, Java) в выбранной папке.
use crate::{app::{split_tail, with_tail, VER}, core::util::*};
use std::{fs, os::windows::process::CommandExt, path::{Path, PathBuf}, process::Command};
use windows::{core::{w, Interface, HSTRING, PCWSTR}, Win32::{System::{Com::*, Registry::*}, UI::{Shell::*, WindowsAndMessaging::*}}};
const EXE: &str = "promiscuity.exe";
const LINK: &str = "Promiscuity.lnk";
const KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\promiscuity");
fn arg(k: &str) -> Option<String> { std::env::args().skip_while(|a| a != k).nth(1) }
fn flag(k: &str) -> bool { std::env::args().any(|a| a == k) }
// куда человек поставил лаунчер. Нет файла: ещё никуда
pub fn place(home: &Path) -> Option<PathBuf> { let s = fs::read_to_string(home.join("place")).ok()?; let p = PathBuf::from(s.trim()); p.is_absolute().then_some(p) }
fn same(a: &Path, b: &Path) -> bool { matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b) }
// --links папка: проверки не трогают настоящий рабочий стол, Пуск и список программ
fn links() -> Option<PathBuf> { arg("--links").map(PathBuf::from) }
fn known(id: &windows::core::GUID) -> Option<PathBuf> { unsafe { let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?; let s = p.to_string().ok().map(PathBuf::from); CoTaskMemFree(Some(p.0 as _)); s } }
fn spots() -> [Option<PathBuf>; 2] { match links() { Some(d) => [Some(d.join("desk")), Some(d.join("menu"))], None => [known(&FOLDERID_Desktop), known(&FOLDERID_Programs)] } }
pub use crate::os::free;
// что предложить: рядом с настройками, а если на системном диске тесно, то самый свободный диск
pub fn offer(home: &Path) -> PathBuf { if let Some(p) = place(home) { return p; } let a = std::env::var("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|_| home.into()).join("promiscuity"); if free(&a).unwrap_or(0) > 20 << 30 { return a; } crate::core::game::drives().into_iter().map(PathBuf::from).max_by_key(|d| free(d).unwrap_or(0)).filter(|d| free(d) > free(&a)).map_or(a, |d| d.join("promiscuity")) }
// выбрали общую папку вроде D:\Games: внутри делаем свою
pub fn inside(p: &Path) -> PathBuf { if p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("promiscuity")) || p.join(EXE).is_file() { p.into() } else { p.join("promiscuity") } }
// спрашивать ли, куда ставить: запущен не из своей папки, и своей ещё нет
pub fn needed(home: &Path) -> bool { if arg("--home").is_some() && !flag("--setup") { return false; } place(home).is_none_or(|p| !p.join(EXE).is_file()) }
// обновить самого себя: b это новый promiscuity.exe. Старый уходит в сторону, работать продолжаем до перезапуска
pub fn renew(b: &[u8]) -> Res<()> { put(b, &std::env::current_exe().map_err(io)?) }
fn put(from: &[u8], to: &Path) -> Res<()> { let (next, old) = (to.with_extension("next"), to.with_extension("old")); fs::write(&next, from).map_err(io)?; let _ = fs::remove_file(&old); if to.exists() { fs::rename(to, &old).map_err(io)?; } if let Err(e) = fs::rename(&next, to) { let _ = fs::rename(&old, to); return Err(io(e)); } let _ = fs::remove_file(&old); Ok(()) }
fn link(at: &Path, exe: &Path) -> windows::core::Result<()> { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?; l.SetPath(&HSTRING::from(exe.as_os_str()))?; l.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap_or(exe).as_os_str()))?; l.SetDescription(w!("Наша сборка Minecraft"))?; l.SetIconLocation(&HSTRING::from(exe.as_os_str()), 0)?; l.cast::<IPersistFile>()?.Save(&HSTRING::from(at.as_os_str()), true) } }
fn reg(k: PCWSTR, v: &str) { let b = wide(v); unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, KEY, k, REG_SZ.0, Some(b.as_ptr() as _), (b.len() * 2) as u32); } }
fn reg_n(k: PCWSTR, v: u32) { unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, KEY, k, REG_DWORD.0, Some(&v as *const u32 as _), 4); } }
pub fn install(home: &Path, dir: &Path, desk: bool, menu: bool) -> Res<Vec<String>> {
    fs::create_dir_all(dir).map_err(|_| "Сюда нельзя писать. Выбери другую папку")?; let t = dir.join(".probe"); fs::write(&t, b"1").map_err(|_| "Сюда нельзя писать. Выбери другую папку")?; let _ = fs::remove_file(&t); let (me, exe) = (std::env::current_exe().map_err(io)?, dir.join(EXE)); if !same(&me, &exe) { put(&fs::read(&me).map_err(io)?, &exe)?; }
    save(&home.join("place"), dir.to_string_lossy().as_bytes())?; mark(home); let mut bad = vec![]; for (d, on, n) in spots().into_iter().zip([(desk, "на рабочем столе"), (menu, "в Пуске")]).map(|(d, (o, n))| (d, o, n)) { let Some(d) = d else { if on { bad.push(n.to_string()); } continue }; let at = d.join(LINK); if on { let _ = fs::create_dir_all(&d); if link(&at, &exe).is_err() { bad.push(n.into()); } } }
    if links().is_none() { let e = exe.to_string_lossy(); reg(w!("DisplayName"), "Promiscuity, лаунчер"); reg(w!("DisplayIcon"), &e); reg(w!("InstallLocation"), &dir.to_string_lossy()); reg(w!("UninstallString"), &format!("\"{e}\" --remove")); reg(w!("DisplayVersion"), &VER.to_string()); reg_n(w!("NoModify"), 1); reg_n(w!("NoRepair"), 1); reg_n(w!("EstimatedSize"), 10 << 10); } Ok(bad)
}
fn mark(home: &Path) { let v = VER.to_string(); if fs::read_to_string(home.join("ver")).ok().as_deref() != Some(&v) { let _ = save(&home.join("ver"), v.as_bytes()); } }
// запустить установленный. Он дождётся, пока этот закроется
pub fn start(home: &Path) -> bool { place(home).is_some_and(|p| run(&p.join(EXE))) }
// тот же файл ещё раз: он уже новый, дождётся нас и откроется
pub fn again() -> bool { std::env::current_exe().is_ok_and(|e| run(&e)) }
fn run(exe: &Path) -> bool { let mut c = Command::new(exe); if let Some(d) = exe.parent() { c.current_dir(d); } c.args(["--after", &std::process::id().to_string()]); let mut it = std::env::args().skip(1); while let Some(a) = it.next() { match a.as_str() { "--after" | "--for" => { it.next(); } "--setup" => {} _ => { c.arg(a); } } } c.spawn().is_ok() }
pub fn wait_old() { if let Some(p) = arg("--after").and_then(|p| p.parse().ok()) { crate::os::wait(p); } }
// лаунчер уже стоит, а запустили другой файл, скажем из загрузок: новее ставим на место старого и открываем установленный
pub fn handed(home: &Path) -> bool {
    if arg("--home").is_some() && !flag("--setup") { return false; } let (Some(p), Ok(me)) = (place(home), std::env::current_exe()) else { return false }; let exe = p.join(EXE); if !exe.is_file() { return false; } if same(&me, &exe) { mark(home); return false; }
    let was: u32 = fs::read_to_string(home.join("ver")).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0); if VER >= was { if let (Ok(a), Ok(b)) = (fs::read(&me), fs::read(&exe)) { let (x, y) = (split_tail(&a).1, split_tail(&b).1); let a = if x.is_empty() { with_tail(&a, &y) } else { a }; if a != b && put(&a, &exe).is_ok() { mark(home); } } } start(home)
}
// удаление из «Приложений» Windows. Сборку и миры не трогаем никогда
pub fn remove(home: &Path) {
    let Some(p) = place(home) else { return }; let say = |s: &str, k| unsafe { MessageBoxW(None, &HSTRING::from(s), w!("Promiscuity"), k) }; if !flag("--yes") && say(&format!("Убрать лаунчер?\n\nСборка, миры и настройки останутся в папке\n{}", p.display()), MB_YESNO | MB_ICONQUESTION) != IDYES { return; }
    for d in spots().into_iter().flatten() { let _ = fs::remove_file(d.join(LINK)); } if links().is_none() { unsafe { let _ = RegDeleteTreeW(HKEY_CURRENT_USER, KEY); } } let exe = p.join(EXE);
    // сам себя файл удалить не может: это сделает командная строка, когда мы закроемся. Папку уберёт, только если она пустая
    let _ = Command::new("cmd").raw_arg("/c ping -n 3 127.0.0.1 >nul & del /q \"%PR_EXE%\" & rmdir \"%PR_DIR%\"").env("PR_EXE", &exe).env("PR_DIR", &p).current_dir(std::env::temp_dir()).creation_flags(0x08000000).spawn();
}
#[cfg(test)] mod t { use super::*;
    #[test] fn folder_choice() { assert_eq!(inside(Path::new("D:/Games")), Path::new("D:/Games/promiscuity")); assert_eq!(inside(Path::new("D:/Promiscuity")), Path::new("D:/Promiscuity")); assert!(free(Path::new("C:/нет/такой/папки")).unwrap() > 0); }
    #[test] fn place_file() { let d = std::env::temp_dir().join(format!("pr-place-{}", std::process::id())); fs::create_dir_all(&d).unwrap(); assert!(place(&d).is_none()); fs::write(d.join("place"), "D:\\Игры\\promiscuity\r\n").unwrap(); assert_eq!(place(&d).unwrap(), Path::new("D:\\Игры\\promiscuity")); fs::write(d.join("place"), "мусор").unwrap(); assert!(place(&d).is_none()); let _ = fs::remove_dir_all(d); }
}
