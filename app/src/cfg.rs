// Настройки лаунчера: обычный json рядом с игрой.
use crate::core::util::{json, save};
use serde_json::{json, Map, Value};
use std::{collections::BTreeMap, path::Path};
pub trait J: Sized { fn put(&self) -> Value; fn get(v: &Value) -> Option<Self>; }
macro_rules! num { ($($t:ty)*) => { $(impl J for $t { fn put(&self) -> Value { json!(self) } fn get(v: &Value) -> Option<$t> { v.as_f64().map(|x| x as $t) } })* }; }
num!(u8 u32 i32 i64 f32 f64);
impl J for bool { fn put(&self) -> Value { json!(self) } fn get(v: &Value) -> Option<bool> { v.as_bool() } }
impl J for String { fn put(&self) -> Value { json!(self) } fn get(v: &Value) -> Option<String> { v.as_str().map(|s| s.into()) } }
impl<T: J> J for Vec<T> { fn put(&self) -> Value { Value::Array(self.iter().map(|x| x.put()).collect()) } fn get(v: &Value) -> Option<Vec<T>> { Some(v.as_array()?.iter().filter_map(T::get).collect()) } }
impl<T: J> J for BTreeMap<String, T> { fn put(&self) -> Value { Value::Object(self.iter().map(|(k, v)| (k.clone(), v.put())).collect()) } fn get(v: &Value) -> Option<Self> { Some(v.as_object()?.iter().filter_map(|(k, v)| Some((k.clone(), T::get(v)?))).collect()) } }
macro_rules! cfg { ($n:ident { $($f:ident: $t:ty = $d:expr,)* }) => {
    #[derive(Clone)] pub struct $n { $(pub $f: $t),* } impl Default for $n { fn default() -> $n { $n { $($f: $d),* } } }
    impl J for $n { fn put(&self) -> Value { let mut m = Map::new(); $(m.insert(stringify!($f).into(), self.$f.put());)* Value::Object(m) } fn get(v: &Value) -> Option<$n> { if !v.is_object() { return None; } let d = $n::default(); Some($n { $($f: J::get(&v[stringify!($f)]).unwrap_or(d.$f)),* }) } }
} }
// чего нет в общей сборке, хотя у того, кто её ведёт, оно стоит
pub const HIDE: &str = "advanced-xray minebot";
cfg!(Owner { root: String = String::new(), base: String = String::new(), ms: String = String::new(), map: String = String::new(), repo: String = String::new(), name: String = "promiscuity".into(), server: String = String::new(), kents: String = String::new(), hide: String = HIDE.into(), title: String = String::new(), text: String = String::new(), src: String = String::new(), at: String = String::new(), });
// эти настройки ведёт панель, лаунчер их только читает
impl Owner {
    pub fn load(home: &Path) -> Owner { json(&home.join("owner.json")).and_then(|v| Owner::get(&v)).unwrap_or_default() }
    pub fn save(&self, home: &Path) { let _ = save(&home.join("owner.json"), &serde_json::to_vec_pretty(&self.put()).unwrap_or_default()); }
    pub fn is(home: &Path) -> bool { home.join("owner.json").exists() }
}
cfg!(Cfg {
    me: String = String::new(), via: String = String::new(), seen: Vec<String> = vec!["island".into()], n: u32 = 0, pl: String = "island".into(), // кто я, какие места открыты
    q: u8 = 0, gpu: String = String::new(), bg: u8 = 0, wbg: u8 = 0, opx: bool = false, pic: String = String::new(), snd: bool = true, // лаунчер: качество, фон (0 живой, 1 спокойный, 2 стоп-кадр, 3 своя картинка), звуки
    ram: f32 = 6.0, w: u32 = 1280, h: u32 = 720, full: bool = false, java: String = String::new(), jvm: String = String::new(), after: u8 = 0, join: bool = false, // игра
    upd: u8 = 0, every: u8 = 1, own: bool = true, src: String = String::new(), server: String = String::new(), root: String = String::new(), // обновления: 0 сам, 1 спросить, 2 выключено
    rec: u32 = 0, last: i64 = 0, read: i64 = 0, load: f32 = 0.0, mins: f64 = 0.0, fog: f64 = 0.0, went: i64 = 0, met: BTreeMap<String, i64> = BTreeMap::new(), x: i32 = 0, y: i32 = 0, ww: i32 = 0, wh: i32 = 0, zoom: bool = false,
});
impl Cfg {
    pub fn load(home: &Path) -> Cfg { json(&home.join("settings.json")).and_then(|v| Cfg::get(&v)).unwrap_or_default().sane() }
    // руками в файле можно написать что угодно, лаунчер от этого падать не должен
    fn sane(mut self) -> Cfg { if !self.ram.is_finite() { self.ram = 6.0; } self.ram = self.ram.clamp(2.0, 32.0); self.w = self.w.clamp(320, 8192); self.h = self.h.clamp(240, 8192); self.q = self.q.min(1); self.bg = self.bg.min(3); self.wbg = self.wbg.min(2); self.after = self.after.min(2); self.upd = self.upd.min(2); self.every = self.every.min(2); if !self.seen.iter().any(|s| s == "island") { self.seen.push("island".into()); } self }
    pub fn save(&self, home: &Path) { let _ = save(&home.join("settings.json"), &serde_json::to_vec_pretty(&self.put()).unwrap_or_default()); }
}
#[cfg(test)] mod t { use super::*;
    #[test] fn settings_roundtrip_and_garbage() { let mut c = Cfg::default(); c.me = "ник".into(); c.ram = 7.5; c.met.insert("a".into(), 5); let d = Cfg::get(&c.put()).unwrap(); assert_eq!((d.me.as_str(), d.ram, d.met["a"]), ("ник", 7.5, 5)); let g = Cfg::get(&json!({ "ram": 9999, "bg": 77, "me": 5, "seen": [], "w": -4 })).unwrap().sane(); assert_eq!((g.ram, g.bg, g.w, g.me.as_str()), (32.0, 3, 320, "")); assert!(g.seen.len() == 1); }
}
