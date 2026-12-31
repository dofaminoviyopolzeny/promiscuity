// Моды, ресурспаки и шейдеры: что стоит, включить, выключить, убрать, добавить файлом или найти на Modrinth.
use super::util::*;
use serde_json::Value;
use std::{collections::HashSet, fs, path::{Path, PathBuf}, sync::atomic::AtomicBool};
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Kind { Mod, Pack, Shader }
impl Kind { pub const ALL: [Kind; 3] = [Kind::Mod, Kind::Pack, Kind::Shader]; pub fn dir(self) -> &'static str { match self { Kind::Mod => "mods", Kind::Pack => "resourcepacks", Kind::Shader => "shaderpacks" } } fn api(self) -> &'static str { match self { Kind::Mod => "mod", Kind::Pack => "resourcepack", Kind::Shader => "shader" } } fn loader(self) -> &'static str { match self { Kind::Mod => "[\"neoforge\"]", Kind::Pack => "[\"minecraft\"]", Kind::Shader => "[\"iris\",\"optifine\"]" } } }
#[derive(Clone, Default, Debug)] pub struct Info { pub id: String, pub name: String, pub version: String, pub logo: String }
// имя и версия мода лежат у него внутри
pub fn mod_info(p: &Path) -> Option<Info> {
    let mut z = zip(p)?; let t = z.read("META-INF/neoforge.mods.toml").or_else(|| z.read("META-INF/mods.toml"))?; let t = String::from_utf8_lossy(&t).into_owned(); let val = |l: &str| { let v = l.split_once('=').map_or("", |x| x.1).trim(); let q = v.chars().next().filter(|c| *c == '"' || *c == '\''); match q { Some(q) => v[1..].split(q).next().unwrap_or("").to_string(), None => v.split('#').next().unwrap_or("").trim().into() } };
    let (mut o, mut top, mut on, mut got) = (Info::default(), true, false, false); for l in t.lines() { let l = l.trim(); if l.starts_with('[') { top = false; on = l.replace(' ', "").starts_with("[[mods]]") && !got; got |= on; continue; } let k = l.split('=').next().unwrap_or("").trim().trim_matches('"'); if on { match k { "modId" => o.id = val(l), "displayName" => o.name = val(l), "version" => o.version = val(l), "logoFile" => o.logo = val(l), _ => {} } } else if top && k == "logoFile" { o.logo = val(l); } }
    if o.id.is_empty() { return None; } if o.version.contains("${") || o.version.is_empty() { let m = z.read("META-INF/MANIFEST.MF").map(|m| String::from_utf8_lossy(&m).into_owned()).unwrap_or_default(); o.version = m.lines().find_map(|l| l.strip_prefix("Implementation-Version:")).map(|v| v.trim().into()).unwrap_or_default(); } if o.name.is_empty() { o.name = o.id.clone(); } Some(o)
}
#[derive(Clone, Debug)] pub struct Item { pub kind: Kind, pub file: String, pub name: String, pub ver: String, pub on: bool, pub mine: bool, pub size: u64 }
pub fn clean(s: &str) -> String { let mut o = String::new(); let mut c = s.chars(); while let Some(x) = c.next() { if x == '§' { c.next(); } else { o.push(x); } } o.trim().into() }
fn options(root: &Path) -> Vec<String> { fs::read_to_string(root.join("options.txt")).unwrap_or_default().lines().map(String::from).collect() }
pub fn packs_on(root: &Path) -> Vec<String> { options(root).iter().find_map(|l| l.strip_prefix("resourcePacks:")).and_then(|l| serde_json::from_str(l).ok()).unwrap_or_default() }
fn iris(root: &Path) -> (bool, String) { let t = fs::read_to_string(root.join("config/iris.properties")).unwrap_or_default(); let g = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).unwrap_or("").to_string(); (g("enableShaders") == "true", unprop(&g("shaderPack"))) }
fn unprop(s: &str) -> String { let c: Vec<char> = s.chars().collect(); let (mut o, mut i) = (String::new(), 0); while i < c.len() { if c[i] == '\\' && i + 1 < c.len() { if c[i + 1] == 'u' && i + 5 < c.len() { if let Some(x) = u32::from_str_radix(&c[i + 2..i + 6].iter().collect::<String>(), 16).ok().and_then(char::from_u32) { o.push(x); } i += 6; continue; } o.push(c[i + 1]); i += 2; continue; } o.push(c[i]); i += 1; } o }
fn prop(s: &str) -> String { s.chars().map(|c| match c { '\\' => "\\\\".into(), '=' | ':' | '#' | '!' => format!("\\{c}"), c if !(' '..='~').contains(&c) => format!("\\u{:04X}", c as u32), c => c.to_string() }).collect() }
// ours: что пришло со сборкой
pub fn list(root: &Path, kind: Kind, ours: &HashSet<String>) -> Vec<Item> {
    let d = root.join(kind.dir()); let on = packs_on(root); let (sh, cur) = iris(root); let mut o = vec![]; let Ok(r) = fs::read_dir(&d) else { return o };
    for e in r.flatten() { let n = e.file_name().to_string_lossy().into_owned(); let Ok(m) = e.metadata() else { continue }; let l = n.to_lowercase(); let rel = |n: &str| format!("{}/{n}", kind.dir());
        match kind { Kind::Mod => { let real = n.strip_suffix(".disabled").unwrap_or(&n).to_string(); if !real.to_lowercase().ends_with(".jar") || m.is_dir() { continue; } let i = mod_info(&e.path()); o.push(Item { kind, name: i.as_ref().map_or_else(|| real.trim_end_matches(".jar").into(), |i| clean(&i.name)), ver: i.map(|i| i.version).unwrap_or_default(), on: real == n, mine: !ours.contains(&rel(&real)), size: m.len(), file: n }); }
            _ => { if !(l.ends_with(".zip") || m.is_dir()) || n.starts_with('_') { continue; } let key = format!("file/{n}"); let live = if kind == Kind::Pack { on.contains(&key) } else { sh && cur == n }; let dir = rel(&n); let mine = !ours.contains(&dir) && !(m.is_dir() && ours.iter().any(|o| o.starts_with(&format!("{dir}/")))); o.push(Item { kind, name: clean(n.trim_end_matches(".zip")), ver: String::new(), on: live, mine, size: m.len(), file: n }); } } }
    o.sort_by_key(|i| (!i.mine, i.name.to_lowercase())); o
}
pub fn toggle(root: &Path, i: &Item, on: bool) -> Res<()> {
    match i.kind {
        Kind::Mod => { let d = root.join("mods"); let base = i.file.strip_suffix(".disabled").unwrap_or(&i.file); let (a, b) = (d.join(&i.file), d.join(if on { base.into() } else { format!("{base}.disabled") })); if a == b { return Ok(()); } if b.exists() { return Err("Такой мод уже лежит рядом".into()); } fs::rename(a, b).map_err(io) }
        Kind::Pack => { let mut l = options(root); let key = format!("file/{}", i.file); let mut v = packs_on(root); v.retain(|x| *x != key); if on { v.push(key); } let s = format!("resourcePacks:{}", serde_json::to_string(&v).unwrap()); match l.iter_mut().find(|l| l.starts_with("resourcePacks:")) { Some(x) => *x = s, None => l.push(s) } save(&root.join("options.txt"), (l.join("\n") + "\n").as_bytes()) }
        Kind::Shader => { let p = root.join("config/iris.properties"); let mut l: Vec<String> = fs::read_to_string(&p).unwrap_or_default().lines().map(String::from).collect(); let mut set = |k: &str, v: String| { let s = format!("{k}={v}"); match l.iter_mut().find(|l| l.starts_with(&format!("{k}="))) { Some(x) => *x = s, None => l.push(s) } }; set("enableShaders", on.to_string()); if on { set("shaderPack", prop(&i.file)); } save(&p, (l.join("\n") + "\n").as_bytes()) }
    }
}
// в корзину, а не насовсем: передумал, достал обратно
pub use crate::os::trash;
pub fn remove(root: &Path, i: &Item) -> Res<()> { if i.kind != Kind::Mod { let _ = if i.on { toggle(root, i, false) } else { Ok(()) }; } trash(&root.join(i.kind.dir()).join(&i.file)) }
// что за файл кинули в окно
pub fn guess(p: &Path) -> Option<Kind> { let n = p.to_string_lossy().to_lowercase(); if n.ends_with(".jar") { return Some(Kind::Mod); } if !n.ends_with(".zip") { return None; } let z = zip(p)?; let has = |s: &str| z.names.keys().any(|k| k.starts_with(s)); if has("shaders/") { Some(Kind::Shader) } else if z.names.contains_key("pack.mcmeta") { Some(Kind::Pack) } else if z.names.keys().any(|k| k.split('/').nth(1) == Some("shaders")) { Some(Kind::Shader) } else { None } }
pub fn add(root: &Path, p: &Path) -> Res<Item> {
    let k = guess(p).ok_or("Это не мод, не пак и не шейдер")?; let n = p.file_name().ok_or("Странный файл")?.to_string_lossy().into_owned(); let to = root.join(k.dir()).join(&n); if to.exists() || root.join(k.dir()).join(format!("{n}.disabled")).exists() { return Err("Такой файл уже стоит".into()); } if k == Kind::Mod { let i = mod_info(p).ok_or("Этот мод не для NeoForge")?; same_id(root, &i.id)?; }
    fs::create_dir_all(to.parent().unwrap()).map_err(io)?; fs::copy(p, &to).map_err(io)?; let i = Item { kind: k, name: clean(n.trim_end_matches(".zip").trim_end_matches(".jar")), file: n, ver: String::new(), on: k == Kind::Mod, mine: true, size: 0 }; if k != Kind::Mod { toggle(root, &i, true)?; } Ok(i)
}
fn installed(root: &Path) -> Vec<(String, String)> { fs::read_dir(root.join("mods")).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".jar")).filter_map(|e| mod_info(&e.path()).map(|i| (i.id, i.name))).collect() }
fn same_id(root: &Path, id: &str) -> Res<()> { match installed(root).iter().find(|i| i.0 == id) { Some(i) => Err(format!("{} уже стоит", i.1)), None => Ok(()) } }
// ---------- Modrinth: открытый каталог, ключ не нужен ----------
#[derive(Clone, Debug)] pub struct Found { pub id: String, pub slug: String, pub name: String, pub text: String, pub icon: String, pub loads: u64, pub kind: Kind }
const API: &str = "https://api.modrinth.com/v2";
pub fn search(kind: Kind, q: &str, mc: &str, from: usize) -> Res<Vec<Found>> {
    let mut f = format!("[[\"project_type:{}\"],[\"versions:{mc}\"]", kind.api()); if kind == Kind::Mod { f += ",[\"categories:neoforge\"]"; } f += "]"; let v = get_json(&format!("{API}/search?limit=20&offset={from}&index={}&query={}&facets={}", if q.is_empty() { "downloads" } else { "relevance" }, enc(q), enc(&f)))?;
    Ok(arr(&v, "hits").iter().map(|h| Found { id: st(h, "project_id").into(), slug: st(h, "slug").into(), name: st(h, "title").into(), text: st(h, "description").into(), icon: st(h, "icon_url").into(), loads: nu(h, "downloads") as u64, kind }).collect())
}
pub fn page(f: &Found) -> String { format!("https://modrinth.com/{}/{}", f.kind.api(), f.slug) }
fn best(kind: Kind, id: &str, mc: &str) -> Res<Value> { let v = get_json(&format!("{API}/project/{id}/version?loaders={}&game_versions={}", enc(kind.loader()), enc(&format!("[\"{mc}\"]"))))?; let l = v.as_array().cloned().unwrap_or_default(); l.iter().find(|x| st(x, "version_type") == "release").or(l.first()).cloned().ok_or_else(|| "Под нашу версию игры такого нет".into()) }
// ставит вместе с тем, без чего мод не запустится. Вернёт, сколько всего файлов легло
pub fn install(root: &Path, f: &Found, mc: &str, stop: &AtomicBool) -> Res<usize> {
    let have: HashSet<String> = if f.kind == Kind::Mod { installed(root).into_iter().map(|i| i.0).collect() } else { HashSet::new() }; let mut todo = vec![(f.id.clone(), true)]; let mut seen = HashSet::new(); let mut n = 0; let tmp = root.join(".launcher/add"); fs::create_dir_all(&tmp).map_err(io)?; let mut done = vec![];
    while let Some((id, main)) = todo.pop() { if !seen.insert(id.clone()) || seen.len() > 30 { continue; } let v = best(f.kind, &id, mc)?; let fs_ = arr(&v, "files"); let x = fs_.iter().find(|x| x["primary"].as_bool() == Some(true)).or(fs_.first()).ok_or("У автора нет файла")?; let name = st(x, "filename").to_string(); if !super::pack::safe(&name) || name.contains('/') { return Err("Странное имя файла".into()); } let to = tmp.join(&name); fetch(st(x, "url"), &to, st(&x["hashes"], "sha1"), stop, &|_| {})?;
        if f.kind == Kind::Mod { match mod_info(&to) { Some(i) if have.contains(&i.id) => { let _ = fs::remove_file(&to); if main { return Err(format!("{} уже стоит", i.name)); } continue; } None if main => { let _ = fs::remove_file(&to); return Err("Этот мод не для NeoForge".into()); } _ => {} } for d in arr(&v, "dependencies") { if st(d, "dependency_type") == "required" && !st(d, "project_id").is_empty() { todo.push((st(d, "project_id").into(), false)); } } } done.push((to, name)); }
    fs::create_dir_all(root.join(f.kind.dir())).map_err(io)?; for (a, name) in done { let b = root.join(f.kind.dir()).join(&name); if b.exists() { let _ = fs::remove_file(a); continue; } fs::rename(a, &b).map_err(io)?; n += 1; if f.kind != Kind::Mod { toggle(root, &Item { kind: f.kind, file: name, name: String::new(), ver: String::new(), on: false, mine: true, size: 0 }, true)?; } } Ok(n)
}
// картинка мода для списка
pub fn logo(root: &Path, i: &Item) -> Option<Vec<u8>> { let p = root.join(i.kind.dir()).join(&i.file); if p.is_dir() { return fs::read(p.join("pack.png")).ok(); } let n = if i.kind == Kind::Mod { let l = mod_info(&p)?.logo; if l.is_empty() { return None; } l.trim_start_matches('/').to_string() } else { "pack.png".into() }; zip(&p)?.read(&n) }
pub fn dir_of(root: &Path, k: Kind) -> PathBuf { let d = root.join(k.dir()); let _ = fs::create_dir_all(&d); d }
