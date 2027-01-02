// Эмоции и танцы из мода Emotecraft: те же файлы, что лежат в сборке (папка emotes), и тот же счёт кадров, что в игре.
use crate::math::*;
use serde_json::Value;
use std::{collections::HashMap, fs, path::{Path, PathBuf}, sync::{Arc, Mutex}};
pub type Q4 = [f32; 4];
pub fn qmul(a: Q4, b: Q4) -> Q4 { [a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1], a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0], a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3], a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]] }
pub fn qrot(q: Q4, v: V3) -> V3 { let u = [q[0], q[1], q[2]]; let t = scale(cross(u, v), 2.0); add(mad(v, t, q[3]), cross(u, t)) }
pub fn qax(i: usize, a: f32) -> Q4 { let (s, c) = (a * 0.5).sin_cos(); let mut q = [0.0, 0.0, 0.0, c]; q[i] = s; q }
// порядок поворотов как у частей модели в игре: наклон, поворот, крен
pub fn euler(p: f32, y: f32, r: f32) -> Q4 { qmul(qax(2, r), qmul(qax(1, y), qax(0, p))) }
pub fn qmix(a: Q4, b: Q4, t: f32) -> Q4 { let s = if (0..4).map(|i| a[i] * b[i]).sum::<f32>() < 0.0 { -1.0 } else { 1.0 }; let q: Q4 = std::array::from_fn(|i| a[i] * (1.0 - t) + b[i] * s * t); let l = q.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6); q.map(|v| v / l) }

// место в пикселях от шеи (y вниз, z назад), поворот, сгиб в локте, колене или пояснице
#[derive(Clone, Copy, Debug, PartialEq)] pub struct Bone { pub p: V3, pub q: Q4, pub bend: f32 }
pub const HEAD: usize = 0; pub const ALL: usize = 1; pub const RA: usize = 2; pub const LA: usize = 3; pub const RL: usize = 4; pub const LL: usize = 5; pub const CHEST: usize = 6;
// ALL двигает всего человека и меряется в блоках, CHEST только туловище
pub type Pose = [Bone; 7];
const AT: [V3; 7] = [[0.0; 3], [0.0; 3], [-5.0, 2.0, 0.0], [5.0, 2.0, 0.0], [-1.9, 12.0, 0.1], [1.9, 12.0, 0.1], [0.0; 3]];
pub fn stand() -> Pose { AT.map(|p| Bone { p, q: [0.0, 0.0, 0.0, 1.0], bend: 0.0 }) }
pub fn blend(a: &Pose, b: &Pose, t: f32) -> Pose { std::array::from_fn(|i| Bone { p: mix3(a[i].p, b[i].p, t), q: qmix(a[i].q, b[i].q, t), bend: mix(a[i].bend, b[i].bend, t) }) }

#[derive(Clone, Copy)] struct Key { t: f32, v: f32, e: Ease }
#[derive(Clone, Copy, PartialEq, Debug)] enum Ease { Line, Hold, Pow(u8, i32), Sine(u8), Expo(u8), Circ(u8), Back(u8) }
impl Ease {
    // вид: 0 разгон, 1 торможение, 2 и то и другое
    fn read(s: &str) -> Ease { let s = s.to_uppercase(); let s = s.strip_prefix("EASE").unwrap_or(&s); let (k, r) = if let Some(r) = s.strip_prefix("INOUT") { (2, r) } else if let Some(r) = s.strip_prefix("IN") { (0, r) } else if let Some(r) = s.strip_prefix("OUT") { (1, r) } else { (2, s) };
        match r { "CONSTANT" => Ease::Hold, "QUAD" => Ease::Pow(k, 2), "CUBIC" => Ease::Pow(k, 3), "QUART" => Ease::Pow(k, 4), "QUINT" => Ease::Pow(k, 5), "SINE" => Ease::Sine(k), "EXPO" => Ease::Expo(k), "CIRC" => Ease::Circ(k), "BACK" => Ease::Back(k), _ => Ease::Line } }
    fn at(self, x: f32) -> f32 { let x = sat(x); let go = |k: u8, f: &dyn Fn(f32) -> f32| match k { 0 => f(x), 1 => 1.0 - f(1.0 - x), _ => if x < 0.5 { f(x * 2.0) / 2.0 } else { 1.0 - f(2.0 - x * 2.0) / 2.0 } };
        match self { Ease::Line => x, Ease::Hold => 0.0, Ease::Pow(k, n) => go(k, &|x| x.powi(n)), Ease::Sine(k) => go(k, &|x| 1.0 - (x * std::f32::consts::FRAC_PI_2).cos()), Ease::Expo(k) => go(k, &|x| if x <= 0.0 { 0.0 } else { 2f32.powf(10.0 * x - 10.0) }), Ease::Circ(k) => go(k, &|x| 1.0 - (1.0 - x * x).max(0.0).sqrt()), Ease::Back(k) => go(k, &|x| 2.70158 * x * x * x - 1.70158 * x * x) } }
}
// дорожки: часть тела на семь чисел (место, три поворота, сгиб)
pub struct Emote { begin: f32, end: f32, stop: f32, pub round: bool, ret: f32, tr: Vec<Vec<Key>> }
impl Emote {
    pub fn read(b: &[u8]) -> Option<Emote> {
        let v: Value = serde_json::from_slice(b).ok()?; let e = v.get("emote")?; let n = |k: &str| e.get(k).and_then(Value::as_f64).map(|x| x as f32); let yes = |k: &str| match e.get(k) { Some(Value::Bool(b)) => Some(*b), Some(Value::String(s)) => Some(s == "true"), _ => None };
        let end = n("endTick")?.max(1.0); let deg = if yes("degrees").unwrap_or(true) { RAD } else { 1.0 }; let mut tr: Vec<Vec<Key>> = (0..42).map(|_| vec![]).collect();
        for m in e.get("moves")?.as_array()? { let Some(t) = m.get("tick").and_then(Value::as_f64) else { continue }; let ez = Ease::read(m.get("easing").and_then(Value::as_str).unwrap_or("linear")); let turn = m.get("turn").and_then(Value::as_f64).unwrap_or(0.0) as f32;
            for (i, names) in [&["head"][..], &["torso", "body"], &["rightArm"], &["leftArm"], &["rightLeg"], &["leftLeg"]].iter().enumerate() { let Some(p) = names.iter().find_map(|k| m.get(*k)) else { continue };
                for (c, k) in ["x", "y", "z", "pitch", "yaw", "roll", "bend"].iter().enumerate() { let Some(x) = p.get(*k).and_then(Value::as_f64) else { continue }; let x = x as f32; if !x.is_finite() { continue; } tr[i * 7 + c].push(Key { t: t as f32, v: if c > 2 { x * deg + if c < 6 { turn * std::f32::consts::TAU } else { 0.0 } } else { x }, e: ez }); } } }
        for t in &mut tr { t.sort_by(|a, b| a.t.total_cmp(&b.t)); } let round = yes("isLoop").unwrap_or(false); Some(Emote { begin: n("beginTick").unwrap_or(0.0), end, stop: n("stopTick").unwrap_or(0.0).max(end + 3.0), round, ret: n("returnTick").unwrap_or(0.0).clamp(0.0, end), tr })
    }
    // сколько секунд идёт эмоция, None: пока не надоест
    pub fn long(&self) -> Option<f32> { (!self.round).then_some(self.stop / 20.0) }
    pub fn pose(&self, secs: f32) -> Pose { let mut t = secs.max(0.0) * 20.0; let l = self.end - self.ret + 1.0; let mut again = false; if self.round && t >= self.end + 1.0 { again = true; t = self.ret + (t - self.ret).rem_euclid(l); } let base = stand(); std::array::from_fn(|i| if i == CHEST { base[i] } else { let g = |c: usize, d: f32| self.value(&self.tr[i * 7 + c], d, t, again, l); let p = base[i].p; Bone { p: [g(0, p[0]), g(1, p[1]), g(2, p[2])], q: euler(g(3, 0.0), g(4, 0.0), g(5, 0.0)), bend: g(6, 0.0) } }) }
    fn value(&self, k: &[Key], d: f32, t: f32, again: bool, l: f32) -> f32 {
        if k.is_empty() { return d; } let n = k.partition_point(|q| q.t <= t); let line = Ease::Line; let start = Key { t: if t < self.begin { 0.0 } else { self.begin }, v: d, e: line };
        let mut a = if n > 0 { k[n - 1] } else { start }; let mut b = k.get(n).copied();
        if self.round { if again && (n == 0 || a.t < self.ret) { let m = k.partition_point(|q| q.t <= self.end); if m > 0 { a = k[m - 1]; } } if b.is_none_or(|b| b.t > self.end) { b = k.iter().find(|q| q.t >= self.ret).copied().or(Some(a)); } }
        let mut b = b.unwrap_or(if t <= self.end { Key { t: self.end, v: a.v, e: line } } else { a = Key { t: self.end.max(a.t), ..a }; Key { t: self.stop, v: d, e: line } });
        if a.t >= b.t { if !self.round { return b.v; } if t < a.t { a.t -= l; } else { b.t += l; } } if b.t <= a.t { return a.v; } mix(a.v, b.v, a.e.at((t - a.t) / (b.t - a.t)))
    }
}

// ---------- список из сборки ----------
#[derive(Clone, Debug, PartialEq)] pub struct Item { pub id: String, pub name: String, pub tags: Vec<String>, low: String }
// первая страница кольца и две следующие: самое хайповое
pub const HYPE: [&str; 24] = ["Floss", "Get Griddy", "Fortnite Dance", "Skibidi", "Rickroll", "Gangnam style1", "Slick Back", "Dab", "Popular Vibe", "Hype", "Moonwalk", "WednesdayDance", "Kazotsky Kick", "Lezginka", "Tverk", "Seven", "Ankha Dance", "Jumpstyle", "Shuffle", "Rasputin", "Helltaker", "Caramel", "Boogie down", "Diskomania"];
pub const TABS: [&str; 7] = ["Хайп", "Танцы", "Походки", "Герои", "Ужасы", "Бой", "Прочее"];
fn plain(s: &str) -> String { let mut o = String::new(); let mut c = s.chars(); while let Some(q) = c.next() { if q == '§' { c.next(); } else { o.push(q); } } o.split_whitespace().collect::<Vec<_>>().join(" ") }
// «Дефолт §1(§9Танец§1)» -> имя и разделы. Сторона и номер варианта остаются в имени: иначе их не различить
fn split(s: &str) -> (String, Vec<String>) { let s = plain(s); let (mut n, mut tags, mut r) = (String::new(), vec![], &s[..]); while let Some(a) = r.find('(') { let Some(b) = r[a..].find(')') else { break }; n += &r[..a]; let t = r[a + 1..a + b].trim(); if let Some(v) = t.strip_suffix("Вариант") { n += v.trim(); n += " "; } else if t.contains("сторона") || t.contains("рука") || t.contains("партнёр") { n += &t.to_lowercase(); n += " "; } else { tags.push(t.to_string()); } r = &r[a + b + 1..]; } n += r; (n.split_whitespace().collect::<Vec<_>>().join(" "), tags) }
fn item(id: &str, head: &str) -> Item { let get = || { let a = head.find("\"name\"")?; let r = head[a + 6..].trim_start().strip_prefix(':')?.trim_start(); let r = if r.starts_with('{') { let b = r.find("\"fallback\"")?; r[b + 10..].trim_start().strip_prefix(':')?.trim_start() } else { r }; let mut e = 1; let b = r.as_bytes(); if b.first() != Some(&b'"') { return None; } while *b.get(e)? != b'"' { e += if b[e] == b'\\' { 2 } else { 1 }; } serde_json::from_str::<String>(&r[..e + 1]).ok() };
    let (mut name, tags) = split(&get().unwrap_or_default()); if name.is_empty() { name = id.trim_start_matches("SPE_").replace('_', " "); } Item { id: id.into(), low: format!("{} {}", name.to_lowercase().replace('ё', "е"), id.to_lowercase()), name, tags } }
impl Item {
    pub fn tab(&self, t: usize) -> bool { let has = |l: &[&str]| self.tags.iter().any(|t| l.iter().any(|q| t.to_lowercase().contains(q))); let (dance, walk, scare, fight) = (has(&["танец"]), has(&["передвижение"]), has(&["кошмар"]), has(&["ксэпсп"])); match t { 0 => HYPE.iter().any(|h| self.id.strip_prefix("SPE_") == Some(h)), 1 => dance, 2 => walk, 4 => scare, 5 => fight, 3 => !self.tags.is_empty() && !has(&["спорт", "природа", "парная", "новый год"]) && (has(&["вселенная"]) || !(dance || walk || scare || fight)), _ => !(dance || walk || scare || fight || self.tab(3)) } }
    pub fn fits(&self, q: &str) -> bool { let q = q.to_lowercase().replace('ё', "е"); q.split_whitespace().all(|w| self.low.contains(w)) }
}
pub fn list(dir: &Path) -> Vec<Item> {
    use std::io::Read; let Ok(d) = fs::read_dir(dir) else { return vec![] }; let mut l: Vec<Item> = d.flatten().filter_map(|e| { let p = e.path(); if p.extension()? != "json" { return None; } let id = p.file_stem()?.to_str()?.to_string(); let mut b = vec![]; fs::File::open(&p).ok()?.take(1500).read_to_end(&mut b).ok()?; Some(item(&id, &String::from_utf8_lossy(&b))) }).collect();
    let place = |i: &Item| HYPE.iter().position(|h| i.id.strip_prefix("SPE_") == Some(h)).unwrap_or(99); l.sort_by(|a, b| place(a).cmp(&place(b)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))); l
}
// уже прочитанные эмоции. None: файл есть, но не читается
static READY: Mutex<Option<HashMap<String, Option<Arc<Emote>>>>> = Mutex::new(None);
pub use crate::core::util::emo_ok as safe;
fn path(dir: &Path, id: &str) -> Option<PathBuf> { safe(id).then(|| dir.join(format!("{id}.json"))) }
pub fn get(dir: &Path, id: &str) -> Option<Arc<Emote>> { if let Some(e) = READY.lock().unwrap().get_or_insert_default().get(id) { return e.clone(); } let p = path(dir, id)?; let b = fs::read(p).ok()?; let e = Emote::read(&b).map(Arc::new); READY.lock().unwrap().get_or_insert_default().insert(id.into(), e.clone()); e }

#[cfg(test)] mod t { use super::*;
    const E: &str = r#"{"name":{"translate":"x","fallback":"Дефолт §1(§9Танец§1) §8(2 Вариант)"},"emote":{"isLoop":"true","returnTick":10,"beginTick":0,"endTick":20,"stopTick":25,"degrees":false,"moves":[{"tick":0,"easing":"LINEAR","turn":0,"rightArm":{"pitch":0.0}},{"tick":10,"easing":"LINEAR","turn":0,"rightArm":{"pitch":-1.0}},{"tick":20,"easing":"EASEINOUTQUAD","turn":0,"rightArm":{"pitch":-2.0}},{"tick":5,"easing":"CONSTANT","turn":0,"torso":{"y":0.5}}]}}"#;
    fn pitch(e: &Emote, t: f32) -> f32 { let q = e.pose(t / 20.0)[RA].q; 2.0 * q[0].atan2(q[3]) }
    #[test] fn keys_and_loop() { let e = Emote::read(E.as_bytes()).unwrap(); assert!(e.round && e.long().is_none()); for (t, v) in [(0.0, 0.0), (5.0, -0.5), (10.0, -1.0), (15.0, -1.5), (20.0, -2.0), (20.5, -1.5), (21.0, -1.0), (26.0, -1.5), (32.0, -1.0)] { assert!((pitch(&e, t) - v).abs() < 1e-3, "{t}: {} а надо {v}", pitch(&e, t)); } assert!((e.pose(0.1)[ALL].p[1] - 0.2).abs() < 1e-5); assert_eq!(e.pose(0.5)[ALL].p[1], 0.5); assert_eq!(e.pose(0.0)[LL], stand()[LL]); }
    #[test] fn once_ends_standing() { let e = Emote::read(E.replace("\"true\"", "\"false\"").as_bytes()).unwrap(); assert_eq!(e.long(), Some(1.25)); assert!((pitch(&e, 20.0) + 2.0).abs() < 1e-3); assert!(pitch(&e, 25.0).abs() < 1e-3); assert!(Emote::read(b"{}").is_none()); }
    #[test] fn names_and_tabs() { let i = item("SPE_Fortnite Dance", E); assert_eq!((i.name.as_str(), i.tags.len()), ("Дефолт 2", 1)); assert!(i.tab(0) && i.tab(1) && !i.tab(6)); assert!(i.fits("деф") && i.fits("fort") && !i.fits("флосс")); assert_eq!(item("SPE_Some_thing", "{").name, "Some thing"); assert!(!safe("../x") && !safe("") && safe("SPE_Floss")); }
    // все эмоции сборки читаются и не улетают. Запускать с EMOTES=папка
    #[test] #[ignore] fn whole_pack() {
        let dir = PathBuf::from(std::env::var("EMOTES").unwrap()); let l = list(&dir); println!("всего {}", l.len()); let n = l.iter().filter(|i| i.tab(0)).count(); println!("хайп {n}"); for t in 0..7 { println!("{}: {}", TABS[t], l.iter().filter(|i| i.tab(t)).count()); } assert_eq!(n, HYPE.len());
        let bad = Mutex::new(vec![]); std::thread::scope(|s| for c in l.chunks(l.len() / 4 + 1) { let (bad, dir) = (&bad, &dir); s.spawn(move || for i in c { let Some(e) = fs::read(path(dir, &i.id).unwrap()).ok().and_then(|b| Emote::read(&b)) else { bad.lock().unwrap().push(format!("{}: не читается", i.id)); continue }; let end = e.stop / 20.0; let mut far = 0f32; let mut ok = true; for k in 0..60 { let p = e.pose(end * k as f32 / 50.0); for (j, b) in p.iter().enumerate() { ok &= b.q.iter().chain(&b.p).all(|v| v.is_finite()) && b.bend.is_finite(); if j == ALL { far = far.max(len(b.p)); } } } if !ok || far > 4.0 { bad.lock().unwrap().push(format!("{} {}: {} уходит на {far:.1}", i.id, i.name, if ok { "" } else { "NaN" })); } }); });
        let b = bad.into_inner().unwrap(); println!("{}", b.join("\n")); assert!(!b.iter().any(|s| s.contains("NaN") || s.contains("не чит")));
    }
    #[test] fn turns() { let v = qrot(euler(0.0, 0.0, 1.0), [0.0, 1.0, 0.0]); assert!((v[0] + 1f32.sin()).abs() < 1e-5); let v = qrot(euler(0.3, 0.0, 0.0), [0.0, 1.0, 0.0]); assert!((v[2] - 0.3f32.sin()).abs() < 1e-5); let s = stand(); assert_eq!(blend(&s, &s, 0.5), s); }
}
