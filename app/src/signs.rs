// Надписи на вывесках рынка. В данных мира их текста нет, переписаны со скрина. Буквы игры, размером под табличку и в полном разрешении окна, поэтому читаются.
// Поменять надпись: строка ниже, \n это новая строка на табличке.
use crate::{app::*, places::PLACES, scene::at, ui::*};
// где висит, поворот как в игре (4 смотрит на запад, шаг 22.5 градуса), цвет, текст
pub const SIGNS: [([i32; 3], f32, u32, &str); 21] = [
    ([2189, 70, 187], 4.0, LIGHT, "Сума\nбольшая\nкак будто\nя даун"), ([2189, 70, 188], 4.0, LIGHT, "Ветераны\nхуйня"), ([2189, 70, 189], 4.0, LIGHT, "Морген >\nцой"), ([2189, 70, 190], 4.0, DARK, "Цой\nумер"), ([2189, 70, 191], 4.0, LIGHT, "Когда"), ([2189, 70, 192], 4.0, DARK, "Слава\nНекой\nстране"),
    ([2189, 69, 188], 4.0, DARK, "ДИНАСТИЯ"), ([2189, 69, 189], 3.0, DARK, "Россия\nПутин\nХуйло"), ([2189, 69, 191], 6.0, LIGHT, "Мы не\nпризнаём\nПалестину"), ([2189, 69, 192], 3.0, DARK, "Продам\nгараж"),
    ([2196, 70, 186], 4.0, 0xffa01008, "Обувь\nбез при-\nмесей"), ([2196, 70, 187], 4.0, 0xff7a3c00, "Курага\nвозле\nвокзала"), ([2196, 70, 188], 4.0, 0xffc8ffb4, "Пицца\nчетыре\nсосиски\nРЯДОМ"), ([2196, 70, 189], 4.0, 0xff4a0424, "СОСКИ\nКАСКИ\nФАЛОСЫ\nШАРИКИ"), ([2196, 70, 190], 4.0, LIGHT, "Что\nГде\nКогда\nАлье"), ([2196, 70, 191], 4.0, LIGHT, "Скупка\nтаблеток"), ([2196, 70, 192], 4.0, DARK, "Камыш\nна празд-\nник\nчушки"), ([2196, 70, 193], 4.0, 0xffa8ff90, "Скупаю\nбумажки\nс черка-\nшами"),
    ([2196, 69, 187], 3.0, 0xffe2b8ff, "Сбор ве-\nрующих\nв Помуч-\nках"), ([2196, 69, 188], 5.0, 0xff8a3000, "Щен\nдолбоёба\nг. Эря-\nтель"), ([2196, 68, 191], 5.0, DARK, "Продам"),
];
// доски, которые ночью темнеют: буквы на них светлые
const NIGHT: [([i32; 3], u32); 7] = [([2189, 69, 189], LIGHT), ([2196, 70, 187], LIGHT), ([2196, 70, 189], 0xffffa8d8), ([2196, 70, 192], LIGHT), ([2196, 69, 188], LIGHT), ([2196, 68, 191], LIGHT), ([2196, 70, 186], 0xff700400)];
const LIGHT: u32 = 0xfffff4d6; const DARK: u32 = 0xff2a1408;
impl App {
    // рынок стоит у самой камеры и виден с первой секунды, даже пока сборка качается и остальной мир достраивается: надписи вместе с ним
    pub fn signs(&self, u: &mut Ui) {
        if PLACES[self.pl].id != "market" || self.s.cam.is_none() || self.s.flying() || self.s.free.is_some() || self.own() || self.r.is_none() || self.first.is_some() { return; }
        let night = self.night(); for (p, r, c, t) in SIGNS { let c = if night { NIGHT.iter().find(|n| n.0 == p).map_or(c, |n| n.1) } else { c };
            let a = (r * 22.5f32).to_radians(); let o = at([p[0] as f32 + 0.5 - a.sin() * 0.08, p[1] as f32, p[2] as f32 + 0.5 + a.cos() * 0.08]); let (dx, dz) = (a.cos() * 0.4375, a.sin() * 0.4375);
            let q = |k: f32, y: f32| self.s.project([o[0] + dx * k, o[1] + y, o[2] + dz * k]); let (Some(l), Some(r), Some(lo), Some(hi)) = (q(-1.0, 0.3), q(1.0, 0.3), q(0.0, 0.0), q(0.0, 0.625)) else { continue };
            let s = u.c.k as f32; let (w, h) = ((r[0] - l[0]) * s, (lo[1] - hi[1]) * s); if w < 20.0 { continue; } let (cx, top, k) = ((l[0] + r[0]) / 2.0 * s, hi[1] * s, (r[1] - l[1]) * s / w); let lines: Vec<&str> = t.split('\n').collect();
            let wide = lines.iter().map(|l| u.c.pix_w(l)).max().unwrap_or(1) as f32; let tall = (lines.len() * 9 - 2) as f32; let p = (w * 0.9 / wide).min(h / tall).min(h / 18.0); let y = top + (h - tall * p) / 2.0;
            for (i, l) in lines.iter().enumerate() { let x = cx - u.c.pix_w(l) as f32 * p / 2.0; u.c.pix_at(x, y + i as f32 * 9.0 * p, p, l, c, |x| (x - cx) * k); }
        }
    }
}
#[cfg(test)] mod t { use super::*; #[test] fn every_letter_is_drawn() { let c = Canvas::new(); for (_, _, _, t) in SIGNS { assert!(!t.trim().is_empty()); for l in t.split('\n') { assert!(c.pix_w(l) <= 56, "{l}: буквы будут мелкие, подели строку"); assert!(l.chars().all(|q| q == ' ' || c.knows(q)), "{l}"); } } } }
