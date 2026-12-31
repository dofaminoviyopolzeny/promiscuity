// Вход. Пароль никуда не сохраняется: на диске лежит только токен: на Windows он зашифрован, на Mac закрыт для других пользователей.
use super::util::*;
use serde_json::{json, Value};
use std::path::Path;
#[derive(Clone, Default, Debug)] pub struct Acc { pub via: String, pub name: String, pub uuid: String, pub token: String, pub refresh: String, pub till: i64, pub client: String }
// номер приложения у Microsoft: появится, когда его зарегистрируют и Mojang одобрит. Вписан сюда или пришёл со сборкой, тогда лаунчер обновлять не надо
const MS: &str = include_str!("../../data/msid.txt");
static GOT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
pub fn ms_ok(s: &str) -> bool { s.len() == 36 && s.bytes().enumerate().all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() }) }
pub fn learn(pack: &Value) { let s = st(pack, "ms").trim(); if ms_ok(s) { *GOT.lock().unwrap() = s.into(); } }
fn ms_id() -> String { let g = GOT.lock().unwrap(); if g.is_empty() { MS.trim().into() } else { g.clone() } }
pub fn ms_ready() -> bool { ms_ok(&ms_id()) }
pub fn load(p: &Path) -> Option<Acc> { let v: Value = serde_json::from_slice(&seal(&std::fs::read(p).ok()?, true)?).ok()?; Some(Acc { via: st(&v, "via").into(), name: st(&v, "name").into(), uuid: st(&v, "uuid").into(), token: st(&v, "token").into(), refresh: st(&v, "refresh").into(), till: nu(&v, "till") as i64, client: st(&v, "client").into() }) }
pub fn store(p: &Path, a: &Acc) -> Res<()> { save_key(p, &seal(json!({ "via": a.via, "name": a.name, "uuid": a.uuid, "token": a.token, "refresh": a.refresh, "till": a.till, "client": a.client }).to_string().as_bytes(), false).ok_or("Не вышло сохранить вход")?) }
pub fn nick_ok(s: &str) -> bool { (3..=16).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') }
// без аккаунта: номер игрока считается из ника так же, как это делает сервер
pub fn offline(n: &str) -> Acc { let mut h = Hash::new(5); h.add(format!("OfflinePlayer:{n}").as_bytes()); let mut b = h.raw(16); b[6] = b[6] & 0x0f | 0x30; b[8] = b[8] & 0x3f | 0x80; Acc { via: "nick".into(), name: n.into(), uuid: b.iter().map(|b| format!("{b:02x}")).collect(), token: "0".into(), ..Default::default() } }
fn token() -> String { let mut b = [0u8; 16]; random(&mut b); b.iter().map(|b| format!("{b:02x}")).collect() }
const J: [(&str, &str); 2] = [("Content-Type", "application/json"), ("Accept", "application/json")];
// ---------- ely.by ----------
pub fn ely(login: &str, pass: &str) -> Res<Acc> {
    let client = token(); let (c, v) = ask("POST", "https://authserver.ely.by/auth/authenticate", &J, json!({ "username": login, "password": pass, "clientToken": client, "requestUser": true }).to_string().as_bytes())?; if c != 200 { let m = st(&v, "errorMessage"); return Err(if m.contains("two factor") { "Включена двойная защита: допиши к паролю двоеточие и код".into() } else if c == 401 || c == 403 { "Логин или пароль не подошли".into() } else { format!("ely.by ответил {c}") }); }
    let p = &v["selectedProfile"]; Ok(Acc { via: "ely".into(), name: st(p, "name").into(), uuid: st(p, "id").into(), token: st(&v, "accessToken").into(), client, ..Default::default() })
}
// ---------- Microsoft: код с экрана вводится на их сайте, пароль лаунчер не видит ----------
#[derive(Clone)] pub struct Code { pub user: String, pub url: String, pub dev: String, pub every: u64, pub till: i64 }
const FORM: [(&str, &str); 1] = [("Content-Type", "application/x-www-form-urlencoded")]; const LIVE: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
pub fn ms_code() -> Res<Code> { let (c, v) = ask("POST", &format!("{LIVE}/devicecode"), &FORM, format!("client_id={}&scope={}", ms_id(), enc("XboxLive.signin offline_access")).as_bytes())?; if c != 200 { return Err("Microsoft не дал код".into()); } Ok(Code { user: st(&v, "user_code").into(), url: st(&v, "verification_uri").into(), dev: st(&v, "device_code").into(), every: nu(&v, "interval").max(3.0) as u64, till: epoch() + nu(&v, "expires_in") as i64 }) }
// None: человек ещё не ввёл код
pub fn ms_poll(c: &Code) -> Res<Option<Acc>> { if epoch() > c.till { return Err("Код протух, возьми новый".into()); } let (s, v) = ask("POST", &format!("{LIVE}/token"), &FORM, format!("grant_type={}&client_id={}&device_code={}", enc("urn:ietf:params:oauth:grant-type:device_code"), ms_id(), enc(&c.dev)).as_bytes())?; if s == 200 { return xbox(&v).map(Some); } match st(&v, "error") { "authorization_pending" | "slow_down" => Ok(None), "authorization_declined" => Err("Вход отменили".into()), _ => Err("Microsoft не пустил".into()) } }
fn xbox(t: &Value) -> Res<Acc> {
    let post = |u: &str, b: Value| ask("POST", u, &J, b.to_string().as_bytes()); let (c, x) = post("https://user.auth.xboxlive.com/user/authenticate", json!({ "Properties": { "AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={}", st(t, "access_token")) }, "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT" }))?; if c != 200 { return Err("Xbox не ответил".into()); }
    let (c, s) = post("https://xsts.auth.xboxlive.com/xsts/authorize", json!({ "Properties": { "SandboxId": "RETAIL", "UserTokens": [st(&x, "Token")] }, "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT" }))?; if c != 200 { return Err(match nu(&s, "XErr") as i64 { 2148916233 => "У аккаунта нет профиля Xbox, создай его", 2148916238 => "Детский аккаунт: нужна семья в Microsoft", _ => "Xbox не пустил" }.into()); }
    let uhs = s["DisplayClaims"]["xui"][0]["uhs"].as_str().unwrap_or(""); let (c, m) = post("https://api.minecraftservices.com/authentication/login_with_xbox", json!({ "identityToken": format!("XBL3.0 x={uhs};{}", st(&s, "Token")) }))?; if c != 200 { return Err("Mojang не пустил лаунчер".into()); }
    let tok = st(&m, "access_token"); let (c, p) = ask("GET", "https://api.minecraftservices.com/minecraft/profile", &[("Authorization", &format!("Bearer {tok}"))], &[])?; if c != 200 { return Err("На этом аккаунте нет Minecraft".into()); } Ok(Acc { via: "ms".into(), name: st(&p, "name").into(), uuid: st(&p, "id").into(), token: tok.into(), refresh: st(t, "refresh_token").into(), till: epoch() + nu(&m, "expires_in") as i64, client: String::new() })
}
// перед игрой: жив ли вход, и если нет, тихо обновить
pub fn fresh(a: &Acc) -> Res<Acc> {
    match a.via.as_str() {
        "ms" if a.till - 600 < epoch() => { let (c, v) = ask("POST", &format!("{LIVE}/token"), &FORM, format!("grant_type=refresh_token&client_id={}&refresh_token={}&scope={}", ms_id(), enc(&a.refresh), enc("XboxLive.signin offline_access")).as_bytes())?; if c != 200 { return Err("Вход устарел, зайди заново".into()); } xbox(&v) }
        "ely" => { let b = json!({ "accessToken": a.token, "clientToken": a.client }).to_string(); let (c, _) = ask("POST", "https://authserver.ely.by/auth/validate", &J, b.as_bytes())?; if c / 100 == 2 { return Ok(a.clone()); } let (c, v) = ask("POST", "https://authserver.ely.by/auth/refresh", &J, b.as_bytes())?; if c != 200 { return Err("Вход устарел, зайди заново".into()); } let mut n = a.clone(); n.token = st(&v, "accessToken").into(); Ok(n) }
        _ => Ok(a.clone())
    }
}
#[cfg(test)] mod t { use super::*; #[test] fn microsoft_number_comes_with_pack() { assert!(!ms_ok("") && !ms_ok(&"a".repeat(36)) && !ms_ok("00000000-0000-0000-0000-00000000000&")); learn(&json!({ "ms": "нет" })); assert_eq!(ms_id(), MS.trim()); learn(&json!({ "ms": "01234567-89ab-cdef-0123-456789abcdef" })); assert!(ms_ready()); } }
