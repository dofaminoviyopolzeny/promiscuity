// Слияние настроек. Три версии: как было в сборке, как сейчас у игрока, как стало в сборке.
// Правило одно: что игрок поменял сам, то и остаётся. Новое из сборки добавляется, убранное уходит.
use serde_json::Value;
use std::collections::{HashMap, HashSet};
struct Item { key: Option<String>, sect: String, text: String }
// строки вида «ключ = значение» с разделами [в скобках]. Списки на несколько строк держатся вместе
fn items(s: &str, sep: char) -> Vec<Item> {
    let mut o: Vec<Item> = vec![]; let mut sect = String::new(); let mut open = 0i32; let bal = |l: &str| { let (mut n, mut q) = (0, None); for c in l.chars() { match (q, c) { (None, '"' | '\'') => q = Some(c), (Some(a), b) if a == b => q = None, (None, '#') => break, (None, '[' | '{') => n += 1, (None, ']' | '}') => n -= 1, _ => {} } } n };
    for l in s.split_inclusive('\n') { let t = l.trim(); if open > 0 { let last = o.last_mut().unwrap(); last.text.push_str(l); open += bal(t); continue; }
        if sep == '=' && t.starts_with('[') && t.ends_with(']') { sect = t.into(); o.push(Item { key: None, sect: sect.clone(), text: l.into() }); continue; } let k = if t.starts_with(['#', '/', ';', '!']) { None } else { t.split_once(sep).map(|k| k.0.trim().to_string()).filter(|k| !k.is_empty()) }; if k.is_some() && sep == '=' { open = bal(t.split_once(sep).unwrap().1).max(0); } o.push(Item { key: k, sect: sect.clone(), text: l.into() }); } o
}
fn map(v: &[Item]) -> HashMap<(String, String), String> { v.iter().filter_map(|i| i.key.clone().map(|k| ((i.sect.clone(), k), i.text.trim().to_string()))).collect() }
fn lines(base: &str, mine: &str, new: &str, sep: char) -> String {
    let (b, m, n) = (items(base, sep), items(mine, sep), items(new, sep)); let (bm, mm) = (map(&b), map(&m)); let keys: HashSet<_> = map(&n).into_keys().collect(); let nl = if new.contains("\r\n") { "\r\n" } else { "\n" };
    let own: Vec<&Item> = m.iter().filter(|i| i.key.as_ref().is_some_and(|k| { let k = (i.sect.clone(), k.clone()); !keys.contains(&k) && !bm.contains_key(&k) })).collect(); let mut o = String::new(); let mut done: HashSet<String> = HashSet::new();
    let put = |o: &mut String, t: &str| { if !o.is_empty() && !o.ends_with('\n') { o.push_str(nl); } o.push_str(t.trim_end()); o.push_str(nl); }; let sects: Vec<String> = n.iter().map(|i| i.sect.clone()).collect();
    for (q, i) in n.iter().enumerate() { match &i.key { None => o.push_str(&i.text), Some(k) => { let k = (i.sect.clone(), k.clone()); match mm.get(&k) { Some(v) if bm.get(&k) != Some(v) => put(&mut o, v), _ => o.push_str(&i.text) } } }
        if sects.get(q + 1) != Some(&i.sect) && !sects[q + 1..].contains(&i.sect) { done.insert(i.sect.clone()); for x in own.iter().filter(|x| x.sect == i.sect) { put(&mut o, &x.text); } } }
    let mut last = String::new(); for x in own.iter().filter(|x| !done.contains(&x.sect)) { if x.sect != last { put(&mut o, &x.sect); last = x.sect.clone(); } put(&mut o, &x.text); } o
}
fn tree(b: Option<&Value>, m: &Value, n: Option<&Value>) -> Option<Value> { // None: ключа не должно быть
    if b == Some(m) { return n.cloned(); } match (b, m, n) { (b, Value::Object(mo), Some(Value::Object(no))) => { let e = serde_json::Map::new(); let bo = b.and_then(|b| b.as_object()).unwrap_or(&e); let mut o = serde_json::Map::new(); for (k, v) in no { match mo.get(k) { Some(mv) => { if let Some(r) = tree(bo.get(k), mv, Some(v)) { o.insert(k.clone(), r); } } None => if !bo.contains_key(k) || bo.get(k) != Some(v) { o.insert(k.clone(), v.clone()); } } } for (k, v) in mo { if !no.contains_key(k) { if let Some(r) = tree(bo.get(k), v, None) { o.insert(k.clone(), r); } } } Some(Value::Object(o)) } _ => Some(m.clone()) }
}
// None: слить нельзя, значит оставляем файл игрока как есть
pub fn merge(name: &str, base: &[u8], mine: &[u8], new: &[u8]) -> Option<Vec<u8>> {
    let e = name.rsplit('.').next().unwrap_or("").to_lowercase(); let s = |b| std::str::from_utf8(b).ok(); if mine == base { return Some(new.to_vec()); } let file = name.rsplit('/').next().unwrap_or(name);
    match e.as_str() { "txt" if file.starts_with("options") || file.ends_with("options.txt") => Some(lines(s(base)?, s(mine)?, s(new)?, ':').into_bytes()), "toml" | "properties" | "cfg" | "ini" | "conf" => { let (b, m, n) = (s(base)?, s(mine)?, s(new)?); if e == "cfg" && (n.contains(" {\n") || n.contains(" {\r\n")) { return None; } Some(lines(b, m, n, '=').into_bytes()) }
        "json" | "mcmeta" => { let p = |b| serde_json::from_slice::<Value>(b).ok(); serde_json::to_vec_pretty(&tree(Some(&p(base)?), &p(mine)?, Some(&p(new)?))?).ok() } _ => None }
}
#[cfg(test)] mod t { use super::*; fn m(n: &str, a: &str, b: &str, c: &str) -> String { String::from_utf8(merge(n, a.as_bytes(), b.as_bytes(), c.as_bytes()).unwrap()).unwrap() }
    #[test] fn options() { assert_eq!(m("options.txt", "fov:0\ngamma:1\nold:1\n", "fov:0.5\ngamma:1\nold:1\nmykey:7\n", "fov:0\ngamma:2\nnew:3\n"), "fov:0.5\ngamma:2\nnew:3\nmykey:7\n"); }
    #[test] fn toml() { assert_eq!(m("a.toml", "x = 1\n[a]\ny = 2\nz = [\n 1,\n 2\n]\n[b]\nq = 1\n", "x = 1\n[a]\ny = 5\nz = [\n 1,\n 2\n]\nmine = 1\n[b]\nq = 1\n[c]\nw = 1\n", "# note\nx = 9\n[a]\ny = 3\nz = [\n 7\n]\n[b]\nq = 2\n"), "# note\nx = 9\n[a]\ny = 5\nz = [\n 7\n]\nmine = 1\n[b]\nq = 2\n[c]\nw = 1\n"); }
    #[test] fn crlf_and_no_eol() { assert_eq!(m("a.properties", "a=1\r\nb=2", "a=3\r\nb=2", "a=1\r\nb=4\r\nc=5"), "a=3\r\nb=4\r\nc=5"); }
    #[test] fn json() { let r: Value = serde_json::from_str(&m("a.json", r#"{"a":1,"b":{"c":1,"d":2},"gone":1,"l":[1]}"#, r#"{"a":5,"b":{"c":1,"d":2,"my":3},"gone":1,"l":[1,2]}"#, r#"{"a":2,"b":{"c":9,"d":2},"new":4,"l":[3]}"#)).unwrap(); assert_eq!(r, serde_json::json!({"a":5,"b":{"c":9,"d":2,"my":3},"new":4,"l":[1,2]})); }
    #[test] fn removed_by_player_stays_removed() { let r: Value = serde_json::from_str(&m("a.json", r#"{"a":1,"b":2}"#, r#"{"b":2}"#, r#"{"a":1,"b":3}"#)).unwrap(); assert_eq!(r, serde_json::json!({"b":3})); }
    #[test] fn unknown_kept() { assert!(merge("a.snbt", b"1", b"2", b"3").is_none()); assert_eq!(merge("a.snbt", b"1", b"1", b"3").unwrap(), b"3"); }
}
