// Шрифты интерфейса, те же, что у Millida: Geist для текста, Unbounded для заголовков (оба SIL OFL 1.1, лицензия внутри файлов).
// Буквы рисуются в настоящих пикселях экрана, а не в крупных, поэтому край у них гладкий.
use ab_glyph::{point, Font as _, FontRef, Glyph, GlyphId, PxScale};
use std::{collections::HashMap, rc::Rc};
#[derive(Clone, Copy, PartialEq, Eq, Hash)] pub enum Font { T, D }
pub struct Bit { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub a: Vec<u8> } // сдвиг от точки на строке и покрытие
pub struct Type { f: [FontRef<'static>; 2], adv: HashMap<(char, Font), (GlyphId, f32)>, bits: HashMap<(char, Font, u32, u8), Rc<Bit>> }
impl Type {
    pub fn new() -> Type { let f = |b: &'static [u8]| FontRef::try_from_slice(b).expect("шрифт"); Type { f: [f(include_bytes!("../data/geist.ttf")), f(include_bytes!("../data/unbounded.ttf"))], adv: HashMap::new(), bits: HashMap::new() } }
    fn of(&self, c: char, f: Font) -> (GlyphId, f32) { if let Some(v) = self.adv.get(&(c, f)) { return *v; } let q = &self.f[f as usize]; let g = q.glyph_id(c); if g.0 == 0 { return (g, 0.3); } (g, q.h_advance_unscaled(g) / q.units_per_em().unwrap_or(1000.0)) }
    pub fn width(&self, s: &str, f: Font, em: f32) -> f32 { s.chars().map(|c| self.of(c, f).1).sum::<f32>() * em }
    // буква размером em точек; bin: четверть точки, на которую она сдвинута вправо
    pub fn glyph(&mut self, c: char, f: Font, em: f32, bin: u8) -> (Rc<Bit>, f32) {
        let (g, adv) = self.of(c, f); self.adv.insert((c, f), (g, adv)); let key = (c, f, (em * 16.0) as u32, bin); if let Some(b) = self.bits.get(&key) { return (b.clone(), adv * em); } if self.bits.len() > 6000 { self.bits.clear(); }
        let q = &self.f[f as usize]; let k = em * q.height_unscaled() / q.units_per_em().unwrap_or(1000.0); let mut b = Bit { x: 0, y: 0, w: 0, h: 0, a: vec![] };
        if g.0 != 0 { if let Some(o) = q.outline_glyph(Glyph { id: g, scale: PxScale::from(k), position: point(bin as f32 / 4.0, 0.0) }) { let r = o.px_bounds(); let (w, h) = (r.width() as i32, r.height() as i32); b = Bit { x: r.min.x as i32, y: r.min.y as i32, w, h, a: vec![0; (w * h) as usize] }; o.draw(|x, y, v| if let Some(p) = b.a.get_mut((y as i32 * w + x as i32) as usize) { *p = (v * 255.0 + 0.5).min(255.0) as u8; }); } }
        let b = Rc::new(b); self.bits.insert(key, b.clone()); (b, adv * em)
    }
}
#[cfg(test)] mod t { use super::*;
    #[test] fn all_letters() { let mut t = Type::new(); for f in [Font::T, Font::D] { for c in ('а'..='я').chain('А'..='Я').chain('a'..='z').chain('0'..='9').chain("ёЁіїєґ«»—…№%.,:!?×+-/()".chars()) { let (b, a) = t.glyph(c, f, 16.0, 0); assert!(b.w > 0 && a > 1.0, "нет буквы {c}"); } } assert!((t.width("Играть", Font::D, 20.0) / t.width("Играть", Font::D, 10.0) - 2.0).abs() < 0.01); }
}
