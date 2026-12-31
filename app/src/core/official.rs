// Лицензия без своего входа: кладём сборку профилем в официальный лаунчер и открываем его. Так же делает CurseForge.
use super::{game::Paths, util::*};
use serde_json::{json, Value};
use std::{path::PathBuf, process::Command};
#[cfg(windows)] pub fn find() -> Option<PathBuf> { let pf = std::env::var("ProgramFiles(x86)").unwrap_or_default(); let mut l = vec![PathBuf::from(&pf).join("Minecraft Launcher/MinecraftLauncher.exe")]; for d in b'C'..=b'H' { l.push(format!("{}:/XboxGames/Minecraft Launcher/Content/Minecraft.exe", d as char).into()); } for m in super::game::near() { l.push(m.join("minecraft.exe")); } l.into_iter().find(|p| p.exists()) }
#[cfg(not(windows))] pub fn find() -> Option<PathBuf> { let h = PathBuf::from(std::env::var("HOME").unwrap_or_default()); [PathBuf::from("/Applications"), h.join("Applications")].into_iter().chain(super::game::near()).map(|d| d.join("Minecraft.app/Contents/MacOS/launcher")).find(|p| p.exists()) }
pub fn open(p: &Paths, name: &str, ver: &str, java: &str, jvm: &str) -> Res<()> {
    let exe = find().ok_or("Не нашёл официальный лаунчер Minecraft. Поставь его с minecraft.net")?; let f = p.mc.join("launcher_profiles.json"); let mut v = json_or(&f); let mut q = json!({ "name": name, "type": "custom", "gameDir": p.game.to_string_lossy(), "lastVersionId": ver, "javaArgs": jvm, "lastUsed": iso(epoch()), "created": iso(epoch()), "icon": "Crafting_Table" }); if !java.is_empty() { q["javaDir"] = json!(java); } if !v["profiles"].is_object() { v["profiles"] = json!({}); } v["profiles"]["kents"] = q; quit(&mut v); if v["version"].is_null() { v["version"] = json!(3); } save(&f, serde_json::to_vec_pretty(&v).unwrap().as_slice())?;
    Command::new(exe).arg("--workDir").arg(&p.mc).spawn().map(|_| ()).map_err(|_| "Официальный лаунчер не открылся".into())
}
// лаунчер Minecraft закрывается сам, когда игра запустилась
fn quit(v: &mut Value) { if !v["settings"].is_object() { v["settings"] = json!({}); } v["settings"]["keepLauncherOpen"] = json!(false); }
#[cfg(test)] mod t { use super::*; #[test] fn closes_after_start() { let mut v = json!({ "settings": { "keepLauncherOpen": true, "soundOn": false } }); quit(&mut v); assert_eq!(v["settings"], json!({ "keepLauncherOpen": false, "soundOn": false })); let mut v = json!({}); quit(&mut v); assert_eq!(v["settings"]["keepLauncherOpen"], json!(false)); } }
fn json_or(f: &std::path::Path) -> Value { json(f).filter(|v| v.is_object()).unwrap_or(json!({})) }
pub fn iso(t: i64) -> String { let (d, s) = (t.div_euclid(86400), t.rem_euclid(86400)); let (y, m, d) = date(d); format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.000Z", s / 3600, s / 60 % 60, s % 60) }
pub fn date(z: i64) -> (i64, i64, i64) { let z = z + 719468; let e = z.div_euclid(146097); let d = z.rem_euclid(146097); let y = (d - d / 1460 + d / 36524 - d / 146096) / 365; let q = d - (365 * y + y / 4 - y / 100); let m = (5 * q + 2) / 153; let dd = q - (153 * m + 2) / 5 + 1; let mm = if m < 10 { m + 3 } else { m - 9 }; (y + e * 400 + (mm <= 2) as i64, mm, dd) }
