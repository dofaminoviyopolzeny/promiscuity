// Рисует сцену: номера граней, один проход закраски, тень, вода, небо, свечение.
use crate::{cso, gfx::*, math::*, scene::*, world::World};
const BATCH: u32 = 16380;
#[repr(C)] #[derive(Clone, Copy, Default)]
struct Frame { sh_vp: M4, zen: V3, time: f32, mid: V3, build: f32, hor: V3, glow_k: f32, glow: V3, lamp: f32, disc: V3, snow: f32, fog: [f32; 2], sh_texel: f32, bias: f32, sun: V3, star: f32, sun_c: V3, anim: i32, sky: V3, ring: f32, gnd: V3, cover: f32, moon: V3, moon_ph: f32, o: V3, sun_vis: f32, wave: V3, flash: f32, keep: V3, ref_k: f32, poke: [[f32; 4]; 4], poke_k: [f32; 4], cl: V3, sea_y: f32, cs: V3, far_base: f32, cd: V3, veil: f32, fw: V3, p1: f32, rt: V3, p2: f32, up: V3, p3: f32, tan: [f32; 2], off: [f32; 2], sea: [[f32; 4]; 4] }
#[repr(C)] #[derive(Clone, Copy, Default)] struct Pass { vp: M4, eye: V3, clip: f32, px: [f32; 2], ss: f32, mir: f32, res: [f32; 2], steps: i32, bias: f32 }
#[repr(C)] #[derive(Clone, Copy, Default)] struct Post { bd: [f32; 2], sun: [f32; 2], asp: f32, near: f32, far: f32, bloom: f32, edge: f32, dim: f32, levels: f32, ss: f32, res: [f32; 2], p: [f32; 2], foot: [f32; 4], tint: V3, p1: f32, ray: V3, p2: f32 }
// ss: точек на пиксель; slice: сколько граней тени рисовать за кадр (0 = все сразу); lod: с какого расстояния в полёте пропадает мелочь
#[derive(Clone, Copy, PartialEq)] pub struct Quality { pub ss: u32, pub shadow: u32, pub reflect: bool, pub steps: i32, pub slice: u32, pub lod: f32 }
pub const MAX: Quality = Quality { ss: 2, shadow: 4096, reflect: true, steps: 56, slice: 0, lod: 0.0 };
pub const LAP: Quality = Quality { ss: 1, shadow: 2048, reflect: false, steps: 26, slice: 90000, lod: 80.0 };
type Depth = (Srv, Dsv);
struct Targets { w: u32, h: u32, c: Tex, n: Tex, d: Depth, i: Tex, rc: Tex, rd: Depth, ri: Tex, b: [[Tex; 2]; 2], y: Tex, post: Tex, crew: (Tex, Depth) }
struct Scout { view: View, hx: f32, t: Tex, d: Depth, main: Seen, mir: Option<Seen>, jobs: Vec<(bool, Option<[f32; 2]>)>, a: f32, e: f32, next: f32, late: u32, turn: u32 }
struct Job { vp: M4, key: [i32; 6], first: bool, r: [Vec<(u32, u32)>; 2] }
struct Chunk { at: usize, lo: V3, hi: V3, k: f32 }
struct FarC { d: [u32; 7], lo: V3, hi: V3 }
struct Shaders { geo: Vs, list: Vs, far: Vs, water: Vs, sea: Vs, full: Vs, sky: Vs, cube: Vs, doll: Vs, pgeo: Ps, pcut: Ps, pfar: Ps, shade: Ps, pwater: Ps, psky: Ps, pcube: Ps, pdoll: Ps, bright: Ps, blur: Ps, rays: Ps, post: Ps, mark: Cs, pack: Cs }
pub struct Hit { pub p: V3, pub t: f32, pub col: V3, pub mat: u32 }

pub struct Render {
    pub world: World, pub q: Quality, pub list: bool, pub on_list: bool, pub stat: (u32, u32), s: Shaders, cb: [Buf; 3], idx: Buf, base: Buf, base_n: std::cell::Cell<u32>, il: [Il; 2], cubes: Buf, faces: Buf, crowded: bool, noise: Srv, skins: Option<Srv>, dressed: u32, sam: [Option<Sam>; 5], rs: [Rs; 4], ds: [Ds; 2],
    t: Option<Targets>, sh: Vec<Depth>, sh_vp: M4, sh_key: [i32; 6], sh_dirty: bool, sh_skip: u32, job: Option<Job>, scout: Option<Scout>, chunks: Vec<Chunk>, farc: Vec<FarC>, end: usize, rest: bool,
}
fn noise() -> Vec<u8> {
    const N: usize = 128; let mut a = vec![0f64; N * N]; let sm = |t: f64| t * t * (3.0 - 2.0 * t);
    for (c, w, sd) in [(8usize, 1.0, 11u64), (16, 0.62, 5), (32, 0.42, 77), (64, 0.2, 9)] { let mut x = sd; let g: Vec<f64> = (0..c * c).map(|_| { x = x * 16807 % 2147483647; (x as f64 / 2147483647.0) as f32 as f64 }).collect();
        for y in 0..N { for x in 0..N { let (fx, fy) = (x as f64 / N as f64 * c as f64, y as f64 / N as f64 * c as f64); let (x0, y0) = (fx as usize, fy as usize); let (u, v) = (sm(fx - x0 as f64), sm(fy - y0 as f64)); let at = |i: usize, j: usize| g[(j % c) * c + i % c]; let m = |a: f64, b: f64, t: f64| a + (b - a) * t; a[y * N + x] += w * m(m(at(x0, y0), at(x0 + 1, y0), u), m(at(x0, y0 + 1), at(x0 + 1, y0 + 1), u), v); } } }
    let mut s = a.clone(); s.sort_by(f64::total_cmp); a.iter().map(|v| (s.partition_point(|q| q < v) as f64 / s.len() as f64 * 255.0) as u8).collect()
}
impl Render {
    pub fn new(g: &Gfx, world: World, q: Quality) -> Gr<Render> { {
        let s = Shaders { geo: g.vs(cso!("vs_geo"))?, list: g.vs(cso!("vs_list"))?, far: g.vs(cso!("vs_far"))?, water: g.vs(cso!("vs_water"))?, sea: g.vs(cso!("vs_sea"))?, full: g.vs(cso!("vs_full"))?, sky: g.vs(cso!("vs_sky"))?, cube: g.vs(cso!("vs_cube"))?, doll: g.vs(cso!("vs_doll"))?, pgeo: g.ps(cso!("ps_geo"))?, pcut: g.ps(cso!("ps_cut"))?, pfar: g.ps(cso!("ps_far"))?, shade: g.ps(cso!("ps_shade"))?, pwater: g.ps(cso!("ps_water"))?, psky: g.ps(cso!("ps_sky"))?, pcube: g.ps(cso!("ps_cube"))?, pdoll: g.ps(cso!("ps_doll"))?, bright: g.ps(cso!("ps_bright"))?, blur: g.ps(cso!("ps_blur"))?, rays: g.ps(cso!("ps_rays"))?, post: g.ps(cso!("ps_post"))?, mark: g.cs(cso!("cs_mark"))?, pack: g.cs(cso!("cs_pack"))? };
        // общие индексы: две треугольные половинки на грань, вершин как таковых нет
        let ix: Vec<u16> = (0..BATCH as u16).flat_map(|i| { let v = i * 4; [v, v + 1, v + 2, v + 2, v + 1, v + 3] }).collect(); let idx = g.index(&ix)?;
        let sam = [Some(g.sampler(Pick::Blocks)?), Some(g.sampler(Pick::Shade)?), Some(g.sampler(Pick::Smooth)?), Some(g.sampler(Pick::Repeat)?), Some(g.sampler(Pick::Sharp)?)];
        let m = &world.m; let chunks = (0..m.ncx * m.ncz).filter(|c| m.gr[c * 13 + 13] > m.gr[c * 13]).map(|c| { let (x, z) = ((c % m.ncx) as f32 * m.ch - m.size[0] / 2.0, (c / m.ncx) as f32 * m.ch - m.size[1] / 2.0); Chunk { at: c * 13, lo: [x - 1.0, m.yb[c][0], z - 1.0], hi: [x + m.ch + 1.0, m.yb[c][1], z + m.ch + 1.0], k: 0.0 } }).collect();
        let farc = m.far.iter().map(|f| FarC { d: std::array::from_fn(|i| f[i] as u32), lo: [f[7], f[8], f[9]], hi: [f[10], f[11], f[12]] }).collect(); let end = m.ncx * m.ncz * 13; let noise = g.tex(128, 128, R8, false, Some((&noise(), 128)))?.srv.unwrap();
        let mut r = Render { q, list: true, on_list: false, stat: (0, 0), s, cb: [g.cb::<Frame>()?, g.cb::<Pass>()?, g.cb::<Post>()?], idx, base: g.stream(65536)?, base_n: 0.into(), il: [g.il_base()?, g.il_cube()?], cubes: g.stream(2600 * 48)?, faces: g.stream(crate::doll::MOST * 48)?, crowded: false, noise, skins: None, dressed: 0, sam, rs: [g.raster(0, 0, 0.0)?, g.raster(1, 0, 0.0)?, g.raster(2, 0, 0.0)?, g.raster(1, 3, 1.6)?], ds: [g.deep(false)?, g.deep(true)?], t: None, sh: vec![], sh_vp: [0.0; 16], sh_key: [0; 6], sh_dirty: true, sh_skip: 0, job: None, scout: None, chunks, farc, end, rest: false, world };
        r.quality(g, q)?; Ok(r)
    } }
    pub fn quality(&mut self, g: &Gfx, q: Quality) -> Gr<()> { if q != self.q || self.sh.is_empty() { self.q = q; self.sh.clear(); for _ in 0..if q.slice > 0 { 2 } else { 1 } { self.sh.push(g.depth(q.shadow, q.shadow, true)?); } self.sh_dirty = true; self.job = None; self.t = None; self.scout = None; } Ok(()) }
    fn targets(&mut self, g: &Gfx, w: u32, h: u32, k: u32) -> Gr<()> {
        // кенты в точках окна, а где видеокарта тянет, вдвое мельче: края тогда ровные
        let k = if self.q.ss > 1 && w * h * k * k < 3_000_000 { k * 2 } else { k }; if self.t.as_ref().is_some_and(|t| t.w == w && t.h == h && t.crew.0.w == w * k) { return Ok(()); } self.t = None; self.scout = None; let s = self.q.ss; let hdr = HDR; let (rw, rh) = if self.q.reflect { (w, h) } else { (8, 8) };
        let b = |k: u32| -> Gr<[Tex; 2]> { let (x, y) = ((w / k).max(8), (h / k).max(8)); Ok([g.tex(x, y, hdr, true, None)?, g.tex(x, y, hdr, true, None)?]) };
        self.t = Some(Targets { w, h, c: g.tex(w * s, h * s, hdr, true, None)?, n: g.tex(w * s, h * s, RGBA8, true, None)?, d: g.depth(w * s, h * s, false)?, i: g.tex(w * s, h * s, R32U, true, None)?, rc: g.tex(rw, rh, hdr, true, None)?, rd: g.depth(rw, rh, false)?, ri: g.tex(rw, rh, R32U, true, None)?, b: [b(2)?, b(5)?], y: g.tex((w / 2).max(8), (h / 2).max(8), R8, true, None)?, post: g.tex(w, h, BGRA8, true, None)?, crew: (g.tex(w * k, h * k, RGBA8, true, None)?, g.depth(w * k, h * k, false)?) }); Ok(())
    }
    pub fn image(&self) -> Option<&Tex> { self.t.as_ref().map(|t| &t.post) }
    // слой с кентами, он ложится поверх мира. None: в кадре никого
    pub fn crew(&self) -> Option<&Tex> { self.t.as_ref().filter(|_| self.crowded).map(|t| &t.crew.0) }
    fn cull(&self, m: &M4) -> [[f32; 4]; 6] { std::array::from_fn(|n| { let (i, s) = (n / 2, if n % 2 == 0 { 1.0 } else { -1.0 }); if n == 4 { return [m[2], m[6], m[10], m[14]]; } std::array::from_fn(|k| m[k * 4 + 3] + s * m[k * 4 + i]) }) }
    fn inside(p: &[[f32; 4]; 6], lo: &V3, hi: &V3) -> bool { p.iter().all(|p| (0..3).map(|i| p[i] * if p[i] > 0.0 { hi[i] } else { lo[i] }).sum::<f32>() + p[3] >= 0.0) }
    fn faces(lo: &V3, hi: &V3, d: usize, e: &V3) -> bool { match d { 0 => e[1] < hi[1], 1 => e[1] > lo[1], 2 => e[2] < hi[2], 3 => e[2] > lo[2], 4 => e[0] < hi[0], 5 => e[0] > lo[0], _ => true } }
    // какие куски рисовать: чанки в кадре, ближние вперёд, только стороны, повёрнутые к глазам. Группы 0..5 глухие, 6..11 с дырками, 12 косые
    fn town(&mut self, m: &M4, eye: Option<V3>, dirs: Option<[f32; 6]>, lod: f32) -> [Vec<(u32, u32)>; 2] {
        let p = self.cull(m); let mut l: Vec<usize> = (0..self.chunks.len()).filter(|&i| Self::inside(&p, &self.chunks[i].lo, &self.chunks[i].hi)).collect();
        if let Some(e) = eye { for &i in &l { let c = &mut self.chunks[i]; c.k = (c.lo[0] + c.hi[0] - 2.0 * e[0]).powi(2) + (c.lo[2] + c.hi[2] - 2.0 * e[2]).powi(2); } l.sort_by(|&a, &b| self.chunks[a].k.total_cmp(&self.chunks[b].k)); }
        let (gr, half, d2) = (&self.world.m.gr, &self.world.m.half, lod * lod * 4.0); [(0, 6), (6, 13)].map(|(from, to)| { let mut r: Vec<(u32, u32)> = vec![]; let mut last = u32::MAX;
            for &i in &l { let c = &self.chunks[i]; for n in from..to { let g = c.at + n; let (a, mut b) = (gr[g], gr[g + 1]); if a == b || (n < 12 && !match (&dirs, &eye) { (Some(d), _) => d[n % 6] > 0.0, (_, Some(e)) => Self::faces(&c.lo, &c.hi, n % 6, e), _ => true }) { continue; } if d2 > 0.0 && (dirs.is_some() || c.k > d2) { b = a + half[g][if dirs.is_some() || c.k < d2 * 4.0 { 1 } else { 0 }]; } if a == last { r.last_mut().unwrap().1 += b - a; } else if b > a { r.push((a, b - a)); } if b > a { last = b; } } } r })
    }
    fn land(&self, m: &M4, eye: &V3) -> Vec<(u32, u32)> { let p = self.cull(m); let mut r: Vec<(u32, u32)> = vec![]; for c in self.farc.iter().filter(|c| Self::inside(&p, &c.lo, &c.hi)) { for d in 1..6 { if c.d[d + 1] > c.d[d] && Self::faces(&c.lo, &c.hi, d, eye) { let (a, n) = (c.d[d], c.d[d + 1] - c.d[d]); match r.last_mut() { Some(l) if l.0 + l.1 == a => l.1 += n, _ => r.push((a, n)) } } } } r }
    // начало каждого куска едет через маленький буфер по одному числу на вызов
    fn draw(&self, g: &Gfx, r: &[(u32, u32)]) { {
        let mut d: Vec<(u32, u32)> = vec![]; for &(a, n) in r { let mut k = 0; while k < n { d.push((a + k, (n - k).min(BATCH))); k += BATCH; } } g.feed(&self.il[0], Some(&self.idx), &self.base, 4);
        for d in d.chunks(4096) { let mut at = self.base_n.get(); let mut fresh = false; if at == 0 || at as usize + d.len() > 16384 { at = 0; fresh = true; } let v: Vec<u32> = d.iter().map(|x| x.0).collect(); if !g.write(&self.base, at as usize * 4, bytes(&v), fresh) { return; } self.base_n.set(at + d.len() as u32); for (i, x) in d.iter().enumerate() { g.quads_at(at + i as u32, x.0, x.1); } }
    } }
    fn view(&self, g: &Gfx, w: u32, h: u32) { g.view(w, h) }
    fn shaders(&self, g: &Gfx, v: &Vs, p: &Ps) { g.shaders(v, Some(p)); }
    fn full(&self, g: &Gfx, v: &Vs, p: &Ps) { self.shaders(g, v, p); g.tri(); }
    fn srv(&self, g: &Gfx, slot: u32, s: Option<&Srv>) { g.srv(slot, &[s.cloned()]); }
    fn out(&self, g: &Gfx, r: &[Option<Rtv>], d: Option<&Dsv>) { g.out(r, d); }
    // первый проход: номер видимой грани в каждый пиксель. list: готовый список с этого места, без него рисуем всё, что в кадре
    fn ids(&mut self, g: &Gfx, rt: &Tex, dsv: &Dsv, p: &Pass, mir: bool, list: Option<u8>, building: bool, lod: f32) { {
        self.srv(g, 5, None); g.set(&self.cb[1], p); self.view(g, rt.w, rt.h); self.out(g, &[rt.rtv.clone()], Some(dsv)); g.wipe(rt.rtv.as_ref().unwrap()); g.wipe_depth(dsv); g.set_raster(&self.rs[if mir { 2 } else { 1 }]); g.set_deep(&self.ds[1]);
        if let Some(k) = list { let s = self.scout.as_ref().unwrap(); let s = if k == 0 { &s.main } else { s.mir.as_ref().unwrap() }; self.shaders(g, &self.s.list, &self.s.pcut); g.draw_seen(s); }
        else { let t = self.town(&p.vp, Some(p.eye), None, lod); let l = self.land(&p.vp, &p.eye); self.stat.0 += t.iter().chain([&l]).flatten().map(|r| r.1).sum::<u32>(); self.stat.1 += (t[0].len() + t[1].len() + l.len()) as u32; self.shaders(g, &self.s.geo, if mir { &self.s.pcut } else { &self.s.pgeo }); self.draw(g, &t[0]); if building { let gr = &self.world.m.gr; self.draw(g, &[(gr[self.end], gr[self.end + 1] - gr[self.end])]); } self.shaders(g, &self.s.geo, &self.s.pcut); self.draw(g, &t[1]); self.shaders(g, &self.s.far, &self.s.pfar); self.draw(g, &l); }
        self.out(g, &[], None); g.set_raster(&self.rs[0]);
    } }
    fn seen(&self, g: &Gfx, cap: usize) -> Gr<Seen> { g.seen((self.far_base() as usize + self.world.m.far_quads) / 32 + 2, cap) }
    fn far_base(&self) -> u32 { (self.world.m.quads as u32 + 31) & !31 }
    pub fn forget(&mut self) { self.scout = None; }
    // дома камера только покачивается. Отмечаем грани, видимые с крайних точек качания, и дальше рисуем лишь их: работы в разы меньше
    fn look(&mut self, g: &Gfx, sc: &Scene, fr: &Frame) -> Gr<()> {
        if self.scout.as_ref().is_some_and(|s| s.view != sc.view) { self.scout = None; }
        if self.scout.is_none() {
            let hx = 1.03 + 0.15; let (x, y) = ((sc.w as f32 * self.q.ss as f32 * hx).ceil() as u32, (sc.h as f32 * self.q.ss as f32 * 1.03).ceil() as u32); let p = [[0.0, 0.0], [1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0], [0.5, 0.5], [-0.5, 0.5], [0.5, -0.5], [-0.5, -0.5], [1.0, 1.0], [-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0f32]];
            let mut jobs: Vec<_> = p.iter().map(|&p| (false, Some(p))).collect(); if self.q.reflect { jobs.splice(3..3, p[..7].iter().map(|&p| (true, Some(p)))); } jobs.reverse(); let w = sc.view;
            self.scout = Some(Scout { view: w, hx, t: g.tex(x, y, R32U, true, None)?, d: g.depth(x, y, false)?, main: self.seen(g, 360_000)?, mir: if self.q.reflect { Some(self.seen(g, 200_000)?) } else { None }, jobs, a: w.sway * 1.9 + 0.3, e: w.rise * 0.5 + 0.95, next: 0.0, late: 0, turn: 0 });
        }
        let s = self.scout.as_mut().unwrap(); s.turn += 1; if s.jobs.is_empty() && sc.time > s.next && self.rest { s.jobs.push((false, None)); if s.mir.is_some() { s.jobs.push((true, None)); } s.late += 1; s.next = sc.time + if s.late > 8 { 5.0 } else { 1.1 }; }
        if s.turn % if !self.rest { 3 } else if self.q.slice > 0 { 2 } else { 1 } > 0 { return Ok(()); } let Some((mir, at)) = s.jobs.pop() else { return Ok(()) }; let (hx, t, d) = (s.hx, s.t.clone(), s.d.1.clone()); let first = at.is_some(); let at = at.map(|p| [p[0] * s.a, p[1] * s.e]).unwrap_or(sc.off);
        let c = sc.lens(&sc.spot(&sc.view, at[0], at[1]), 0.0, hx, 1.03, -0.15 / hx, 0.0); let mut f = *fr; f.anim = 0; f.build = 1.0; g.set(&self.cb[0], &f);
        let p = Pass { vp: if mir { c.rp } else { c.vp }, eye: if mir { c.eye2 } else { c.eye }, clip: if mir { SEA + 0.02 } else { -9999.0 }, bias: fr.bias, ..Default::default() }; self.ids(g, &t, &d, &p, mir, None, false, 0.0);
        let more = first && self.scout.as_ref().unwrap().jobs.iter().any(|j| j.0 == mir); let base = self.far_base(); let words = (base as usize + self.world.m.far_quads) as u32 / 32 + 1; let s = self.scout.as_mut().unwrap(); let l = if mir { s.mir.as_mut().unwrap() } else { &mut s.main };
        g.mark(l, &t, &self.s.mark, &self.cb[0], base); if !more { g.pack(l, words, base, &self.s.pack); l.ok = true; }
        g.set(&self.cb[0], fr); Ok(())
    }
    // тень считаем заново, только когда солнце или постройки сдвинулись. На слабой видеокарте по кусочку за кадр
    fn shadow(&mut self, g: &Gfx, sc: &Scene, l: &Light, anim: bool) {
        let fine = self.q.shadow > 3000; let r = if self.q.slice > 0 { 100.0 } else { 1000.0 }; let fc = if fine { [0; 3] } else { sc.view.focus.map(|v| v as i32) }; let k = l.dir.map(|v| (v * r).round() as i32); let key = [k[0], k[1], k[2], fc[0], fc[1], fc[2]]; let now = self.sh_dirty || self.q.slice == 0; if self.sh_dirty { self.job = None; }
        if self.job.is_none() && (key != self.sh_key || anim || self.sh_dirty) {
            let (rr, c) = if fine { (440.0, [0.0, 6.0, 0.0]) } else { (300.0, [sc.view.focus[0], 6.0, sc.view.focus[2]]) }; let v = look_at(mad(c, l.dir, 900.0), c, if l.dir[1].abs() > 0.98 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }).0; let vp = mul(&ortho(rr, 100.0, 1700.0), &v); let d = l.dir;
            let mut t = self.town(&vp, None, Some([-d[1], d[1], -d[2], d[2], -d[0], d[0]]), if fine { 0.0 } else { 1.0 }); if sc.build < 1.0 { let gr = &self.world.m.gr; t[0].push((gr[self.end], gr[self.end + 1] - gr[self.end])); } self.job = Some(Job { vp, key, first: true, r: t }); self.sh_dirty = false;
        }
        let Some(mut j) = self.job.take() else { return }; let to = self.sh[if now { 0 } else { 1 }].1.clone(); self.srv(g, 6, None); self.out(g, &[], Some(&to)); self.view(g, self.q.shadow, self.q.shadow); if j.first { g.wipe_depth(&to); j.first = false; } g.set_raster(&self.rs[3]); g.set_deep(&self.ds[1]);
        g.set(&self.cb[1], &Pass { vp: j.vp, clip: -9999.0, ..Default::default() }); let mut left = if now { u32::MAX } else { self.q.slice };
        for i in 0..2 { let mut part = vec![]; while left > 0 && !j.r[i].is_empty() { let q = &mut j.r[i][0]; let n = q.1.min(left); part.push((q.0, n)); left -= n; if n == q.1 { j.r[i].remove(0); } else { q.0 += n; q.1 -= n; } } if part.is_empty() { continue; } g.shaders(&self.s.geo, if i == 0 { None } else { Some(&self.s.pcut) }); self.draw(g, &part); }
        self.out(g, &[], None); if j.r[0].is_empty() && j.r[1].is_empty() { self.sh_vp = j.vp; self.sh_key = j.key; if !now { self.sh.reverse(); } } else { self.job = Some(j); }
    }
    pub fn frame(&mut self, g: &Gfx, sc: &mut Scene, dt: f32) -> Gr<()> { {
        let (cam, l) = sc.step(dt, true); self.targets(g, sc.w, sc.h, sc.zoom.max(1))?; if std::mem::take(&mut sc.cut) { self.sh_dirty = true; } let ss = self.q.ss; self.stat = (0, 0); let pk = sc.poked(); let anim = sc.build < 1.0 || pk; let m = &self.world.m; let (w2, d2, x) = (m.size[0] / 2.0, m.size[1] / 2.0, 8000.0);
        let mut f = Frame { sh_vp: self.sh_vp, zen: l.p.zen, time: sc.time, mid: l.p.mid, build: sc.build, hor: l.p.hor, glow_k: l.glow, glow: l.sun, lamp: l.p.lamp, disc: l.disc, snow: sc.snow, fog: [l.p.fog / 1000.0, 70.0], sh_texel: 1.0 / self.q.shadow as f32, bias: -0.6, sun: l.dir, star: l.p.star, sun_c: l.sun, anim: anim as i32, sky: l.p.sky, ring: pk as i32 as f32, gnd: l.p.gnd, cover: 0.62, moon: l.moon, moon_ph: sc.moon, o: m.lo, sun_vis: l.disc_vis, wave: [sc.view.focus[0], sc.view.focus[2], 300.0], flash: sc.flash, keep: cam.eye, ref_k: self.q.reflect as i32 as f32, poke: sc.pokes, poke_k: sc.poke_k, cl: l.p.cl, sea_y: SEA, cs: l.p.cs, far_base: self.far_base() as f32, cd: l.p.cd, veil: sc.veil, fw: cam.f, rt: cam.r, up: cam.u, tan: cam.tan, off: [-sc.shift[0], -sc.shift[1]],
            sea: [[-x, -x, 2.0 * x, x - d2], [-x, d2, 2.0 * x, x - d2], [-x, -d2, x - w2, 2.0 * d2], [w2, -d2, x - w2, 2.0 * d2]], ..Default::default() };
        let k = crate::skin::stamp(); if k != self.dressed { let (h, px) = crate::skin::sheet(); self.skins = g.tex(64, h, RGBA8, false, Some((&px, 256)))?.srv; self.dressed = k; }
        g.set(&self.cb[0], &f); g.begin(&self.cb, &self.sam);
        let wo = [Some(self.world.q.1.clone()), Some(self.world.k.clone()), Some(self.world.f.1.clone()), Some(self.world.pal.clone())]; g.srv_all(&wo); self.srv(g, 4, Some(&self.world.tex)); self.srv(g, 7, Some(&self.noise)); self.srv(g, 9, self.skins.as_ref()); for i in 10..16 { self.srv(g, i, None); }
        self.shadow(g, sc, &l, anim); f.sh_vp = self.sh_vp; g.set(&self.cb[0], &f);
        // дома рисуем по списку видимого, в полёте и при повороте мышкой всё, что попало в кадр
        self.rest = sc.free.is_none() && !sc.flying() && sc.build >= 1.0; if self.list && sc.free.is_none() { self.look(g, sc, &f)?; }
        let near = self.list && self.rest && self.scout.as_ref().is_some_and(|s| s.view == sc.view && sc.off[0].abs() <= s.a && sc.off[1].abs() <= s.e); let has = |mir: bool| near && self.scout.as_ref().is_some_and(|s| if mir { s.mir.as_ref().is_some_and(|m| m.ok) } else { s.main.ok }); let (lm, lr) = (has(false).then_some(0), has(true).then_some(1)); self.on_list = lm.is_some();
        let n = sc.cubes.len() as u32; if n > 0 { g.write(&self.cubes, 0, bytes(&sc.cubes), true); }
        let t = self.t.take().unwrap(); if self.q.reflect { self.pass(g, &t, &cam, true, lr, n, sc.build < 1.0); } self.pass(g, &t, &cam, false, lm, n, sc.build < 1.0);
        // свечение ламп
        g.set_deep(&self.ds[0]); let mut po = Post::default(); for (i, b) in t.b.iter().enumerate() {
            self.view(g, b[0].w, b[0].h); self.srv(g, 10, None); self.out(g, &[b[0].rtv.clone()], None); if i == 0 { self.srv(g, 10, t.c.srv.as_ref()); self.srv(g, 11, t.n.srv.as_ref()); self.full(g, &self.s.full, &self.s.bright); } else { po.bd = [0.0; 2]; g.set(&self.cb[2], &po); self.srv(g, 10, t.b[0][0].srv.as_ref()); self.full(g, &self.s.full, &self.s.blur); }
            for (a, z, d) in [(0, 1, [1.0, 0.0]), (1, 0, [0.0, 1.0]), (0, 1, [1.0, 0.0]), (1, 0, [0.0, 1.0])] { po.bd = d; g.set(&self.cb[2], &po); self.srv(g, 10, None); self.out(g, &[b[z].rtv.clone()], None); self.srv(g, 10, b[a].srv.as_ref()); self.full(g, &self.s.full, &self.s.blur); } }
        // лучи от низкого солнца
        let (s, v) = (l.disc, &cam.vp); let row = |i: usize| v[i] * s[0] + v[4 + i] * s[1] + v[8 + i] * s[2]; let sw = row(3); let ray = if sw > 0.0 { l.disc_vis * l.glow } else { 0.0 };
        po = Post { bd: [0.0; 2], sun: [row(0) / sw * 0.5 + 0.5, row(1) / sw * 0.5 + 0.5], asp: sc.w as f32 / sc.h as f32, near: cam.near, far: cam.far, bloom: mix(0.35, 1.15, l.p.lamp), edge: 0.42, dim: sc.dim, levels: 34.0, ss: ss as f32, res: [sc.w as f32, sc.h as f32], foot: sc.foot, tint: [0.92, 0.95, 1.10], ray: scale(l.sun, ray * 0.30), ..Default::default() }; g.set(&self.cb[2], &po);
        self.srv(g, 14, Some(&t.d.0)); self.srv(g, 10, t.c.srv.as_ref()); if ray > 0.02 { self.srv(g, 15, None); self.view(g, t.y.w, t.y.h); self.out(g, &[t.y.rtv.clone()], None); self.full(g, &self.s.full, &self.s.rays); }
        self.view(g, t.w, t.h); self.srv(g, 12, None); self.out(g, &[t.post.rtv.clone()], None); for (i, x) in [(11, &t.n), (12, &t.b[0][0]), (13, &t.b[1][0]), (15, &t.y)] { self.srv(g, i, x.srv.as_ref()); } self.full(g, &self.s.full, &self.s.post); self.out(g, &[], None);
        let n = sc.faces.len().min(crate::doll::MOST); self.crowded = n > 0; if n > 0 {
            let (c, d) = &t.crew; g.write(&self.faces, 0, bytes(&sc.faces[..n]), true); let k = (t.w * ss) as f32 / c.w as f32; g.set(&self.cb[1], &Pass { vp: cam.vp, eye: cam.eye, px: [k, k], ..Default::default() }); self.view(g, c.w, c.h); self.out(g, &[c.rtv.clone()], Some(&d.1)); g.wipe(c.rtv.as_ref().unwrap()); g.wipe_depth(&d.1); g.set_deep(&self.ds[1]); g.set_raster(&self.rs[0]);
            self.shaders(g, &self.s.doll, &self.s.pdoll); g.feed(&self.il[1], None, &self.faces, 48); g.faces(n as u32); self.out(g, &[], None); g.set_deep(&self.ds[0]); }
        for i in 10..16 { self.srv(g, i, None); } self.t = Some(t); Ok(())
    } }
    fn pass(&mut self, g: &Gfx, t: &Targets, cam: &Cam, mir: bool, list: Option<u8>, n: u32, building: bool) { {
        let (id, d, col) = if mir { (&t.ri, &t.rd, &t.rc) } else { (&t.i, &t.d, &t.c) }; let (w, h) = (id.w as f32, id.h as f32); let p = Pass { vp: if mir { cam.rp } else { cam.vp }, eye: if mir { cam.eye2 } else { cam.eye }, clip: if mir { SEA + 0.02 } else { -9999.0 }, px: [1.0 / w, 1.0 / h], ss: if mir { 1.0 } else { self.q.ss as f32 }, mir: if mir { -1.0 } else { 1.0 }, res: [w, h], steps: if mir { self.q.steps / 2 } else { self.q.steps }, bias: -0.6 };
        self.srv(g, 8, None); self.ids(g, id, &d.1, &p, mir, list, building, self.q.lod); let rt = [col.rtv.clone(), if mir { None } else { t.n.rtv.clone() }]; self.srv(g, 6, Some(&self.sh[0].0)); self.out(g, &rt, None); self.srv(g, 5, id.srv.as_ref()); g.set_deep(&self.ds[0]); self.full(g, &self.s.full, &self.s.shade); self.srv(g, 5, None); self.out(g, &rt, Some(&d.1)); g.set_deep(&self.ds[1]);
        if n > 0 { self.shaders(g, &self.s.cube, &self.s.pcube); g.feed(&self.il[1], None, &self.cubes, 48); g.cubes(n); }
        if !mir { let gr = &self.world.m.gr; let a = gr[self.end + 1]; let r = (a, gr[self.end + 2] - a); self.srv(g, 8, t.rc.srv.as_ref()); self.shaders(g, &self.s.water, &self.s.pwater); self.draw(g, &[r]); self.shaders(g, &self.s.sea, &self.s.pwater); self.draw(g, &[(0, 4)]); self.srv(g, 8, None); }
        self.full(g, &self.s.sky, &self.s.psky); self.out(g, &[], None);
    } }
    // ждём видеокарту: так честно меряется цена кадра
    pub fn sync(&self, g: &Gfx) { if let Some(t) = &self.t { let _ = g.word(&t.b[1][0], 0, 0); } }
    pub fn seen_count(&self, g: &Gfx) -> (u32, u32) { let f = |s: Option<&Seen>| s.map_or(0, |s| g.seen_n(s)); self.scout.as_ref().map_or((0, 0), |s| (f(Some(&s.main)), f(s.mir.as_ref()))) }
    // куда попали курсором: номер грани берём прямо с экрана, саму грань из видеопамяти
    pub fn pick(&self, g: &Gfx, sc: &Scene, x: f32, y: f32) -> Option<Hit> {
        let t = self.t.as_ref()?; let e = sc.cam?.eye; let d = sc.ray(x, y); let ss = self.q.ss; let wet = if d[1] < 0.0 { (SEA - e[1]) / d[1] } else { 1e9 }; let water = || if wet < 1e9 { Some(Hit { p: mad(e, d, wet), t: wet, col: [0.1, 0.3, 0.5], mat: 2 }) } else { None };
        let v = g.word(&t.i, (x.max(0.0) as u32).min(t.w - 1) * ss, (y.max(0.0) as u32).min(t.h - 1) * ss)?; if v == 0 { return water(); } let id = (v & 0x7fffffff) - 1; let i8x = |x: u32| [0, 8, 16].map(|s| (x >> s) as u8 as i8 as f32);
        let (p, a, b, col, mat) = if v >> 31 > 0 { let q = g.cell(&self.world.f.0, id * 16, 4)?; let (k, s) = (q[1] >> 16 & 255, (q[2] >> 16 & 255) as f32); let mut p = [q[0] as i16 as f32, (q[0] >> 16) as i16 as f32, q[1] as i16 as f32]; if k == 3 { p[2] += s; } if k == 5 { p[0] += s; } let (a, b) = if k == 1 { ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0]) } else if k < 4 { ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]) } else { ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]) }; (p, a, b, [0, 8, 16].map(|s| ((q[3] >> s & 255) as f32 / 255.0).powf(2.2)), 0) }
        else { let q = g.cell(&self.world.q.0, id * 16, 4)?; let k = self.world.kc[(q[1] >> 13) as usize]; let o = self.world.m.lo; let tn = (q[3] & 1023) as usize * 3; let av = self.world.avg[(k[3] >> 16) as usize]; ([(q[0] & 16383) as f32 / 16.0 + o[0], (q[1] & 8191) as f32 / 16.0 + o[1], (q[0] >> 14 & 16383) as f32 / 16.0 + o[2]], i8x(k[0]), i8x(k[1]), std::array::from_fn(|i| av[i] * (self.world.m.tint[tn + i] as f32 / 255.0).powf(2.2)), k[0] >> 24 & 15) };
        let n = cross(a, b); let t = dot(sub(p, e), n) / dot(d, n); if !(t > 0.0) || t > wet { return water().or(Some(Hit { p: mad(e, d, 60.0), t: 60.0, col, mat })); } Some(Hit { p: mad(e, d, t), t, col, mat })
    }
}
