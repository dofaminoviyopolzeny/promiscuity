#![allow(dead_code)]
#![windows_subsystem = "windows"]
// Панель того, кто ведёт сборку: подключить GitHub, выложить сборку и сайт. Кентам она не нужна.
// Рядом с ней лежат promiscuity.exe, promiscuity-mac.zip и папка site: их она и выкладывает.
#[path = "../../app/src/core/mod.rs"] mod core; #[path = "../../app/src/os.rs"] mod os; #[path = "../../app/src/win.rs"] mod win; #[path = "../../app/src/ui.rs"] mod ui; #[path = "../../app/src/math.rs"] mod math; #[path = "../../app/src/mac.rs"] mod mac; #[path = "../../app/src/cfg.rs"] mod cfg; #[path = "../../app/src/ver.rs"] mod ver;
#[path = "../../app/src/skin.rs"] mod skin; #[path = "../../app/src/font.rs"] mod font; #[path = "../../app/src/img.rs"] mod img;
mod base; mod hub; mod release;
// общий код просит у лаунчера две мелочи, которых у панели нет
mod scene { use crate::math::V3; #[derive(Clone)] pub struct Body { pub skin: [V3; 2], pub hair: [V3; 2], pub shirt: [V3; 2], pub legs: [V3; 2], pub cape: V3, pub pack: u8, pub face: [&'static [u8; 8]; 8], pub hat: bool, pub wear: Option<(usize, bool)> } }
mod setup { pub fn place(_: &std::path::Path) -> Option<std::path::PathBuf> { None } }
use cfg::Owner; use core::{game, pack::Prog}; use hub::{Hub, Site}; use release::{Done, Notes}; use ui::*; use win::*;
use std::{path::PathBuf, sync::{atomic::Ordering::Relaxed, mpsc::{channel, Receiver, Sender}, Arc}, time::Instant};
use windows::Win32::{System::DataExchange::GetClipboardSequenceNumber, UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2}, UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN}};

const W: i32 = 300; const H: i32 = 372; const KEY: &str = "https://github.com/settings/tokens/new?scopes=public_repo&description=promiscuity";
type Msg = Box<dyn FnOnce(&mut App) + Send>;
enum Out { Took(base::Took), Plan(Done), All(Done), Site(Site), Bad(String) }
#[derive(Clone, Copy, PartialEq)] enum Job { Take, Plan, All, Site }
#[derive(Default)] struct Fields { title: Field, text: Field, server: Field, kents: Field, hide: Field, at: Field, ms: Field, map: Field }
struct App { home: PathBuf, win: Win, bell: Bell, tx: Sender<Msg>, rx: Receiver<Msg>, o: Owner, f: Fields, linked: bool, wait: Option<(u32, Instant)>, busy: bool, hint: String, job: Option<(Job, Arc<Prog>)>, out: Option<Out>, more: bool, asking: bool, over: bool, copied: f32, full: i32, n: usize }

fn arg(k: &str) -> Option<String> { std::env::args().skip_while(|a| a != k).nth(1) }
fn flag(k: &str) -> bool { std::env::args().any(|a| a == k) }
fn main() {
    let a: Vec<String> = std::env::args().collect(); let home = arg("--home").map(PathBuf::from).unwrap_or_else(os::home);
    if a.len() > 1 { os::console(); if matches!(a[1].as_str(), "take" | "plan" | "release" | "site" | "source" | "check") { std::process::exit(release::cli(&a[1..], &home)); } }
    if !win::single(&format!("panel{:x}", ui::hash(&home.to_string_lossy()))) { return; } let _ = std::fs::create_dir_all(&home);
    unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); } let d = win::dpi() as i32; let k = (d * 2 / 96).max(1); let (sw, sh) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) }; let (w, h) = (W * k, (H * k).min(sh - 90));
    let Ok(w) = Win::new("Панель promiscuity", Some(([(sw - w) / 2, (sh - 50 - h) / 2, w, h], false)), false) else { return }; let (tx, rx) = channel(); let bell = Bell::new(&w);
    let mut p = App { linked: hub::has_key(&home), o: Owner::load(&home), home, win: w, bell, tx, rx, f: Fields::default(), wait: None, busy: false, hint: String::new(), job: None, out: None, more: false, asking: false, over: false, copied: 0.0, full: 0, n: 0 }; p.n = base::mods(&base::dir(&p.o));
    if p.o.root.is_empty() { if let Some(r) = game::instances().first() { p.o.root = r.to_string_lossy().into_owned(); } } p.f = Fields { title: Field::new(&p.o.title), text: Field::new(&p.o.text), server: Field::new(&p.o.server), kents: Field::new(&p.o.kents), hide: Field::new(&p.o.hide), at: Field::new(&p.o.at), ms: Field::new(&p.o.ms), map: Field::new(&p.o.map) }; if let Some(o) = arg("--shot") { return p.shot(&o); }
    if flag("--link") { p.link(); } let mut u = Ui::new(); let mut last = Instant::now(); let t0 = Instant::now(); let limit: u64 = arg("--for").and_then(|v| v.parse().ok()).unwrap_or(u64::MAX);
    while win::pump(if p.job.is_some() || p.wait.is_some() || u.anim || p.copied > 0.0 { 60 } else if limit < u64::MAX { 300 } else { 60000 }) {
        while let Ok(m) = p.rx.try_recv() { m(&mut p); } p.watch(); let e = p.win.events(); if e.quit { p.keep(); break; } if e.min || p.win.iconic() { continue; } let dt = last.elapsed().as_secs_f32().min(0.2); last = Instant::now(); p.copied = (p.copied - dt).max(0.0);
        let k = p.k(); let (w, h) = p.win.client(); let (w, h) = ((w as i32 + k - 1) / k, (h as i32 + k - 1) / k); u.mx = e.x.div_euclid(k); u.my = e.y.div_euclid(k); u.inside = e.inside; u.down = e.down; u.press |= e.press; u.rel |= e.rel; u.wheel += e.wheel;
        if e.keys.contains(&Key::Paste) && u.focus != 0 { if let Clip::Text(s) = paste(p.win.h, false) { u.clip_in = Some(s); } } if u.focus != 0 { u.keys.extend(e.keys.iter().copied()); }
        u.begin(w, h, k, dt); p.view(&mut u); if let Some(c) = u.clip_out.take() { copy(p.win.h, &c); } u.end(); p.win.sheet(Some((&u.c.px, u.c.pw, u.c.ph, 1))); if p.over || t0.elapsed().as_secs() > limit { p.keep(); break; }
    } os::bye();
}

// буфер обмена; для проверок на подставном GitHub вместо него файл: --clip
fn fake() -> Option<PathBuf> { flag("--hub").then(|| arg("--clip")).flatten().map(PathBuf::from) }
fn board_n() -> u32 { match fake() { Some(f) => std::fs::metadata(f).map_or(0, |m| m.len() as u32), None => unsafe { GetClipboardSequenceNumber() } } }
fn board(w: &Win) -> Option<String> { match fake() { Some(f) => std::fs::read_to_string(f).ok(), None => match paste(w.h, false) { Clip::Text(s) => Some(s), _ => None } } }
fn key(s: &str) -> Option<String> { let k = s.trim(); (k.starts_with("ghp_") && (36..100).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')).then(|| k.into()) }
fn short(u: &Ui, p: &str, w: i32) -> String { let mut s = p.replace('\\', "/"); if u.c.width(&s) <= w { return s; } while u.c.width(&s) > w - 6 && s.chars().count() > 3 { s = s.chars().skip(1).collect(); } format!("…{s}") }
fn mb(b: u64) -> String { let m = b as f64 / 1e6; if m < 10.0 { format!("{m:.1} МБ") } else { format!("{m:.0} МБ") } }
fn files(n: usize) -> String { let w = match (n % 10, n % 100) { (_, 11..=14) => "файлов", (1, _) => "файл", (2..=4, _) => "файла", _ => "файлов" }; format!("{n} {w}") }

impl App {
    // крупность по ширине окна: на любом мониторе всё влезает
    fn k(&self) -> i32 { ((self.win.client().0 as i32 + W / 8) / W).max(1) }
    fn bg(&self, f: impl FnOnce() -> Msg + Send + 'static) { let (tx, bell) = (self.tx.clone(), self.bell); let _ = std::thread::Builder::new().spawn(move || { let m = f(); let _ = tx.send(m); bell.ring(); }); }
    fn keep(&mut self) { let (o, f) = (&mut self.o, &self.f); o.title = f.title.s.clone(); o.text = f.text.s.clone(); o.server = f.server.s.trim().into(); o.kents = f.kents.s.clone(); o.hide = f.hide.s.clone(); o.ms = f.ms.s.trim().to_lowercase(); o.map = f.map.s.trim().into(); let at = f.at.s.trim(); if !at.is_empty() { o.repo = at.into(); } else if !o.at.is_empty() { o.repo.clear(); } o.at = at.into(); o.save(&self.home); }
    // ключ человек только копирует на странице GitHub. Смотрим лишь то, что скопировали после нажатия «Подключить», и берём только похожее на ключ
    fn link(&mut self) { self.hint.clear(); self.wait = Some((board_n(), Instant::now())); if !flag("--dry") { win::open(KEY); } }
    fn watch(&mut self) {
        let Some((n, t)) = self.wait else { return }; if t.elapsed().as_secs() > 1800 { self.wait = None; return; } let now = board_n(); if self.busy || now == n { return; } let Some(k) = board(&self.win) else { return }; self.wait = Some((now, t)); let Some(k) = key(&k) else { return };
        self.busy = true; let (home, at) = (self.home.clone(), self.f.at.s.trim().to_string()); self.bg(move || { let r = Hub::with(k.clone(), &at).and_then(|h| hub::put_key(&home, &k).map(|_| h.repo)); Box::new(move |p| { p.busy = false; match r {
            Ok(n) => { if fake().is_none() && board(&p.win).is_some_and(|s| s.trim() == k) { copy(p.win.h, ""); } p.wait = None; p.o.repo = n; p.linked = true; p.keep(); p.win.restore(); p.start(Job::Plan); } Err(e) => p.hint = format!("{e}. Скопируй ключ ещё раз.") } }) });
    }
    fn start(&mut self, j: Job) {
        if self.job.is_some() { return; } self.keep(); self.out = None; if j != Job::Take && !self.linked { self.out = Some(Out::Bad("Сначала подключи GitHub.".into())); return; } if j == Job::Take && self.o.root.is_empty() { self.out = Some(Out::Bad("Выбери папку своей сборки.".into())); return; }
        let p = Arc::new(Prog::default()); self.job = Some((j, p.clone())); let (home, o) = (self.home.clone(), self.o.clone()); self.bg(move || {
            let mut at = String::new(); let r = if j == Job::Take { base::take(&o, false, &p).map(Out::Took) } else { Hub::open(&home, &o.repo).and_then(|h| { at = h.repo.clone(); match j { Job::Site => release::site(&h, &p).map(Out::Site), _ => { let n = Notes { title: o.title.clone(), text: o.text.clone(), items: vec![] }; release::run(&o, &h, &n, j == Job::Plan, &p).map(if j == Job::Plan { Out::Plan } else { Out::All }) } } }) };
            Box::new(move |a| { a.job = None; a.n = base::mods(&base::dir(&a.o)); if !at.is_empty() { a.o.repo = at; } if let Ok(Out::All(d)) = &r { a.o.src = d.src.clone(); if !d.same { a.f.title = Field::default(); a.f.text = Field::default(); } a.keep(); } a.out = Some(r.unwrap_or_else(Out::Bad)); a.win.flash(); }) });
    }
    fn url(&self) -> Option<String> { if self.o.repo.is_empty() { None } else { hub::page(&format!("https://github.com/{}/releases/", self.o.repo)) } }

    fn view(&mut self, u: &mut Ui) {
        let (w, h) = (u.c.w, u.c.h); let k = self.k(); u.c.rect(0, 0, w, h, 0xff1d2030); u.c.rect(0, 0, w, 21, INK); u.c.big(10, 6, "Панель", TX, 1); for (i, n) in ["min", "close"].iter().enumerate() { let x = w - 48 + i as i32 * 24; let q = u.hit(id("win", i), [x, 0, 24, 21]); if q.over { u.c.rect(x, 0, 24, 21, if i == 1 { 0xffc8293a } else { LIFT }); } u.c.ico([x, 0, 24, 21], n, if q.over { TX } else { MUT }); if q.click { if i == 0 { self.win.minimize() } else { self.over = true } } } self.win.area(21 * k, 48.0 * k as f32);
        let iw = w - 24; let r = [10, 24, w - 20, h - 24 - 34]; let off = u.scroll(id("body", 0), r, self.full, false); let old = u.c.cut(r); u.c.dx = 10; u.c.dy = 24 - off; self.full = self.body(u, iw) + 6; u.c.clip = old; u.c.dx = 0; u.c.dy = 0;
        let y = h - 27; if let Some((_, p)) = &self.job { let (g, a) = (p.got.load(Relaxed) as f32, p.all.load(Relaxed) as f32); let part = if a > 0.0 { (g / a).clamp(0.0, 1.0) } else { 0.0 }; let s = u.c.fit(&p.now.lock().unwrap().clone(), iw - 74); u.c.text(10, y - 1, &s, TX); u.c.xp(10, y + 11, part, iw - 70); if u.button(id("stop", 0), [w - 74, y, 64, 18], "Хватит") { p.stop.store(true, Relaxed); } }
        else { let n = (w - 28) / 3; let b = [("Что изменится", Job::Plan), ("Только сайт", Job::Site), ("Выложить всё", Job::All)]; for (i, (s, j)) in b.into_iter().enumerate() { if u.btn(id("go", i), [10 + i as i32 * (n + 4), y, n, 18], s, None, self.linked, i == 2 && self.linked) { self.start(j); } } }
    }
    fn body(&mut self, u: &mut Ui, w: i32) -> i32 {
        let mut y = 6; let bw = 66; let row = |u: &mut Ui, y: i32, t: &str, s: &str, c: u32, b: &str, n: usize| { u.c.text(0, y, t, TX); u.c.text(0, y + 10, s, c); !b.is_empty() && u.button(id("row", n), [w - bw, y + 1, bw, 18], b) };
        let (s, c) = if self.linked { (if self.o.repo.is_empty() { "подключён".into() } else { u.c.fit(&self.o.repo, w - bw - 6) }, LIME) } else if self.busy { ("Проверяю ключ".into(), BRASS) } else if self.wait.is_some() { ("Жду, когда скопируешь ключ".into(), BRASS) } else { ("не подключён".into(), COPPER) }; if row(u, y, "GitHub", &s, c, if self.linked { "Сменить" } else if self.wait.is_some() { "Отмена" } else { "Подключить" }, 0) { if self.wait.take().is_none() { self.link(); } } y += 25;
        if self.wait.is_some() { y = u.c.para(0, y, w, "На странице GitHub нажми внизу зелёную кнопку Generate token, потом значок копирования рядом с ключом. Дальше я сам.", TX) + 3; if !self.hint.is_empty() { y = u.c.para(0, y, w, &self.hint.clone(), COPPER) + 3; } y += 2; }
        let d = base::dir(&self.o); let s = if self.n == 0 { "пустой, возьми в него свою сборку".into() } else { format!("{} мод{}, отсюда берут кенты", self.n, match (self.n % 10, self.n % 100) { (_, 11..=14) => "ов", (1, _) => "", (2..=4, _) => "а", _ => "ов" }) }; if row(u, y, "Эталон", &s, if self.n == 0 { COPPER } else { MUT }, if self.n == 0 { "" } else { "Открыть" }, 3) { win::open(&d.to_string_lossy()); } y += 25;
        let s = if self.o.root.is_empty() { "не выбрана".into() } else { short(u, &self.o.root, w - bw - 6) }; if row(u, y, "Твоя сборка", &s, if self.o.root.is_empty() { COPPER } else { MUT }, "Выбрать", 1) && !self.asking { self.asking = true; let h = self.win.h.0 as isize; self.bg(move || { let v = choose(h, Ask::Folder); Box::new(move |p| { p.asking = false; if let Some(d) = v.first() { p.o.root = d.to_string_lossy().into_owned(); p.keep(); } }) }); } y += 23; if u.btn(id("take", 0), [0, y, w, 18], "Взять в эталон то, что поменялось у меня", None, self.job.is_none() && !self.o.root.is_empty(), self.n == 0) { self.start(Job::Take); } y += 25;
        let site = release::site_dir(); let l = self.url(); let s = if site.is_none() { "рядом нет папки site".into() } else { l.clone().map_or("появится после выпуска".into(), |l| u.c.fit(l.trim_start_matches("https://"), w - bw - 6)) }; if row(u, y, "Сайт", &s, if site.is_none() { COPPER } else { MUT }, if l.is_some() { "Открыть" } else { "" }, 2) { if let Some(l) = &l { win::open(l); } } y += 27;
        for (i, (t, f, h)) in [("Как назвать обновление", &mut self.f.title, "Новый моб, порт и поезда"), ("Что расскажешь", &mut self.f.text, "Пара слов для книги «Что нового»")].into_iter().enumerate() { u.c.text(0, y, t, TX); u.field(id("f", i), [0, y + 11, w, 18], f, h); y += 34; }
        if u.btn(id("more", 0), [0, y, 74, 16], if self.more { "Скрыть" } else { "Ещё" }, Some(if self.more { "down" } else { "right" }), true, false) { self.more = !self.more; } y += 22; if self.more { for (i, (t, f, h)) in [("Адрес сервера", &mut self.f.server, "play.example.ru"), ("Сайт с картой сервера, увидят все", &mut self.f.map, "http://адрес:порт"), ("Ники кентов через пробел", &mut self.f.kents, "nick1 nick2"), ("Какие моды кентам не давать", &mut self.f.hide, "Все дам"), ("Репозиторий, если выпускаешь не в свой", &mut self.f.at, "ник/promiscuity")].into_iter().enumerate() { u.c.text(0, y, t, TX); u.field(id("m", i), [0, y + 11, w, 18], f, h); y += 34; } let s = short(u, &base::dir(&self.o).to_string_lossy(), w - bw - 6); if row(u, y, "Где лежит эталон", &s, MUT, "Сменить", 4) && !self.asking { self.asking = true; let h = self.win.h.0 as isize; self.bg(move || { let v = choose(h, Ask::Folder); Box::new(move |p| { p.asking = false; if let Some(d) = v.first() { p.o.base = d.to_string_lossy().into_owned(); p.n = base::mods(d); p.keep(); } }) }); } y += 27; }
        let Some(o) = &self.out else { return if self.linked && self.job.is_none() { u.c.para(0, y, w, "Выложит на GitHub эталон: моды, настройки, паки, шейдеры, лаунчер и сайт. Пароли, аккаунты и миры не попадут.", MUT) } else { y } }; let mut link: Option<String> = None; let mut set = None;
        match o { Out::Bad(e) => y = u.c.para(0, y, w, e, COPPER),
            Out::Took(t) => { y = u.c.para(0, y, w, &if t.new.is_empty() && t.gone.is_empty() { "Менять нечего, эталон уже такой.".into() } else { format!("Взял {}, {}. Убрал {}.", files(t.new.len()), mb(t.bytes), files(t.gone.len())) }, LIME) + 3; for (h, l) in release::took(t) { let m = l.len().saturating_sub(12); let s = l.iter().take(12).cloned().collect::<Vec<_>>().join(", "); y = u.c.para(0, y, w, &format!("{h}: {s}{}", if m > 0 { format!(" и ещё {m}") } else { String::new() }), MUT) + 3; } }
            Out::Plan(d) | Out::All(d) => { let dry = matches!(o, Out::Plan(_)); y = u.c.para(0, y, w, &if d.same { "Менять нечего, у кентов уже эта версия.".into() } else if dry { format!("Выложу {}, {}. Всего в сборке {}.", files(d.sent.0), mb(d.sent.1), files(d.files)) } else { format!("Уровень {} у кентов. Ушло {}, {}.", d.lv, files(d.sent.0), mb(d.sent.1)) }, LIME) + 3;
                for (t, l) in [("Новое", &d.new), ("Убрано", &d.gone), ("Не даю кентам", &d.hid), ("Не положу, внутри похоже на пароль", &d.held)] { if !l.is_empty() { let m = l.len().saturating_sub(12); let s = l.iter().take(12).cloned().collect::<Vec<_>>().join(", "); y = u.c.para(0, y, w, &format!("{t}: {s}{}", if m > 0 { format!(" и ещё {m}") } else { String::new() }), MUT) + 3; } } if !d.mac { y = u.c.para(0, y, w, "Версии для Mac рядом нет.", MUT) + 3; }
                if !dry { match &d.site { Some(Ok(s)) => { if s.on { link = Some(s.url.clone()); } else { set = Some(s.set.clone()); } } Some(Err(e)) => y = u.c.para(0, y, w, &format!("Сборка выложена, а сайт нет. {e}"), COPPER) + 3, None => link = Some(d.exe.clone()) } } }
            Out::Site(s) => { y = u.c.para(0, y, w, if s.same { "На сайте уже эта версия." } else { "Сайт выложен, обновится через пару минут." }, LIME) + 3; if s.on { link = Some(s.url.clone()); } else { set = Some(s.set.clone()); } } }
        if let Some(s) = set { y = u.c.para(0, y, w, "Сайт залит, осталось один раз включить его на GitHub: Branch gh-pages, потом Save.", COPPER) + 3; if u.button(id("set", 0), [0, y, 110, 18], "Включить сайт") { win::open(&s); } y += 21; }
        if let Some(s) = link { if u.button(id("copy", 0), [0, y, 130, 18], if self.copied > 0.0 { "Скопировал" } else { "Ссылка для кентов" }) { u.clip_out = Some(s); self.copied = 2.0; } y += 21; } y
    }
    // проверка вида: картинки состояний без окна на экране
    fn shot(&mut self, dir: &str) {
        let mut u = Ui::new(); let mut go = |p: &mut App, n: &str| { for _ in 0..2 { u.begin(W, H, 2, 0.0); p.view(&mut u); u.end(); } let b: Vec<u8> = u.c.px.iter().flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8]).collect(); let _ = std::fs::write(format!("{dir}/{n}.rgb"), b); };
        self.linked = false; go(self, "1"); self.wait = Some((0, Instant::now())); go(self, "2"); self.wait = None; self.linked = true; self.o.repo = "nick/promiscuity".into(); self.n = 0; go(self, "3"); self.n = 171; self.out = Some(Out::Took(base::Took { new: vec!["sodium-0.6.13.jar".into(), "create-client.toml".into()], gone: vec!["old.jar".into()], mine: vec!["options.txt".into()], hid: vec!["Advanced XRay".into(), "MineBot".into()], bytes: 4 << 20, ..Default::default() })); go(self, "7"); let mut d = Done { lv: 30, files: 1840, sent: (212, 640 << 20), hid: vec!["Advanced XRay".into(), "MineBot".into()], mac: true, new: vec!["Sodium 0.6.13".into(), "Emotecraft 2.4 (новое)".into()], ..Default::default() }; self.out = Some(Out::Plan(d.clone())); go(self, "4");
        d.site = Some(Ok(Site { url: "https://nick.github.io/promiscuity/".into(), set: "x".into(), ..Default::default() })); self.out = Some(Out::All(d)); go(self, "5"); let p = Prog::default(); p.say("Моды: Sodium"); p.begin(100); p.add(37); self.out = None; self.more = true; self.job = Some((Job::All, Arc::new(p))); go(self, "6");
    }
}
#[cfg(test)] mod t { #[test] fn only_a_key_is_taken() { let k = format!("ghp_{}", "a1".repeat(18)); assert_eq!(super::key(&format!(" {k}\n")), Some(k.clone())); for s in ["", "ghp_", "привет", "github_pat_11", &format!("{k} и ещё"), &k[4..]] { assert_eq!(super::key(s), None); } } #[test] fn words() { assert_eq!((super::files(1), super::files(3), super::files(12), super::files(25)), ("1 файл".into(), "3 файла".into(), "12 файлов".into(), "25 файлов".into())); } }
