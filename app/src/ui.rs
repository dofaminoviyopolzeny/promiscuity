// Пиксельный интерфейс: холст, шрифты, рамки, кнопки, поля. Рисуется заново каждый кадр, состояние только у мыши и фокуса.
// Размеры в «арт-пикселях»: один арт-пиксель = k пикселей экрана. Сам холст в пикселях экрана, чтобы буквы были гладкими.
use crate::{math::*, scene::Body};
use std::collections::HashMap;
pub use crate::font::Font; use crate::font::Type;
pub type R = [i32; 4]; // x, y, ширина, высота
pub const INK: u32 = 0xff14161f; pub const TX: u32 = 0xfff3ead7; pub const MUT: u32 = 0xffaab0c6; pub const LIFT: u32 = 0xff2a2e42; pub const COPPER: u32 = 0xffe0734d; pub const BRASS: u32 = 0xfff5c542; pub const LIME: u32 = 0xffc6f052; pub const SEPIA: u32 = 0xff3a2417; pub const RUST: u32 = 0xffa8442a; pub const OUT: u32 = 0xff0c0d14; pub const DIM: u32 = 0xff6d7490; pub const GLASS: u32 = 0xb80c0d14;
pub fn has(r: R, x: i32, y: i32) -> bool { x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3] }
pub fn at(c: u32, a: f32) -> u32 { (c & 0xffffff) | ((c >> 24) as f32 * a) as u32 >> 0 << 24 }

struct Glyph { up: i32, w: i32, rows: Vec<u32> }
#[derive(Clone, Copy)] pub struct Frame { cut: i32, out: u32, hi: u32, lo: u32, fill: u32, inn: Option<(u32, u32)> }
const fn fr(cut: i32, out: u32, hi: u32, lo: u32, fill: u32) -> Frame { Frame { cut, out: out | 0xff000000, hi: hi | 0xff000000, lo: lo | 0xff000000, fill: fill | 0xff000000, inn: None } }
pub const PANEL: Frame = fr(3, 0x0c0d14, 0x454d6e, 0x12141d, 0x1d2030); pub const PLAQUE: Frame = fr(2, 0x0c0d14, 0x343a55, 0x12141d, 0x1a1d2b); pub const SLOT: Frame = fr(1, 0x0c0d14, 0x10121b, 0x3a4160, 0x262a3d);
pub const PICK: Frame = Frame { cut: 1, out: OUT, hi: 0xfffff6dc, lo: 0xffc9a24a, fill: 0, inn: Some((BRASS, BRASS)) };
pub const BTN: Frame = fr(1, 0x0c0d14, 0x6a749c, 0x262b40, 0x414866); pub const BTNH: Frame = fr(1, 0x0c0d14, 0x8f9ac6, 0x333a57, 0x535c82); pub const BTNA: Frame = fr(1, 0x0c0d14, 0x262b40, 0x4c5578, 0x363c56); pub const ON: Frame = fr(1, 0x0c0d14, 0xffd89a, 0x8f3d2a, 0xd9714c); pub const FIELD: Frame = fr(1, 0x0c0d14, 0x0c0d14, 0x3a4160, 0x131520);
pub const PAPER: Frame = Frame { cut: 3, out: SEPIA, hi: 0xfffffaf0, lo: 0xffb9a988, fill: 0xffe9e1d1, inn: Some((0xfff6efe2, 0xffd5c9b2)) }; pub const PBTN: Frame = fr(1, 0x3a2417, 0xfffaf0, 0xb9a988, 0xdcd1bc); pub const PBTNH: Frame = fr(1, 0x3a2417, 0xffffff, 0xc9b998, 0xefe6d3);

const ICONS: &[(&str, &[&str])] = &[
    ("close", &["#.....#", "##...##", ".##.##.", "..###..", ".##.##.", "##...##", "#.....#"]), ("max", &["#######", "#######", "#.....#", "#.....#", "#.....#", "#.....#", "#######"]), ("min", &[".......", ".......", ".......", ".......", ".......", "#######", "#######"]),
    ("left", &["...##", "..##.", ".##..", "##...", ".##..", "..##.", "...##"]), ("right", &["##...", ".##..", "..##.", "...##", "..##.", ".##..", "##..."]), ("up", &["...#...", "..###..", ".##.##.", "##...##"]), ("drop", &["##...##", ".##.##.", "..###..", "...#..."]), ("dots", &["##..##..##", "##..##..##"]), ("folder", &[".###....", "#####...", "########", "########", "########", "########", "########"]),
    ("dance", &["#..##...#", "##.##..##", ".#....##.", ".######..", "...###...", "...###...", "..##.##..", ".##...##.", "##.....#."]), ("hold", &["##.##", "##.##", "##.##", "##.##", "##.##", "##.##", "##.##"]), ("go", &["#....", "###..", "####.", "#####", "####.", "###..", "#...."]), ("plus", &["...#...", "...#...", "...#...", "#######", "...#...", "...#...", "...#..."]), ("lock", &[".###.", "#...#", "#...#", "#####", "##.##", "##.##", "#####"]), ("fix", &["..#.#..", "..#.#..", "..###..", "...#...", "...#...", "...#...", "..###.."]), ("find", &[".###...", "#...#..", "#...#..", "#...#..", ".###...", "....##.", ".....##"]), ("down", &["...#...", "...#...", "...#...", "#.###.#", ".#####.", "..###..", "...#..."]), ("gear", &["..#.#..", ".#####.", "##...##", ".#...#.", "##...##", ".#####.", "..#.#.."]), ("sync", &["..###.#", ".#...##", "#...###", ".......", "###...#", "##...#.", "#.###.."]), ("bin", &[".#####.", "#######", ".......", ".#.#.#.", ".#.#.#.", ".#.#.#.", ".#####."]), ("check", &["......#", ".....##", "#...##.", "##.##..", ".###...", "..#...."]),
];
pub fn icon(k: &str) -> &'static [&'static str] { ICONS.iter().find(|i| i.0 == k).map(|i| i.1).unwrap_or(&["#"]) }

pub struct Canvas { pub w: i32, pub h: i32, pub k: i32, pub pw: i32, pub ph: i32, pub px: Vec<u32>, pub clip: R, pub dx: i32, pub dy: i32, t: HashMap<char, Glyph>, ty: Type, row: Vec<(i32, i32)>, old: Vec<(i32, i32)>, sent: Vec<u64> }
impl Canvas {
    pub fn new() -> Canvas {
        let mut t = HashMap::new(); for l in include_str!("../data/glyphs.txt").lines() { let mut c = l.chars(); let (Some(f), Some(ch)) = (c.next(), c.next()) else { continue }; let Some((up, r)) = c.as_str().split_once(' ') else { continue }; let r: Vec<&str> = r.split('|').collect();
            let g = Glyph { up: up.parse().unwrap_or(0), w: r[0].len() as i32, rows: r.iter().map(|r| r.bytes().enumerate().fold(0, |a, (i, b)| if b == b'#' { a | 1 << i } else { a })).collect() }; if f != 'D' { t.insert(ch, g); } }
        Canvas { w: 0, h: 0, k: 1, pw: 0, ph: 0, px: vec![], clip: [0; 4], dx: 0, dy: 0, t, ty: Type::new(), row: vec![], old: vec![], sent: vec![] }
    }
    pub fn begin(&mut self, w: i32, h: i32, k: i32) {
        if (w, h, k) != (self.w, self.h, self.k) || self.px.is_empty() { self.w = w; self.h = h; self.k = k; self.pw = w * k; self.ph = h * k; self.px = vec![0; (self.pw * self.ph) as usize]; self.row = vec![NONE; self.ph as usize]; self.old = self.row.clone(); self.sent = vec![0; self.ph as usize]; }
        else { for j in 0..self.ph as usize { let (a, b) = self.row[j]; if b > a { let o = j * self.pw as usize; self.px[o + a as usize..o + b as usize].fill(0); } let q = &mut self.old[j]; *q = (q.0.min(a), q.1.max(b)); self.row[j] = NONE; } } self.clip = [0, 0, w, h]; self.dx = 0; self.dy = 0;
    }
    // что изменилось с прошлой отправки в видеокарту: прямоугольник в пикселях экрана. all: текстура новая
    pub fn news(&mut self, all: bool) -> Option<R> {
        let mut o: Option<R> = None; for j in 0..self.ph as usize { let (a, b) = self.row[j]; let h = if b > a { let s = j * self.pw as usize; mark(&self.px[s + a as usize..s + b as usize]) ^ (a as u64) << 40 ^ (b as u64) << 20 | 1 } else { 0 }; let was = std::mem::replace(&mut self.sent[j], h); let q = std::mem::replace(&mut self.old[j], self.row[j]); if h == was { continue; } let (a, b) = (a.min(q.0), b.max(q.1)); if b <= a { continue; } let j = j as i32; o = Some(match o { None => [a, j, b, j + 1], Some(r) => [r[0].min(a), r[1], r[2].max(b), j + 1] }); }
        if all { return Some([0, 0, self.pw, self.ph]); } o
    }
    fn touch(&mut self, x0: i32, x1: i32, y0: i32, y1: i32) { for r in &mut self.row[y0 as usize..y1 as usize] { r.0 = r.0.min(x0); r.1 = r.1.max(x1); } }
    // сузить область рисования, вернёт прежнюю
    pub fn cut(&mut self, r: R) -> R { let o = self.clip; let (x, y) = (r[0] + self.dx, r[1] + self.dy); let (x0, y0, x1, y1) = (x.max(o[0]), y.max(o[1]), (x + r[2]).min(o[0] + o[2]), (y + r[3]).min(o[1] + o[3])); self.clip = [x0, y0, (x1 - x0).max(0), (y1 - y0).max(0)]; o }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let (x, y) = (x + self.dx, y + self.dy); let k = self.clip; let (x0, y0, x1, y1) = (x.max(k[0]), y.max(k[1]), (x + w).min(k[0] + k[2]), (y + h).min(k[1] + k[3])); if x1 <= x0 || y1 <= y0 || c >> 24 == 0 { return; } let (n, w) = (self.k, self.pw); let (x0, y0, x1, y1) = (x0 * n, y0 * n, x1 * n, y1 * n); self.touch(x0, x1, y0, y1);
        let a = c >> 24; if a == 255 { for j in y0..y1 { self.px[(j * w + x0) as usize..(j * w + x1) as usize].fill(c); } } else { let p = pre(c); for j in y0..y1 { for q in &mut self.px[(j * w + x0) as usize..(j * w + x1) as usize] { *q = over(*q, p, a); } } }
    }
    pub fn dot(&mut self, x: i32, y: i32, c: u32) { self.rect(x, y, 1, 1, c) }
    pub fn frame(&mut self, r: R, f: &Frame) {
        let [x, y, w, h] = r; let e = f.cut + 3; if f.fill >> 24 > 0 { self.rect(x + e, y + e, w - 2 * e, h - 2 * e, f.fill); }
        for j in 0..h { let ev = j < e || j >= h - e; let mut i = 0; while i < w { if !ev && i == e && w - e > i { i = w - e; } if ev && i == e && w - e > i { // прямой край одним куском
                let dy = j.min(h - 1 - j); let c = if dy == 0 { f.out } else if dy == 1 { if j < h / 2 { f.hi } else { f.lo } } else if dy == 2 && f.inn.is_some() { let n = f.inn.unwrap(); if j < h / 2 { n.0 } else { n.1 } } else { f.fill }; self.rect(x + e, y + j, w - 2 * e, 1, c); i = w - e; continue; }
            let (dx, dy) = (i.min(w - 1 - i), j.min(h - 1 - j)); let d = dx.min(dy).min(dx + dy - f.cut); if d >= 0 { let (a, b) = (if i < e { i } else { i - w + 2 * e + 1 }, if j < e { j } else { j - h + 2 * e + 1 }); let top = if j >= e && j < h - e { i < e } else { a + b < 2 * e }; let c = if d == 0 { f.out } else if d == 1 { if top { f.hi } else { f.lo } } else if d == 2 && f.inn.is_some() { let n = f.inn.unwrap(); if top { n.0 } else { n.1 } } else { f.fill }; self.dot(x + i, y + j, c); } i += 1; } }
    }
    // ---------- буквы ----------
    pub fn width(&self, s: &str) -> i32 { self.ty.width(s, Font::T, EM).ceil() as i32 }
    pub fn big_w(&self, s: &str, k: i32) -> i32 { self.ty.width(s, Font::D, big_em(k)).ceil() as i32 }
    pub fn small_w(&self, s: &str) -> i32 { self.ty.width(s, Font::T, SMALL).ceil() as i32 }
    // y: верх строки. Строка обычного шрифта 10 высотой, крупного 12
    pub fn text(&mut self, x: i32, y: i32, s: &str, c: u32) -> i32 { x + self.put(x as f32, y as f32 + 7.9, s, c, Font::T, EM).ceil() as i32 }
    pub fn small(&mut self, x: i32, y: i32, s: &str, c: u32) { self.put(x as f32, y as f32 + 7.3, s, c, Font::T, SMALL); }
    pub fn big(&mut self, x: i32, y: i32, s: &str, c: u32, k: i32) -> i32 { let e = big_em(k); x + self.put(x as f32, (y as f32) + 4.5 * k as f32 + e * 0.375, s, c, Font::D, e).ceil() as i32 }
    // base: линия, на которой стоят буквы. em: размер в арт-пикселях
    pub fn put(&mut self, x: f32, base: f32, s: &str, c: u32, f: Font, em: f32) -> f32 {
        let n = self.k as f32; let y = ((base + self.dy as f32) * n).round() as i32; let x0 = (x + self.dx as f32) * n; let mut x = x0; let e = em * n; let q = self.clip.map(|v| v * self.k); let (cx, cy, ex, ey) = (q[0].max(0), q[1].max(0), (q[0] + q[2]).min(self.pw), (q[1] + q[3]).min(self.ph)); let ca = c >> 24;
        if ex <= cx || ey <= cy { return self.ty.width(s, f, em); }
        for ch in s.chars() { let p = (x * 4.0).round() as i32; let (b, a) = self.ty.glyph(ch, f, e, p.rem_euclid(4) as u8); x += a; let (gx, gy) = (p.div_euclid(4) + b.x, y + b.y); let (ax, bx, ay, by) = (gx.max(cx), (gx + b.w).min(ex), gy.max(cy), (gy + b.h).min(ey)); if ax >= bx || ay >= by { continue; } self.touch(ax, bx, ay, by);
            for j in ay..by { let o = (j * self.pw) as usize; let g = ((j - gy) * b.w - gx) as isize; for i in ax..bx { let v = b.a[(g + i as isize) as usize] as u32; if v == 0 { continue; } let al = v * ca / 255; let d = &mut self.px[o + i as usize]; *d = if al == 255 { c } else { over(*d, pre(c & 0xffffff | al << 24), al) }; } } } (x - x0) / n
    }
    // пиксельные буквы из самой игры: ими подписаны таблички в мире
    pub fn pix_w(&self, s: &str) -> i32 { s.chars().map(|c| self.t.get(&c).map_or(3, |g| g.w) + if c == ' ' || c == '\u{a0}' { 0 } else { 1 }).sum::<i32>() - 1 }
    pub fn pix(&mut self, mut x: i32, y: i32, s: &str, c: u32) -> i32 {
        for ch in s.chars() { let Some(g) = self.t.get(&ch) else { x += if ch == ' ' || ch == '\u{a0}' { 3 } else { 4 }; continue }; let (up, w, rows) = (g.up, g.w, g.rows.clone());
            for (j, r) in rows.iter().enumerate() { let mut i = 0; while i < w { if r >> i & 1 == 0 { i += 1; continue; } let a = i; while i < w && r >> i & 1 > 0 { i += 1; } self.rect(x + a, y + 8 + j as i32 - up, i - a, 1, c); } } x += w + 1; } x
    }
    pub fn knows(&self, c: char) -> bool { self.t.contains_key(&c) }
    // те же буквы в точках экрана и любого размера: p точек на пиксель буквы, x и y это левый верхний угол. lift: насколько поднять букву в этом месте строки
    pub fn pix_at(&mut self, mut x: f32, y: f32, p: f32, s: &str, c: u32, lift: impl Fn(f32) -> f32) {
        let q = self.clip.map(|v| v * self.k); let src = pre(c); let mut cov: Vec<f32> = vec![];
        for ch in s.chars() { let Some(g) = self.t.get(&ch) else { x += if ch == ' ' || ch == '\u{a0}' { 3.0 } else { 4.0 } * p; continue }; let (w, rows) = (g.w, g.rows.clone()); let y0 = y + (7 - g.up) as f32 * p + lift(x + w as f32 * p / 2.0); let (x1, y1) = (x + w as f32 * p, y0 + rows.len() as f32 * p);
            let (ax, ay, bx, by) = ((x.floor() as i32).max(q[0]), (y0.floor() as i32).max(q[1]), (x1.ceil() as i32).min(q[0] + q[2]), (y1.ceil() as i32).min(q[1] + q[3])); if bx <= ax || by <= ay { x = x1 + p; continue; } let n = (bx - ax) as usize; cov.clear(); cov.resize(n * (by - ay) as usize, 0.0);
            for (j, r) in rows.iter().enumerate() { let (t, b) = (y0 + j as f32 * p, y0 + (j + 1) as f32 * p); for i in 0..w { if r >> i & 1 == 0 { continue; } let (l, e) = (x + i as f32 * p, x + (i + 1) as f32 * p); for yy in (t.floor() as i32).max(ay)..(b.ceil() as i32).min(by) { let v = (b.min(yy as f32 + 1.0) - t.max(yy as f32)).max(0.0); for xx in (l.floor() as i32).max(ax)..(e.ceil() as i32).min(bx) { cov[(yy - ay) as usize * n + (xx - ax) as usize] += v * (e.min(xx as f32 + 1.0) - l.max(xx as f32)).max(0.0); } } } }
            self.touch(ax, bx, ay, by); for (i, v) in cov.iter().enumerate() { let a = (v.min(1.0) * 255.0) as u32; if a == 0 { continue; } let d = &mut self.px[(ay as usize + i / n) * self.pw as usize + ax as usize + i % n]; let m = |b: u32| ((src >> b & 255) * a / 255) << b; let s = m(24) | m(16) | m(8) | m(0); *d = over(*d, s, s >> 24); } x = x1 + p; }
    }
    pub fn center(&mut self, r: R, s: &str, c: u32) { let w = self.width(s); self.text(r[0] + (r[2] - w) / 2, r[1] + (r[3] - 10) / 2, s, c); }
    pub fn wrap(&self, s: &str, max: i32) -> Vec<String> { s.split('\n').flat_map(|s| { let mut o = vec![String::new()]; for w in s.split(' ') { let l = o.last_mut().unwrap(); if l.is_empty() { l.push_str(w); } else if self.width(&format!("{l} {w}")) > max { o.push(w.into()); } else { l.push(' '); l.push_str(w); } } o }).collect() }
    // длинное имя обрезается, чтобы не вылезти
    pub fn fit(&self, s: &str, max: i32) -> String { if self.width(s) <= max { return s.into(); } let mut o: String = s.into(); while !o.is_empty() && self.width(&format!("{o}…")) > max { o.pop(); } o.trim_end().to_string() + "…" }
    pub fn para(&mut self, x: i32, mut y: i32, max: i32, s: &str, c: u32) -> i32 { for l in self.wrap(s, max) { self.text(x, y, &l, c); y += 10; } y }
    pub fn mask(&mut self, x: i32, y: i32, m: &[&str], c: u32) { for (j, r) in m.iter().enumerate() { for (i, b) in r.bytes().enumerate() { if b == b'#' { self.dot(x + i as i32, y + j as i32, c); } } } }
    pub fn ico(&mut self, r: R, k: &str, c: u32) { let m = icon(k); self.mask(r[0] + (r[2] - m[0].len() as i32) / 2, r[1] + (r[3] - m.len() as i32) / 2, m, c); }
    // прямоугольник из картинки, пиксель в пиксель
    pub fn blit(&mut self, x: i32, y: i32, im: &[u32], iw: i32, s: R, a: f32) { let (x, y) = (x + self.dx, y + self.dy); let (k, n) = (self.clip, self.k); let (x0, x1) = ((k[0] - x).max(0), (k[0] + k[2] - x).min(s[2])); if x1 <= x0 { return; } for j in (k[1] - y).max(0)..(k[1] + k[3] - y).min(s[3]) { self.touch((x + x0) * n, (x + x1) * n, (y + j) * n, (y + j + 1) * n); for i in x0..x1 { let mut c = im[((s[1] + j) * iw + s[0] + i) as usize]; if a < 1.0 { c = at(c, a); } let al = c >> 24; if al == 0 { continue; } let p = pre(c); for v in 0..n { let o = (((y + j) * n + v) * self.pw + (x + i) * n) as usize; for q in &mut self.px[o..o + n as usize] { *q = if al == 255 { c } else { over(*q, p, al) }; } } } } }
    // картинка s на s в пикселях экрана, уже умноженная на прозрачность
    pub fn pic(&mut self, x: i32, y: i32, s: i32, im: &[u32], a: f32) { let k = self.clip.map(|v| v * self.k); let (x0, x1) = ((k[0] - x).max(0), (k[0] + k[2] - x).min(s)); if x1 <= x0 || im.len() < (s * s) as usize { return; } let m = (a * 256.0) as u32; for j in (k[1] - y).max(0)..(k[1] + k[3] - y).min(s) { self.touch(x + x0, x + x1, y + j, y + j + 1); for i in x0..x1 { let mut c = im[(j * s + i) as usize]; if c >> 24 == 0 { continue; } if m < 256 { c = ((c >> 8 & 0xff00ff) * m & 0xff00ff00) | ((c & 0xff00ff) * m >> 8 & 0xff00ff); } let o = &mut self.px[((y + j) * self.pw + x + i) as usize]; *o = over(*o, c, c >> 24); } } }
    // готовая строка в пикселях экрана (вывеска)
    fn line(&mut self, x: i32, y: i32, im: &[u32]) { let k = self.clip.map(|v| v * self.k); if y < k[1] || y >= k[1] + k[3] { return; } let (a, b) = ((k[0] - x).max(0), (k[0] + k[2] - x).min(im.len() as i32)); if b <= a { return; } self.touch(x + a, x + b, y, y + 1); let o = (y * self.pw + x) as isize; for i in a..b { let c = im[i as usize]; if c >> 24 > 0 { self.px[(o + i as isize) as usize] = c; } } }
}
const NONE: (i32, i32) = (i32::MAX, 0);
const EM: f32 = 8.2; const SMALL: f32 = 6.4; // текст и подписи под кнопками
fn big_em(k: i32) -> f32 { match k { 1 => 9.2, 2 => 16.5, k => k as f32 * 8.0 } }
// быстрый отпечаток строки холста, чтобы не слать в видеокарту то, что там уже есть
fn mark(p: &[u32]) -> u64 { let mut h = [0x9e3779b97f4a7c15u64, 0xc2b2ae3d27d4eb4f, 0x165667b19e3779f9, 0x27d4eb2f165667c5]; let mut c = p.chunks_exact(8); for q in &mut c { for i in 0..4 { h[i] = (h[i] ^ (q[i * 2] as u64 | (q[i * 2 + 1] as u64) << 32)).wrapping_mul(0x9fb21c651e98df25); h[i] ^= h[i] >> 32; } } for q in c.remainder() { h[0] = (h[0] ^ *q as u64).wrapping_mul(0x9fb21c651e98df25); h[0] ^= h[0] >> 32; } h[0] ^ h[1].rotate_left(17) ^ h[2].rotate_left(31) ^ h[3].rotate_left(47) }
fn pre(c: u32) -> u32 { let a = c >> 24; let m = |s: u32| ((c >> s & 255) * a / 255) << s; a << 24 | m(16) | m(8) | m(0) }
fn over(d: u32, s: u32, a: u32) -> u32 { let k = 255 - a; let m = |b: u32| ((s >> b & 255) + (d >> b & 255) * k / 255).min(255) << b; m(24) | m(16) | m(8) | m(0) }

// ---------- мышь, клавиши и общие детали ----------
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Key { Left, Right, Up, Down, Esc, Enter, Back, Del, Home, End, Tab, Copy, Paste, Cut, All, Space, Char(char), F11 }

#[derive(Clone, Copy, Default)] pub struct Resp { pub over: bool, pub down: bool, pub click: bool, pub enter: bool }
#[derive(Default, Clone)] pub struct Field { pub s: String, pub at: usize, pub sel: usize, pub secret: bool, off: i32 }
impl Field { pub fn secret() -> Field { Field { secret: true, ..Default::default() } } pub fn new(s: &str) -> Field { let n = s.chars().count(); Field { s: s.into(), at: n, sel: n, ..Default::default() } } pub fn set(&mut self, s: &str) { let k = self.secret; *self = Field::new(s); self.secret = k; } }
pub struct Ui { pub c: Canvas, pub mx: i32, pub my: i32, pub down: bool, pub press: bool, pub rel: bool, pub wheel: f32, pub keys: Vec<Key>, pub hot: u64, pub act: u64, pub focus: u64, pub tip: Option<(String, String)>, pub blocks: Vec<(u8, R)>, pub layer: u8, pub t: f32, pub ticks: Vec<&'static str>, was: u64, scroll: HashMap<u64, f32>, pub clip_out: Option<String>, pub clip_in: Option<String>, pub anim: bool, pub inside: bool }
pub fn id(s: &str, n: usize) -> u64 { s.bytes().fold(0xcbf29ce484222325 ^ (n as u64).wrapping_mul(0x9e3779b97f4a7c15), |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) | 1 }
impl Ui {
    pub fn new() -> Ui { Ui { c: Canvas::new(), mx: -99, my: -99, down: false, press: false, rel: false, wheel: 0.0, keys: vec![], hot: 0, act: 0, focus: 0, tip: None, blocks: vec![], layer: 0, t: 0.0, ticks: vec![], was: 0, scroll: HashMap::new(), clip_out: None, clip_in: None, anim: false, inside: false } }
    pub fn begin(&mut self, w: i32, h: i32, k: i32, dt: f32) { self.c.begin(w, h, k); self.t += dt; self.was = self.hot; self.hot = 0; self.tip = None; self.layer = 0; self.blocks.clear(); self.anim = false; }
    pub fn end(&mut self) { if self.rel { self.act = 0; } if self.press && self.focus != 0 && self.hot != self.focus { self.focus = 0; } self.press = false; self.rel = false; self.wheel = 0.0; self.keys.clear(); self.clip_in = None; }
    pub fn free(&self, x: i32, y: i32) -> bool { self.inside && !self.blocks.iter().any(|b| b.0 > self.layer && has(b.1, x, y)) }
    pub fn hit(&mut self, i: u64, r: R) -> Resp {
        let q = [r[0] + self.c.dx, r[1] + self.c.dy, r[2], r[3]]; let mut o = Resp::default(); if !(has(q, self.mx, self.my) && has(self.c.clip, self.mx, self.my) && self.free(self.mx, self.my)) || (self.act != 0 && self.act != i) { o.down = self.act == i && self.down; return o; }
        o.over = true; self.hot = i; o.enter = self.was != i; if self.press { self.act = i; } o.down = self.act == i && self.down; o.click = self.rel && self.act == i; o
    }
    pub fn tip(&mut self, on: bool, a: &str, b: &str) { if on { self.tip = Some((a.into(), b.into())); } }
    pub fn button(&mut self, i: u64, r: R, s: &str) -> bool { self.btn(i, r, s, None, true, false) }
    pub fn btn(&mut self, i: u64, r: R, s: &str, ic: Option<&str>, live: bool, on: bool) -> bool { self.btn_c(i, r, s, ic, live, on, false) }
    pub fn btn_c(&mut self, i: u64, r: R, s: &str, ic: Option<&str>, live: bool, on: bool, paper: bool) -> bool {
        let h = if live { self.hit(i, r) } else { Resp::default() }; let f = if !live { if paper { &PBTN } else { &FIELD } } else if on { &ON } else if paper { if h.over { &PBTNH } else { &PBTN } } else if h.down && h.over { &BTNA } else if h.over { &BTNH } else { &BTN }; self.c.frame(r, f);
        let c = if !live { if paper { at(SEPIA, 0.35) } else { DIM } } else if on { 0xff2b0f08 } else if paper { SEPIA } else { TX }; let d = if h.down && h.over && live { 1 } else { 0 }; let w = if s.is_empty() { 0 } else { self.c.width(s) }; let m = ic.map(icon); let iw = m.map_or(0, |m| m[0].len() as i32); let gap = if iw > 0 && w > 0 { 4 } else { 0 }; let mut x = r[0] + (r[2] - w - iw - gap) / 2; let y = r[1] + (r[3] - 10) / 2 + d;
        let lead = ic != Some("right") || w == 0; if let (Some(m), true) = (m, lead) { self.c.mask(x, r[1] + (r[3] - m.len() as i32) / 2 + d, m, c); x += iw + gap; } if w > 0 { self.c.text(x, y, s, c); x += w + gap; } if let (Some(m), false) = (m, lead) { self.c.mask(x, r[1] + (r[3] - m.len() as i32) / 2 + d, m, c); } if h.click { self.ticks.push("tick"); } h.click
    }
    // ряд вариантов, выбранный светится
    pub fn seg(&mut self, i: u64, r: R, opts: &[&str], cur: usize) -> Option<usize> { let n = opts.len() as i32; let mut o = None; let w = (r[2] - (n - 1) * 4) / n; for (k, s) in opts.iter().enumerate() { let x = r[0] + k as i32 * (w + 4); let ww = if k as i32 == n - 1 { r[0] + r[2] - x } else { w }; if self.btn(i.wrapping_add(k as u64 * 77 + 2), [x, r[1], ww, r[3]], s, None, true, k == cur) && k != cur { o = Some(k); } } o }
    // вкладки: не кнопки, а строка с подчёркнутым именем, чтобы не путать с выбором варианта
    pub fn tabs(&mut self, i: u64, w: i32, opts: &[&str], cur: usize) -> Option<usize> { let mut o = None; self.c.rect(0, 16, w, 1, 0xff343a55); let mut x = 0; for (k, s) in opts.iter().enumerate() { let n = self.c.width(s); let r = [x, 0, n + 12, 18]; let h = self.hit(i.wrapping_add(k as u64 * 77 + 2), r); let on = k == cur; self.c.text(x + 6, 3, s, if on || h.over { TX } else { MUT }); if on { self.c.rect(x, 15, n + 12, 2, BRASS); } if h.click && !on { self.ticks.push("tick"); o = Some(k); } x += n + 16; } o }
    pub fn switch(&mut self, i: u64, x: i32, y: i32, on: bool) -> bool { let h = self.hit(i, [x, y, 26, 14]); self.c.frame([x, y, 26, 14], &FIELD); self.c.frame([if on { x + 12 } else { x }, y, 14, 14], if on { &ON } else { &BTNH }); if h.click { self.ticks.push("tick"); } h.click }
    pub fn field(&mut self, i: u64, r: R, f: &mut Field, hint: &str) -> bool {
        let h = self.hit(i, r); self.c.frame(r, &FIELD); let on = self.focus == i; let ch: Vec<char> = f.s.chars().collect(); let show: Vec<char> = if f.secret { vec!['*'; ch.len()] } else { ch.clone() }; let w = |a: usize, c: &Canvas| if a == 0 { 0 } else { c.width(&show[..a].iter().collect::<String>()) + 1 };
        let x0 = r[0] + 5; if h.over && self.press { self.focus = i; let t = self.mx - self.c.dx - x0 + f.off; f.at = (0..=show.len()).min_by_key(|&k| (w(k, &self.c) - t).abs()).unwrap_or(0); f.sel = f.at; } else if on && h.down { let t = self.mx - self.c.dx - x0 + f.off; f.at = (0..=show.len()).min_by_key(|&k| (w(k, &self.c) - t).abs()).unwrap_or(0); }
        let mut enter = false; if self.focus == i { self.anim = true; let mut v = ch; let keys = std::mem::take(&mut self.keys); f.at = f.at.min(v.len()); f.sel = f.sel.min(v.len());
            for k in keys { let (a, b) = (f.at.min(f.sel), f.at.max(f.sel)); let del = |v: &mut Vec<char>, f: &mut Field| { v.drain(a..b); f.at = a; f.sel = a; }; match k {
                Key::Char(c) => { del(&mut v, f); if v.len() < 2000 { v.insert(f.at, c); f.at += 1; f.sel = f.at; } } Key::Space => {} Key::Back => if a != b { del(&mut v, f) } else if f.at > 0 { f.at -= 1; f.sel = f.at; v.remove(f.at); }, Key::Del => if a != b { del(&mut v, f) } else if f.at < v.len() { v.remove(f.at); },
                Key::Left => { f.at = if a != b { a } else { f.at.saturating_sub(1) }; f.sel = f.at; } Key::Right => { f.at = if a != b { b } else { (f.at + 1).min(v.len()) }; f.sel = f.at; } Key::Home => { f.at = 0; f.sel = 0; } Key::End => { f.at = v.len(); f.sel = f.at; } Key::All => { f.sel = 0; f.at = v.len(); }
                Key::Copy | Key::Cut => if a != b && !f.secret { self.clip_out = Some(v[a..b].iter().collect()); if k == Key::Cut { del(&mut v, f); } }, Key::Paste => if let Some(p) = &self.clip_in { let p: Vec<char> = p.chars().filter(|c| !c.is_control()).collect(); del(&mut v, f); let n = p.len(); v.splice(f.at..f.at, p); f.at += n; f.sel = f.at; }, Key::Enter => enter = true, Key::Esc => self.focus = 0, k => self.keys.push(k) } } f.s = v.into_iter().collect(); }
        let show: Vec<char> = if f.secret { vec!['*'; f.s.chars().count()] } else { f.s.chars().collect() }; let w = |a: usize, c: &Canvas| if a == 0 { 0 } else { c.width(&show[..a.min(show.len())].iter().collect::<String>()) + 1 }; let iw = r[2] - 10; let cx = w(f.at, &self.c); if self.focus == i { if cx - f.off > iw - 1 { f.off = cx - iw + 1; } if cx < f.off { f.off = cx; } } else { f.off = 0; }
        let y = r[1] + (r[3] - 10) / 2; let old = self.c.cut([x0 - 1, r[1], iw + 2, r[3]]); if f.s.is_empty() { let s = self.c.fit(hint, iw); self.c.text(x0, y, &s, DIM); } if self.focus == i && f.at != f.sel { let (a, b) = (w(f.at.min(f.sel), &self.c), w(f.at.max(f.sel), &self.c)); self.c.rect(x0 - f.off + a, y, b - a, 10, 0xff4c5578); }
        self.c.text(x0 - f.off, y, &show.iter().collect::<String>(), TX); if self.focus == i && (self.t * 1.6) as i32 % 2 == 0 { self.c.rect(x0 - f.off + cx - 1, y, 1, 9, BRASS); } self.c.clip = old; enter
    }
    pub fn slider(&mut self, i: u64, r: R) -> Option<f32> { let h = self.hit(i, r); if h.down { Some(sat((self.mx - self.c.dx - r[0]) as f32 / r[2] as f32)) } else { None } }
    // область с прокруткой: вернёт сдвиг. full: полная высота содержимого
    pub fn scroll(&mut self, i: u64, r: R, full: i32, paper: bool) -> i32 {
        let max = (full - r[3]).max(0) as f32; let mut v = self.scroll.get(&i).copied().unwrap_or(0.0); let q = [r[0] + self.c.dx, r[1] + self.c.dy, r[2] + 8, r[3]]; if has(q, self.mx, self.my) && self.free(self.mx, self.my) && self.wheel != 0.0 { v += self.wheel * 24.0; self.wheel = 0.0; } let bar = [r[0] + r[2] + 1, r[1], 6, r[3]];
        if max > 0.0 { let h = ((r[3] * r[3]) as f32 / full as f32).max(12.0); let k = id("bar", i as usize); let p = self.hit(k, bar); if p.down { v = ((self.my - self.c.dy - r[1]) as f32 - h / 2.0) / (r[3] as f32 - h) * max; } v = clamp(v, 0.0, max); self.c.rect(bar[0] + 2, r[1] + (v / max * (r[3] as f32 - h)) as i32, 3, h as i32, if paper { 0xffb9a988 } else if p.over || p.down { 0xff8f9ac6 } else { 0xff59618a }); } else { v = 0.0; }
        self.scroll.insert(i, v); v as i32
    }
    pub fn top(&mut self, i: u64) { self.scroll.remove(&i); }
}

// ---------- головы и фигурки кентов ----------
pub fn rng(seed: u32) -> impl FnMut() -> f32 { let mut s = seed; move || { s = (s ^ s >> 15).wrapping_mul(1 | s); s ^= s.wrapping_add((s ^ s >> 7).wrapping_mul(61 | s)); (s ^ s >> 14) as f32 / 4294967296.0 } }
pub fn hash(s: &str) -> u32 { s.chars().fold(2166136261u32, |h, c| (h ^ c as u32).wrapping_mul(16777619)) }
pub fn body(n: &str) -> Body { let s = crate::skin::of(n); Body { no: s.0, slim: s.1.slim } }
impl Canvas {
    pub fn face(&mut self, x: i32, y: i32, k: i32, n: &str, hat: bool, a: f32) { let s = crate::skin::of(n).1; for j in 0..8 { for i in 0..8 { let p = s.face(i, j); let c = (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32; self.rect(x + i as i32 * k, y + j as i32 * k, k, k, at(0xff000000 | c, a)); } } if hat { self.rect(x, y, 8 * k, 2 * k, at(0xffc8293a, a)); self.rect(x + k, y, 3 * k, k, at(0xffe8445a, a)); self.rect(x, y + 2 * k, 8 * k, k, at(0xfff3f5fb, a)); } }
    pub fn hearts(&mut self, x: i32, y: i32, n: f32, max: i32) { const H: [&[u8]; 7] = [b".##.##.", b"#######", b"#######", b"#######", b".#####.", b"..###..", b"...#..."]; let g = |a: i32, b: i32| a >= 0 && b >= 0 && a < 7 && b < 7 && H[b as usize][a as usize] == b'#'; for q in 0..max { let v = n - q as f32; for j in -1..8 { for i in -1..8 { let on = g(i, j); if !on && !g(i - 1, j) && !g(i + 1, j) && !g(i, j - 1) && !g(i, j + 1) { continue; } self.dot(x + q * 9 + 1 + i, y + j + 1, if !on { OUT } else if v >= 1.0 || (v >= 0.5 && i < 4) { if i == 1 && j == 1 { 0xffffc4c9 } else if i + j > 7 { 0xffa81d33 } else { 0xffe63a50 } } else { 0xff2f3349 }); } } } }
    pub fn xp(&mut self, x: i32, y: i32, p: f32, w: i32) { let f = (sat(p) * (w - 2) as f32).round() as i32; self.rect(x + 1, y, w - 2, 6, OUT); self.rect(x, y + 1, w, 4, OUT); for i in 0..w - 2 { let (on, g) = (i < f, i % 11 == 10); self.rect(x + i + 1, y + 1, 1, 4, if on { if g { 0xff7fae22 } else { LIME } } else if g { 0xff1b2414 } else { 0xff2b3a1c }); if on && !g { self.dot(x + i + 1, y + 1, 0xffefffb0); self.dot(x + i + 1, y + 4, 0xff8cc02a); } } if f > 1 && f < w - 2 { self.rect(x + f, y + 1, 1, 4, 0xfffbffe6); } }
}

// ---------- медная кнопка: зеленеет, если давно не играл, патину стираешь мышкой ----------
const COP: [[u32; 6]; 5] = [[0x6e2c1e, 0x96432e, 0xbd5a3e, 0xd9714c, 0xee9164, 0xffc096], [0x5a4034, 0x77564a, 0x946f5a, 0xad866b, 0xc59f80, 0xe2c4a4], [0x36564a, 0x4a7362, 0x5d8f78, 0x73a68b, 0x8dbd9f, 0xb4dabd], [0x1a5a4c, 0x287862, 0x37977b, 0x4db191, 0x6cccaa, 0xa4ecca], [0x1c1f2e, 0x282c40, 0x33384f, 0x3d435d, 0x4c5371, 0x6a7295]];
const BW: usize = 150; const BH: usize = 38; const TH: usize = 4; const CW: usize = BW + 20; const CH: usize = 8 + BH + TH + 24;
struct Flake { x: f32, y: f32, vx: f32, vy: f32, c: u32, t: f32 }
pub struct Copper { n1: Vec<f32>, n2: Vec<f32>, scr: Vec<bool>, im: Vec<u32>, fl: Vec<Flake>, label: String, age: f32, fill: f32, pub dn: i32, pub hot: i32, pub sweep: f32, days: i32, dirty: bool }
impl Copper {
    pub fn new() -> Copper {
        let lat = |s: u32, c: f32| { let mut q = rng(s); let g: Vec<f32> = (0..4096).map(|_| q()).collect(); move |x: f32, y: f32| { let (x, y) = (x / c, y / c); let (a, b) = (x as usize, y as usize); let (u, v) = (x - a as f32, y - b as f32); let e = |i: usize, j: usize| g[(j & 63) * 64 + (i & 63)]; mix(mix(e(a, b), e(a + 1, b), u), mix(e(a, b + 1), e(a + 1, b + 1), u), v) } }; let (a, b, c) = (lat(3, 11.0), lat(4, 5.0), lat(9, 2.2)); let mut r = rng(7); let (mut n1, mut n2) = (vec![], vec![]);
        for y in 0..BH { for x in 0..BW { let e = x.min(BW - 1 - x).min(y).min(BH - 1 - y); let (x, y) = (x as f32, y as f32); n1.push(r() * 0.55 + b(x * 0.5, y * 2.2) * 0.45); n2.push(sat((a(x, y) * 0.5 + b(x, y) * 0.32 + c(x, y) * 0.18 - 0.22) / 0.56 - if e < 5 { 0.16 } else { 0.0 })); } }
        Copper { n1, n2, scr: vec![false; BW * BH], im: vec![0; CW * CH], fl: vec![], label: String::new(), age: 0.0, fill: 1.0, dn: 0, hot: 0, sweep: -1.0, days: 0, dirty: true }
    }
    pub fn set(&mut self, label: &str, fill: f32, days: i32) { if label != self.label { self.label = label.replace(' ', "  "); } if fill != self.fill { self.fill = fill; self.dirty = true; } if days != self.days { self.days = days; self.age = sat(days as f32 / 40.0); self.scr.fill(false); self.dirty = true; } }
    pub fn press(&mut self, hot: i32, dn: i32) { if (hot, dn) != (self.hot, self.dn) { self.hot = hot; self.dn = dn; self.dirty = true; } }
    fn pat(&self, i: usize) -> f32 { if self.scr[i] || self.age == 0.0 { 0.0 } else { sat((self.age * 1.45 - self.n2[i]) * 2.6 + 0.12) } }
    pub fn scrape(&mut self, cx: i32, cy: i32) -> i32 { if self.age == 0.0 || self.fill < 1.0 { return 0; } let mut n = 0; for y in (cy - 6).max(0)..(cy + 6).min(BH as i32) { for x in (cx - 6).max(0)..(cx + 6).min(BW as i32) { if (x - cx).pow(2) + (y - cy).pow(2) > 36 { continue; } let i = y as usize * BW + x as usize; if self.scr[i] { continue; } let p = self.pat(i); self.scr[i] = true; if p > 0.2 { n += 1; if rnd() < 0.28 && self.fl.len() < 140 { self.fl.push(Flake { x: x as f32 + 10.0, y: y as f32 + 8.0, vx: (rnd() - 0.5) * 26.0, vy: -rnd() * 22.0, c: COP[1 + ((p * 3.0) as usize).min(2)][2 + pick(3)], t: 0.0 }); } } } } if n > 0 { self.dirty = true; } n }
    pub fn clean(&self) -> f32 { if self.age == 0.0 { return 1.0; } let n = (0..BW * BH).step_by(3); let all = n.clone().count(); n.filter(|&i| self.pat(i) < 0.2).count() as f32 / all as f32 }
    pub fn busy(&self) -> bool { self.sweep >= 0.0 || !self.fl.is_empty() }
    pub fn tick(&mut self, dt: f32) { if self.sweep >= 0.0 { self.sweep += dt * 260.0; if self.sweep > BW as f32 + 60.0 { self.sweep = -1.0; } self.dirty = true; } if !self.fl.is_empty() { self.dirty = true; for f in &mut self.fl { f.t += dt; f.vy += 130.0 * dt; f.x += f.vx * dt; f.y += f.vy * dt; } self.fl.retain(|f| f.y < CH as f32 && f.t < 2.0); } }
    pub fn draw(&mut self, c: &mut Canvas, x: i32, y: i32) {
        if self.dirty || (self.fill > 0.0 && self.fill < 1.0) { self.dirty = false; self.paint(); } c.blit(x - 10, y - 8, &self.im, CW as i32, [0, 0, CW as i32, CH as i32], 1.0);
        // надпись: на меди тёмная, на ещё не залитом железе светлая
        let em = 17.5 * (128.0 / c.ty.width(&self.label, Font::D, 17.5)).min(1.0); let w = c.ty.width(&self.label, Font::D, em); let (tx, ty) = (x as f32 + (BW as f32 - w) / 2.0, (y + self.dn) as f32 + BH as f32 / 2.0 + em * 0.375); let f = if self.fill >= 1.0 { BW as i32 } else { (self.fill * BW as f32) as i32 }; let l = self.label.clone();
        for (r, col) in [([x, y, f, 60], 0xff33130c), ([x + f, y, BW as i32 - f, 60], 0xffcfd5ea)] { let old = c.cut(r); c.put(tx, ty, &l, col, Font::D, em); c.clip = old; }
    }
    fn paint(&mut self) {
        let mut px = std::mem::take(&mut self.im); px.fill(0); let dn = self.dn as usize; let f = self.fill * (BW as f32 + 10.0) - 5.0; let cut = 3usize; let cop = |a: usize, b: i32| 0xff000000 | COP[a][b.clamp(0, 5) as usize]; let edge = |y: usize| f + (self.n1[(y % BH) * BW] - 0.5) * 9.0; let iron = |x: usize, y: usize| x as f32 > edge(y);
        for y in dn..BH + TH { for x in 0..BW { let dx = x.min(BW - 1 - x); let (yt, yb) = (y - dn, BH + TH - 1 - y); if dx + yt.min(yb) < cut { continue; } let e = dx == 0 || yb == 0 || dx + yb == cut || dx + yt == cut; px[(y + 8) * CW + x + 10] = if e { OUT } else { cop(if iron(x, y.min(BH - 1)) { 4 } else { 0 }, if yb == 1 { 0 } else { 1 }) }; } }
        for y in 0..BH { for x in 0..BW { let (dx, dy) = (x.min(BW - 1 - x) as i32, y.min(BH - 1 - y) as i32); let d = dx.min(dy).min(dx + dy - cut as i32); if d < 0 { continue; } let i = y * BW + x; let c = if d == 0 { OUT } else {
            let ir = iron(x, y); let p = if ir { 0.0 } else { self.pat(i) }; let st = if ir { 4 } else { ((p * 3.99) as usize).min(3) }; let up = (y < BH / 2 && dy <= dx) || (x < BW / 2 && dx < dy); let n = self.n1[i]; let mut b = if n < 0.3 { 2 } else if n < 0.74 { 3 } else { 4 }; if !ir && self.scr[i] && n > 0.5 { b += 1; } if d == 1 { b = if up { 5 } else { 1 }; } else if d == 4 { b = if up { 1 } else { 5 }; } else if d < 4 { b = if up { 4 } else { 3 }; }
            let (rx, ry) = ((dx - 8).abs(), (dy - 8).abs()); if rx < 2 && ry < 2 { let u = if x < BW / 2 { x as i32 - 8 } else { x as i32 - (BW as i32 - 9) } + if y < BH / 2 { y as i32 - 8 } else { y as i32 - (BH as i32 - 9) }; b = if u < 0 { 5 } else if u == 0 { 4 } else { 1 }; }
            if self.sweep >= 0.0 { let q = self.sweep - x as f32 - (BH - y) as f32 * 0.7; if (q > 0.0 && q < 9.0) || (q > 13.0 && q < 16.0) { b += 1; } } b += self.hot; let mut c = cop(st, b); if !ir && self.fill < 1.0 && x as f32 > edge(y) - 3.0 { c = if x as f32 > edge(y) - 1.4 { 0xfffff0b4 } else { 0xffffb347 }; } c };
            px[(y + dn + 8) * CW + x + 10] = c; } }
        for q in &self.fl { if q.x >= 0.0 && q.y >= 0.0 && (q.x as usize) < CW && (q.y as usize) < CH { px[q.y as usize * CW + q.x as usize] = 0xff000000 | q.c; } } self.im = px;
    }
}

// ---------- вывеска на цепях: качается сдвигом строк ----------
const SW: i32 = 172; const SH: i32 = 72;
pub struct Sign { im: Canvas, a: f32, v: f32, t: f32, drop: f32, dv: f32, pub show: bool, pub s: String, pub r: R }
impl Sign {
    pub fn new() -> Sign { Sign { im: Canvas::new(), a: 0.0, v: 0.0, t: 0.0, drop: -(SH as f32) - 4.0, dv: 0.0, show: false, s: String::new(), r: [0; 4] } }
    pub fn set(&mut self, s: &str) {
        self.s = s.into(); let c = &mut self.im; let k = c.k; c.begin(SW, SH, k); c.px.fill(0); let l = c.wrap(s, 132); let w = l.iter().map(|l| c.width(l)).max().unwrap_or(0).max(70) + 18; let h = l.len() as i32 * 10 + 11; let (x, y) = (SW - 8 - w, 18); let mut r = rng(hash(s) | 1); self.r = [x, y, w, h]; const P: [u32; 4] = [0xff5d4026, 0xff6b4a2d, 0xff775434, 0xff84603d];
        for cx in [x + 9, x + w - 12] { for j in 0..y + 2 { match j % 5 { 0 => c.dot(cx + 1, j, 0xffa3aac4), 3 => c.dot(cx + 1, j, 0xffa3aac4), 4 => c.dot(cx + 1, j, 0xffc9cfe4), _ => { c.dot(cx, j, 0xff6b7290); c.dot(cx + 2, j, 0xff4d536e); } } } }
        for j in 0..h { let mut k = (r() * 4.0) as usize; let mut n = 0.0; for i in 0..w { let (dx, dy) = (i.min(w - 1 - i), j.min(h - 1 - j)); let d = dx.min(dy).min(dx + dy - 1); if d < 0 { continue; } if n <= 0.0 { k = (r() * 4.0) as usize; n = 4.0 + r() * 16.0; } n -= 1.0; c.dot(x + i, y + j, if d == 0 { 0xff1f130a } else if j == 1 { 0xffa87f54 } else if j == h - 2 { 0xff3f2a18 } else if (j - 1) % 10 == 9 && l.len() > 1 { 0xff442d1a } else { P[k.min(3)] }); } }
        for (a, b) in [(4, 4), (w - 6, 4), (4, h - 6), (w - 6, h - 6)] { c.dot(x + a, y + b, 0xffc9cfe4); c.rect(x + a + 1, y + b, 1, 2, 0xff6b7290); c.dot(x + a, y + b + 1, 0xff6b7290); } for (i, s) in l.iter().enumerate() { let q = c.width(s); c.text(x + (w - q) / 2, y + 5 + i as i32 * 10, s, 0xffffeccb); }
    }
    pub fn kick(&mut self) { self.v += 20.0; }
    pub fn busy(&self) -> bool { (self.show && self.drop < 0.0) || (!self.show && self.drop > -(SH as f32) - 4.0) }
    pub fn tick(&mut self, dt: f32) { self.t += dt; let n = (dt / 0.02).ceil().max(1.0) as i32; for _ in 0..n { let d = dt / n as f32; self.v += (-9.0 * self.a - 0.75 * self.v + (self.t * 0.9).sin() * 5.0) * d; self.a += self.v * d; if self.show && self.drop < 0.0 { self.dv += 420.0 * d; self.drop += self.dv * d; if self.drop >= 0.0 { self.drop = 0.0; if self.dv > 60.0 { self.v += self.dv * 0.1; self.dv *= -0.22; self.drop = -0.01; } } } else if self.busy() { self.drop -= 190.0 * d; self.dv = 0.0; } } }
    pub fn draw(&mut self, c: &mut Canvas, x: i32, y: i32) { if self.drop <= -(SH as f32) { return; } if self.im.k != c.k { self.im.k = c.k; self.im.px.clear(); let s = self.s.clone(); self.set(&s); } let k = c.k; let d = (self.drop * k as f32).round() as i32; let e = (self.r[1] + self.r[3]) * k; let n = (SW * k) as usize; for j in 0..e { if j + d >= 0 { c.line(x * k + (self.a * k as f32 * j as f32 / e as f32).round() as i32, y * k + j + d, &self.im.px[j as usize * n..][..n]); } } }
}
// ---------- гирлянда ----------
pub fn garland(c: &mut Canvas, y0: i32, t: f32, night: bool) {
    const C: [[u32; 2]; 5] = [[0xffff4d57, 0xffa3202f], [0xffffd34d, 0xffb07c1c], [0xff59e08a, 0xff1f8a4a], [0xff5cb8ff, 0xff1f63a8], [0xffff86d0, 0xffa93b7e]]; let k = (t * 2.2) as i32; let n = (c.w as f32 / 78.0).round().max(1.0) as i32; let s = c.w as f32 / n as f32; let mut b = 0;
    let curve = |q: f32| (1.0 + (1.0 - q * q) * 9.0).round() as i32; for i in 0..n { let mut p: Option<i32> = None; for x in 0..=s as i32 { let y = curve(x as f32 / s * 2.0 - 1.0); let o = p.unwrap_or(y); c.rect((i as f32 * s + x as f32).round() as i32, y0 + o.min(y), 1, (o - y).abs().max(1), 0xff1b3a2c); p = Some(y); }
        for j in 0..6 { let q = (j as f32 + 0.5) / 6.0; let y = y0 + curve(q * 2.0 - 1.0); let x = (i as f32 * s + q * s).round() as i32; let l = C[b as usize % 5]; let lit = (b + k / 2) % 3 != 0; if lit && night { c.rect(x - 3, y, 7, 8, at(l[0], 0.16)); c.rect(x - 2, y - 1, 5, 10, at(l[0], 0.16)); } c.rect(x - 1, y + 1, 2, 1, 0xff23503b); let q = l[!lit as usize]; c.rect(x - 1, y + 2, 2, 4, q); c.rect(x - 2, y + 3, 4, 2, q); if lit { c.dot(x - 1, y + 3, 0xffffffff); } b += 1; } }
}
