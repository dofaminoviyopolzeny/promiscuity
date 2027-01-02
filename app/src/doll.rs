// Игрок как в самом Minecraft: та же модель, те же размеры, скин 64x64 с накладками, руки и ноги гнутся. Рисуется отдельно от мира, в полном разрешении окна.
// Здесь только кости и грани, видеокарта в render.rs, танцы в emote.rs.
use crate::{emote::*, math::*, scene::{glass_px, Person}};
// грань: угол, две стороны, место в скине. k: во сколько раз дальний край выше ближнего, у согнутых рук бока косые
#[repr(C)] #[derive(Clone, Copy)] pub struct Face { pub p: V3, pub uv: f32, pub a: V3, pub sz: f32, pub b: V3, pub k: f32 }
pub const MOST: usize = 4096; const SKIN: f32 = 0.0; const FLAT: f32 = 1.0; const SHADE: f32 = 2.0; const GHOST: f32 = 3.0;
#[derive(Clone, Copy)] struct X { q: Q4, t: V3, s: f32 }
impl X {
    fn at(&self, v: V3) -> V3 { add(self.t, qrot(self.q, scale(v, self.s))) } fn go(&self, v: V3) -> X { X { t: self.at(v), ..*self } } fn turn(&self, q: Q4) -> X { X { q: qmul(self.q, q), ..*self } }
    // повернуть вокруг точки
    fn about(&self, c: V3, q: Q4) -> X { self.go(c).turn(q).go(scale(c, -1.0)) }
}
struct Pen<'a> { out: &'a mut Vec<Face>, v0: f32, ghost: f32 }
impl Pen<'_> {
    fn face(&mut self, m: &X, p: V3, a: V3, b: V3, k: f32, uv: [f32; 4]) { let (p, a, b) = (m.at(p), scale(qrot(m.q, a), m.s), scale(qrot(m.q, b), m.s)); let kind = if p[1] + (a[1] + b[1]) * 0.5 > self.ghost { GHOST } else { SKIN }; self.out.push(Face { p, a, b, k, uv: uv[0] + (uv[1] + self.v0) * 128.0, sz: uv[2] + 32.0 + (uv[3] + 32.0) * 65.0 + kind * 4225.0 }); }
    // ящик из модели игры: угол развёртки, место, размер, насколько раздут. Верх и низ могут быть скошены: y сдвигается на t пикселей за пиксель назад. Какие торцы рисовать, говорят up и down
    fn bx(&mut self, m: &X, uv: [f32; 2], o: V3, s: V3, full: [f32; 2], g: f32, slant: [f32; 2], ends: [bool; 2]) {
        let (x0, x1, z0, z1) = (o[0] - g, o[0] + s[0] + g, o[2] - g, o[2] + s[2] + g); let (w, h, d) = (s[0], s[1], s[2]); let zc = o[2] + d / 2.0; let (y0, y1) = (o[1] - if ends[0] { g } else { 0.0 }, o[1] + h + if ends[1] { g } else { 0.0 });
        let top = |z: f32| y0 + slant[0] * (z - zc); let low = |z: f32| y1 + slant[1] * (z - zc); let (u, v, v1) = (uv[0], uv[1], uv[1] + d + full[0]); let (ta, tb, ha, hb) = (top(z0), top(z1), low(z0) - top(z0), low(z1) - top(z1)); let (dx, dz) = (x1 - x0, z1 - z0);
        self.face(m, [x0, ta, z0], [dx, 0.0, 0.0], [0.0, ha, 0.0], 1.0, [u + d, v1, w, h]); self.face(m, [x1, tb, z1], [-dx, 0.0, 0.0], [0.0, hb, 0.0], 1.0, [u + 2.0 * d + w, v1, w, h]);
        self.face(m, [x0, tb, z1], [0.0, ta - tb, -dz], [0.0, hb, 0.0], ha / hb.max(1e-3), [u, v1, d, h]); self.face(m, [x1, ta, z0], [0.0, tb - ta, dz], [0.0, ha, 0.0], hb / ha.max(1e-3), [u + d + w, v1, d, h]);
        if ends[0] { self.face(m, [x0, y0, z1], [dx, 0.0, 0.0], [0.0, 0.0, -dz], 1.0, [u + d, v, w, d]); } if ends[1] { self.face(m, [x0, y1, z0], [dx, 0.0, 0.0], [0.0, 0.0, dz], 1.0, [u + d + w, v + d, w, -d]); } let _ = full[1];
    }
    // рука, нога или туловище: два куска по шесть пикселей, стык под половинным углом. c: высота сгиба, low: гнётся нижняя половина (у туловища верхняя)
    fn limb(&mut self, m: &X, uv: [[f32; 2]; 2], o: V3, w: f32, bend: f32, low: bool) {
        let c = [0.0, o[1] + 6.0, 0.0]; let t = clamp((bend / 2.0).tan(), -2.4, 2.4); let b = m.about(c, qax(0, bend)); let (up, dn, k) = if low { (*m, b, t) } else { (b, *m, -t) };
        for (uv, g) in [(uv[0], 0.0), (uv[1], 0.25)] { self.bx(&up, uv, o, [w, 6.0, 4.0], [0.0, 12.0], g, [0.0, -k], [true, false]); self.bx(&dn, uv, [o[0], o[1] + 6.0, o[2]], [w, 6.0, 4.0], [6.0, 12.0], g, [k, 0.0], [false, true]); }
    }
}
fn rgb(c: [u32; 3]) -> f32 { (c[0] << 16 | c[1] << 8 | c[2]) as f32 }
// человек в грани. Ноль высоты стоит на земле, рост 1.875 блока, как в игре
pub fn draw(h: &Person, pose: &Pose, out: &mut Vec<Face>) {
    let w = pose[ALL]; let up = h.lift(); let k = 0.9375 / 16.0; let root = X { q: qax(1, std::f32::consts::PI + h.rot), t: [h.p[0], h.p[1] + up, h.p[2]], s: 1.0 };
    let root = if h.prone { root.turn(qmul(qax(2, h.roll), qax(0, h.pitch - std::f32::consts::FRAC_PI_2))).go([0.0, -0.9, 0.0]) } else { root.go(w.p).about([0.0, 0.7, 0.0], w.q) };
    // y вниз, x влево: дальше всё в пикселях модели
    let m = X { q: qmul(root.q, qax(2, std::f32::consts::PI)), t: root.at([0.0, 1.501 * 0.9375, 0.0]), s: k }; let ghost = if h.part < 1.0 { h.p[1] + h.part * 1.95 } else { 1e9 };
    if !h.prone && h.part > 0.3 { let r = 0.52 * (1.0 - up * 0.3); let c = root.at([0.0, 0.2, 0.0]); out.push(Face { p: [c[0] - r, h.p[1] + 0.03, c[2] - r], a: [2.0 * r, 0.0, 0.0], b: [0.0, 0.0, 2.0 * r], k: 1.0, uv: 0.0, sz: 33.0 + 33.0 * 65.0 + SHADE * 4225.0 }); }
    let mut n = Pen { out, v0: h.look.no as f32 * 64.0, ghost }; let chest = m.go(pose[CHEST].p).turn(pose[CHEST].q); let top = chest.about([0.0, 6.0, 0.0], qax(0, w.bend)); let set = |m: &X, i: usize| m.go(pose[i].p).turn(pose[i].q); let aw = if h.look.slim { 3.0 } else { 4.0 };
    n.limb(&chest, [[16.0, 16.0], [16.0, 32.0]], [-4.0, 0.0, -2.0], 8.0, w.bend, false); n.limb(&set(&m, RL), [[0.0, 16.0], [0.0, 32.0]], [-2.0, 0.0, -2.0], 4.0, pose[RL].bend, true); n.limb(&set(&m, LL), [[16.0, 48.0], [0.0, 48.0]], [-2.0, 0.0, -2.0], 4.0, pose[LL].bend, true);
    n.limb(&set(&top, RA), [[40.0, 16.0], [40.0, 32.0]], [1.0 - aw, -2.0, -2.0], aw, pose[RA].bend, true); n.limb(&set(&top, LA), [[32.0, 48.0], [48.0, 48.0]], [-1.0, -2.0, -2.0], aw, pose[LA].bend, true);
    let head = set(&top, HEAD); for (u, g) in [(0.0, 0.0), (32.0, 0.5)] { n.bx(&head, [u, 0.0], [-4.0, -8.0, -4.0], [8.0; 3], [0.0, 8.0], g, [0.0; 2], [true; 2]); }
    if h.wings > 0.0 { n.v0 = crate::skin::WINGS as f32 * 64.0; let o = h.wings; let (x, z) = (mix(0.262, 0.349, o), mix(0.262, 1.5, o) + (h.t * 5.0).sin() * 0.03 * o); for s in [1.0f32, -1.0] { let b = top.go([5.0 * s, 0.0, 2.0]).turn(euler(x, 0.0, -z * s)); n.bx(&b, [22.0, 0.0], [if s > 0.0 { -10.0 } else { 0.0 }, 0.0, 0.0], [10.0, 20.0, 2.0], [0.0, 20.0], 1.0, [0.0; 2], [true; 2]); } }
    // пиксельные очки на лице
    if let Some(v) = h.glass { let g = 0.44; for r in 0..5 { for q in 0..26 { let w = glass_px(r, q); if w == 0 { continue; } let p = head.at([(12.5 - q as f32) * g + g / 2.0, -(4.9 - r as f32 * g + v), -4.9]); n.out.push(Face { p, a: qrot(head.q, [-g * k, 0.0, 0.0]), b: qrot(head.q, [0.0, g * k, 0.0]), k: 1.0, uv: rgb(if w == 2 { [244, 247, 255] } else { [14, 14, 20] }), sz: 33.0 + 33.0 * 65.0 + FLAT * 4225.0 }); } } }
}

// ---------- позы без эмоции ----------
// куда смотрят плечо и предплечье (или бедро и голень). Отсюда поворот и сгиб. fwd: сустав гнётся вперёд, как локоть
fn aim(u: V3, f: V3, fwd: bool) -> (Q4, f32) { let (u, f) = (norm(u), norm(f)); let c = clamp(dot(u, f), -1.0, 1.0); let mut w = sub(f, scale(u, c)); if len(w) < 1e-3 { w = [0.0, 0.0, if fwd { -1.0 } else { 1.0 }]; w = sub(w, scale(u, dot(w, u))); } let w = norm(w); let z = if fwd { scale(w, -1.0) } else { w }; (basis(cross(u, z), u, z), if fwd { -c.acos() } else { c.acos() }) }
fn basis(x: V3, y: V3, z: V3) -> Q4 { let t = x[0] + y[1] + z[2]; let q = if t > 0.0 { let s = (t + 1.0).sqrt() * 2.0; [(y[2] - z[1]) / s, (z[0] - x[2]) / s, (x[1] - y[0]) / s, s / 4.0] } else if x[0] > y[1] && x[0] > z[2] { let s = (1.0 + x[0] - y[1] - z[2]).sqrt() * 2.0; [s / 4.0, (x[1] + y[0]) / s, (z[0] + x[2]) / s, (y[2] - z[1]) / s] } else if y[1] > z[2] { let s = (1.0 + y[1] - x[0] - z[2]).sqrt() * 2.0; [(x[1] + y[0]) / s, s / 4.0, (y[2] + z[1]) / s, (z[0] - x[2]) / s] } else { let s = (1.0 + z[2] - x[0] - y[1]).sqrt() * 2.0; [(z[0] + x[2]) / s, (y[2] + z[1]) / s, s / 4.0, (x[1] - y[0]) / s] }; q }
// стопы стоят где стояли, колени сгибаются сами
fn leg(hip: V3, foot: V3, knee: V3) -> Bone { let v = sub(foot, hip); let d = clamp(len(v), 2.5, 12.0); let v = norm(v); let half = clamp(d / 12.0, 0.0, 1.0).acos(); let side = norm(sub(knee, scale(v, dot(knee, v)))); let u = add(scale(v, half.cos()), scale(side, half.sin())); let f = sub(scale(v, 2.0 * half.cos()), u); let (q, bend) = aim(u, f, false); Bone { p: hip, q, bend } }
// бёдра, грудь (наклон, поворот, крен), голова, руки плечо и предплечье (правая, левая), стопы, куда смотрят колени
struct Stance { hip: V3, chest: V3, head: V3, r: [V3; 2], l: [V3; 2], feet: [V3; 2], knee: [V3; 2] }
const S: Stance = Stance { hip: [0.0, 12.2, 0.0], chest: [0.0; 3], head: [0.0; 3], r: [[-0.2, 1.0, 0.14], [-0.02, 1.0, -0.34]], l: [[0.2, 1.0, 0.08], [0.04, 1.0, -0.4]], feet: [[-2.6, 24.0, -0.4], [2.7, 24.0, 0.7]], knee: [[-0.25, 0.0, -1.0], [0.25, 0.0, -1.0]] };
pub const IDLES: usize = 9;
const WAYS: [Stance; IDLES] = [
    // вес на одной ноге, рука на поясе
    Stance { hip: [-1.1, 12.25, 0.0], chest: [0.03, 0.16, 0.07], head: [0.02, -0.12, -0.1], r: [[-0.8, 0.72, 0.3], [0.8, 0.62, -0.3]], l: [[0.22, 1.0, 0.1], [0.06, 1.0, -0.42]], feet: [[-1.9, 24.0, 0.6], [3.9, 24.0, -1.5]], knee: [[-0.2, 0.0, -1.0], [0.55, 0.0, -1.0]] },
    // руки скрещены на груди
    Stance { hip: [0.5, 12.3, 0.3], chest: [-0.05, -0.08, -0.03], head: [-0.04, 0.1, 0.05], r: [[0.16, 0.78, -0.72], [0.97, -0.2, 0.0]], l: [[-0.1, 0.94, -0.5], [-0.97, -0.02, -0.04]], feet: [[-3.1, 24.0, -0.6], [2.9, 24.0, 0.8]], ..S },
    // руки в карманах, чуть откинулся
    Stance { hip: [0.9, 12.3, -0.5], chest: [-0.09, -0.1, -0.05], head: [0.1, 0.16, 0.06], r: [[-0.36, 1.0, 0.3], [0.3, 1.0, -0.3]], l: [[0.36, 1.0, 0.3], [-0.3, 1.0, -0.3]], feet: [[-3.4, 24.0, -1.6], [2.0, 24.0, 0.5]], knee: [[-0.5, 0.0, -1.0], [0.2, 0.0, -1.0]] },
    // обе руки на поясе, как герой
    Stance { hip: [0.0, 12.3, 0.0], chest: [-0.07, 0.1, 0.0], head: [-0.06, -0.08, 0.0], r: [[-0.82, 0.68, 0.28], [0.8, 0.62, -0.28]], l: [[0.82, 0.68, 0.28], [-0.8, 0.62, -0.28]], feet: [[-3.5, 24.0, -0.4], [3.5, 24.0, 0.4]], ..S },
    // на корточках, локти на коленях
    Stance { hip: [0.0, 19.2, 3.4], chest: [0.42, 0.0, 0.0], head: [-0.34, 0.1, 0.05], r: [[-0.16, 0.66, -0.75], [0.3, 0.5, -0.9]], l: [[0.16, 0.66, -0.75], [-0.3, 0.62, -0.85]], feet: [[-4.0, 24.0, -0.6], [4.0, 24.0, -0.6]], knee: [[-0.75, -0.2, -1.0], [0.75, -0.2, -1.0]] },
    // расслаблен, смотрит в сторону
    Stance { hip: [0.9, 12.3, 0.0], chest: [0.02, -0.18, -0.06], head: [0.0, 0.34, 0.08], feet: [[-3.2, 24.0, -1.3], [1.9, 24.0, 0.7]], knee: [[-0.5, 0.0, -1.0], [0.2, 0.0, -1.0]], ..S },
    // чешет затылок
    Stance { hip: [-0.9, 12.3, 0.0], chest: [0.0, 0.1, 0.06], head: [0.12, -0.16, -0.14], l: [[0.78, -0.42, 0.1], [-0.74, -0.62, 0.34]], r: [[-0.24, 1.0, 0.12], [0.02, 1.0, -0.36]], feet: [[-2.0, 24.0, 0.5], [3.3, 24.0, -0.9]], ..S },
    // рука на подбородке, вторая под локтем
    Stance { hip: [0.8, 12.3, 0.1], chest: [0.05, -0.14, -0.05], head: [0.1, 0.06, 0.08], r: [[0.14, 0.9, -0.62], [0.3, -0.92, -0.3]], l: [[-0.08, 0.96, -0.5], [-0.97, 0.0, -0.1]], feet: [[-3.0, 24.0, -1.0], [2.1, 24.0, 0.6]], ..S },
    // приветствие: рука поднята
    Stance { hip: [-0.8, 12.3, 0.0], chest: [-0.02, 0.12, 0.08], head: [-0.02, -0.06, -0.1], l: [[0.82, 0.25, -0.35], [0.24, -1.0, -0.2]], r: [[-0.78, 0.74, 0.3], [0.78, 0.64, -0.3]], feet: [[-2.0, 24.0, 0.5], [3.5, 24.0, -1.1]], ..S },
];
// n: какая стойка, t: своё время человека. Он дышит, переносит вес, поглядывает по сторонам. look: куда повёрнута голова к курсору
pub fn idle(n: usize, t: f32, look: [f32; 2]) -> Pose {
    let s = &WAYS[n % IDLES]; let br = (t * 1.9).sin(); let sway = (t * 0.53).sin() + (t * 0.31 + 1.0).sin() * 0.5; let hip = add(s.hip, [sway * 0.28, br * 0.07 + sway.abs() * 0.03, (t * 0.37).cos() * 0.15]); let sh = (t * 0.41).sin() + (t * 0.67 + 2.0).sin() * 0.6;
    let q = euler(s.chest[0] + br * 0.012, s.chest[1] + sh * 0.02, s.chest[2] - sway * 0.018); let on = |v: V3| add(hip, qrot(q, v)); let mut o = stand(); o[CHEST] = Bone { p: on([0.0, -12.0, 0.0]), q, bend: 0.0 };
    let gl = { let k = (t * 0.17).rem_euclid(1.0); let side = if (t * 0.17).floor() as i32 % 3 == 0 { -1.0 } else { 1.0 }; smooth(0.62, 0.68, k) * (1.0 - smooth(0.86, 0.94, k)) * 0.36 * side }; let back = [-q[0], -q[1], -q[2], q[3]];
    // голова и руки крепятся к груди: в draw они уже внутри её поворота
    let nod = if look == [0.0; 2] { [0.0, gl] } else { look }; o[HEAD] = Bone { p: [0.0, br * 0.06, 0.0], q: qmul(qmix([0.0, 0.0, 0.0, 1.0], back, 0.7), euler(s.head[0] + nod[0] + br * 0.01, s.head[1] + nod[1], s.head[2])), bend: 0.0 };
    for (i, a, m) in [(RA, &s.r, -1.0f32), (LA, &s.l, 1.0)] { let w = [m * (0.03 + br * 0.018), 0.0, (t * 0.8 + m).sin() * 0.02]; let wave = if n % IDLES == 8 && i == LA { (t * 5.2).sin() * 0.28 * smooth(0.25, 0.5, (t * 0.4).sin()) } else { 0.0 }; let (q, bend) = aim(add(a[0], w), add(a[1], [wave + w[0], 0.0, w[2]]), true); o[i] = Bone { p: [5.0 * m, 2.0 - br * 0.1, 0.0], q, bend }; }
    for (i, k, m) in [(RL, 0, -1.9f32), (LL, 1, 1.9)] { o[i] = leg(add(hip, [m, 0.0, 0.1]), s.feet[k], s.knee[k]); } o
}
// машет рукой, пока k больше нуля
pub fn wave(p: &mut Pose, t: f32, k: f32) { let (q, bend) = aim([0.85, -0.15, -0.3], [0.2 + (t * 13.0).sin() * 0.4, -1.0, -0.1], true); p[LA] = Bone { p: mix3(p[LA].p, [5.0, 2.0, 0.0], k), q: qmix(p[LA].q, q, k), bend: mix(p[LA].bend, bend, k) }; }
// летит на элитрах: руки вдоль тела, ноги вытянуты
pub fn glide(t: f32) -> Pose { let mut o = stand(); let s = (t * 2.1).sin() * 0.03; o[HEAD].q = euler(-0.75, 0.0, 0.0); for (i, m) in [(RA, 1.0f32), (LA, -1.0)] { o[i].q = euler(0.12, 0.0, (0.28 + s) * m); o[i].bend = -0.2; } for (i, m) in [(RL, 1.0f32), (LL, -1.0)] { o[i].q = euler(0.06 + s * m, 0.0, 0.05 * m); o[i].bend = 0.16; } o }

#[cfg(test)] mod t { use super::*;
    #[test] fn aim_points_where_asked() { for (u, f, w) in [([-0.8, 0.7, 0.3], [0.8, 0.6, -0.3], true), ([0.1, 0.9, -0.4], [0.0, 1.0, 0.5], false)] { let (q, b) = aim(u, f, w); let a = qrot(q, [0.0, 1.0, 0.0]); let e = qrot(q, [0.0, b.cos(), b.sin()]); assert!(len(sub(a, norm(u))) < 1e-3 && len(sub(e, norm(f))) < 1e-3, "{a:?} {e:?}"); } }
    #[test] fn feet_stay_on_the_ground() { for n in 0..IDLES { for i in 0..400 { let t = i as f32 * 0.37; let p = idle(n, t, [0.0; 2]); for (k, l) in [RL, LL].into_iter().enumerate() { let b = p[l]; let e = add(b.p, qrot(b.q, [0.0, 6.0 + 6.0 * b.bend.cos(), 6.0 * b.bend.sin()])); assert!(len(sub(e, WAYS[n].feet[k])) < 0.8, "поза {n}: стопа уехала {:?}", sub(e, WAYS[n].feet[k])); assert!(b.bend > -1e-3); } for a in [RA, LA] { assert!(p[a].bend < 1e-3 && p[a].q.iter().all(|v| v.is_finite())); } } } }
    #[test] fn whole_body_is_drawn() { let mut h = Person::new("a", crate::scene::Body { no: 3, slim: true }); h.p = [0.0; 3]; let mut o = vec![]; draw(&h, &stand(), &mut o); let y: Vec<f32> = o.iter().skip(1).flat_map(|f| [f.p[1], add(f.p, f.b)[1]]).collect(); let (lo, hi) = y.iter().fold((9f32, -9f32), |m, v| (m.0.min(*v), m.1.max(*v))); assert!(lo.abs() < 0.03 && (hi - 1.9).abs() < 0.03, "{lo} {hi}"); assert!(o.len() * 12 < MOST); }
}
