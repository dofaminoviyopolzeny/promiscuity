// Распаковка мира. Работает в отдельном потоке и сразу кладёт всё в видеопамять, окно в это время не дёргается.
// Байты в файлах лежат плоскостями: сначала первый байт всех граней, потом второй; так они жмутся вдвое лучше.
use crate::{gfx::*, img, math::V3};
use miniz_oxide::inflate::decompress_to_vec_with_limit;
use serde_json::Value;
pub struct Meta { pub layers: usize, pub cols: usize, pub quads: usize, pub shapes: usize, pub ncx: usize, pub ncz: usize, pub ch: f32, pub lo: V3, pub size: [f32; 2], pub gr: Vec<u32>, pub half: Vec<[u32; 2]>, pub yb: Vec<[f32; 2]>, pub tint: Vec<u8>, pub lamp: Vec<u8>, pub far: Vec<Vec<f32>>, pub far_quads: usize, pub hc: Vec<f32> }
pub struct World { pub m: Meta, pub q: (Buf, Srv), pub k: Srv, pub f: (Buf, Srv), pub tex: Srv, pub pal: Srv, pub kc: Vec<[u32; 4]>, pub avg: Vec<V3> }
pub fn gunzip(b: &[u8]) -> Option<Vec<u8>> { let mut i = 10; if b[3] & 4 > 0 { i += 2 + b[i] as usize + ((b[i + 1] as usize) << 8); } for f in [8, 16] { if b[3] & f > 0 { while b[i] > 0 { i += 1; } i += 1; } } if b[3] & 2 > 0 { i += 2; } decompress_to_vec_with_limit(&b[i..], 1 << 30).ok() }
fn meta() -> Meta {
    let v: Value = serde_json::from_slice(include_bytes!("../data/world.json")).unwrap(); let n = |k: &str| v[k].as_f64().unwrap() as usize; let fl = |x: &Value| x.as_f64().unwrap_or(0.0) as f32; let arr = |k: &str| v[k].as_array().unwrap();
    Meta { layers: n("layers"), cols: n("cols"), quads: n("quads"), shapes: n("shapes"), ncx: n("ncx"), ncz: n("ncz"), ch: n("ch") as f32, lo: [0, 1, 2].map(|i| fl(&v["lo"][i]) / 16.0), size: [0, 1].map(|i| fl(&v["size"][i])), gr: arr("gr").iter().map(|x| fl(x) as u32).collect(), half: arr("half").iter().map(|x| [fl(&x[0]) as u32, fl(&x[1]) as u32]).collect(), yb: arr("yb").iter().map(|x| [fl(&x[0]), fl(&x[1])]).collect(),
        tint: arr("tint").iter().map(|x| fl(x) as u8).collect(), lamp: arr("lamp").iter().map(|x| fl(x) as u8).collect(), far: arr("far").iter().map(|x| x.as_array().unwrap().iter().map(fl).collect()).collect(), far_quads: n("farQuads"), hc: arr("hc").iter().map(fl).collect() }
}
// город: 16 байт на грань. Место складывается из разниц с соседом
fn near(raw: &[u8], m: &Meta) -> (Vec<[u32; 4]>, Vec<[u32; 4]>) {
    let (n, s) = (m.quads, m.shapes); let k = (0..s).map(|i| [0, 1, 2, 3].map(|w| u32::from_le_bytes([0, 1, 2, 3].map(|b| raw[(w * 4 + b) * s + i])))).collect();
    let p: Vec<&[u8]> = (0..18).map(|k| &raw[s * 16 + k * n..s * 16 + (k + 1) * n]).collect(); let (mut x, mut y, mut z) = (0u32, 0u32, 0u32); let mut q = Vec::with_capacity(n);
    for i in 0..n { let b = |k: usize| p[k][i] as u32; x = (x + b(0) + (b(1) << 8)) & 65535; y = (y + b(2) + (b(3) << 8)) & 65535; z = (z + b(4) + (b(5) << 8)) & 65535;
        q.push([x | z << 14, y | (b(6) | b(7) << 8) << 13, b(8) | b(9) << 5 | b(10) << 10 | b(11) << 15 | b(12) << 20, b(13) | b(14) << 8 | b(15) << 10 | b(16) << 16 | b(17) << 22]); }
    (q, k)
}
// трава и цветы между камерой и кентами закрывали бы их по пояс: в местах с лобби прячем кусты под землю. Косые грани лежат в группе 12 каждого куска
fn mow(q: &mut [[u32; 4]], k: &[[u32; 4]], m: &Meta) {
    let i8x = |x: u32| [0, 8, 16].map(|s| (x >> s) as u8 as i8 as f32 / 32.0);
    for p in crate::places::PLACES.iter().filter(|p| p.lobby) { let e = crate::scene::at(p.eye);
        for c in 0..m.ncx * m.ncz { let (cx, cz) = ((c % m.ncx) as f32 * m.ch - m.size[0] / 2.0, (c / m.ncx) as f32 * m.ch - m.size[1] / 2.0); if e[0] < cx - 20.0 || e[0] > cx + m.ch + 20.0 || e[2] < cz - 20.0 || e[2] > cz + m.ch + 20.0 { continue; }
            for g in &mut q[m.gr[c * 13 + 12] as usize..m.gr[c * 13 + 13] as usize] { let s = k[(g[1] >> 13) as usize]; let (a, b) = (i8x(s[0]), i8x(s[1])); let (u, v) = (((g[3] >> 10 & 63) + 1) as f32, ((g[3] >> 16 & 63) + 1) as f32); let o = [(g[0] & 16383) as f32, (g[1] & 8191) as f32, (g[0] >> 14 & 16383) as f32]; let c: V3 = std::array::from_fn(|i| o[i] / 16.0 + m.lo[i] + a[i] * u + b[i] * v);
                if p.spots.iter().any(|s| { let t = crate::scene::at([s[0], s[1], s[2]]); let (dx, dz) = (t[0] - e[0], t[2] - e[2]); let l = (dx * dx + dz * dz).sqrt(); let (x, z) = (c[0] - e[0], c[2] - e[2]); let along = ((x * dx + z * dz) / l).clamp(0.0, l + 0.3); (x - dx / l * along).hypot(z - dz / l * along) < 0.75 && c[1] > t[1] - 1.5 && c[1] < t[1] + 2.5 }) { g[1] &= !8191; } } } }
}
fn far(raw: &[u8]) -> Vec<[u32; 4]> {
    let n = raw.len() / 16; let (mut a, mut b, mut c) = (0u16, 0u16, 0u16);
    (0..n).map(|i| { let g = |k: usize| raw[k * n + i]; let h = |k: usize| u16::from_le_bytes([g(k), g(k + 1)]); a = a.wrapping_add(h(0)); b = b.wrapping_add(h(2)); c = c.wrapping_add(h(4)); [a as u32 | (b as u32) << 16, c as u32 | (h(6) as u32) << 16, u32::from_le_bytes([g(8), g(9), g(10), g(11)]), u32::from_le_bytes([g(12), g(13), g(14), g(15)])] }).collect()
}
// текстуры блоков: цвет сверху, прозрачность снизу. Заодно средний цвет каждой, для осколков
fn atlas(g: &Gfx, m: &Meta) -> Gr<(Srv, Vec<V3>)> {
    let im = img::png(include_bytes!("../data/atlas.png")).unwrap(); let hh = im.h / 2 * im.w; let lin: Vec<f32> = (0..256).map(|v| { let c = v as f32 / 255.0; if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } }).collect(); let gam = |c: f32| ((if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }) * 255.0 + 0.5) as u8;
    let mut mips: Vec<Vec<u8>> = vec![]; let mut avg = vec![];
    for l in 0..m.layers {
        let mut lv: Vec<[f32; 4]> = Vec::with_capacity(256); let mut b = Vec::with_capacity(1024); let (mut c, mut w) = ([0.0f32; 3], 0.0);
        for j in 0..16 { for i in 0..16 { let s = ((l / m.cols) * 16 + j) * im.w + (l % m.cols) * 16 + i; let (p, a) = (im.px[s], im.px[s + hh][0]); b.extend_from_slice(&[p[0], p[1], p[2], a]); lv.push([lin[p[0] as usize], lin[p[1] as usize], lin[p[2] as usize], a as f32 / 255.0]); if a > 100 { w += 1.0; for k in 0..3 { c[k] += (p[k] as f32 / 255.0).powf(2.2); } } } }
        mips.push(b); avg.push(c.map(|v| v / if w > 0.0 { w } else { 1.0 })); let mut n = 16; while n > 1 { let h = n / 2; let d: Vec<[f32; 4]> = (0..h * h).map(|q| { let (x, y) = (q % h * 2, q / h * 2); [0, 1, 2, 3].map(|k| (lv[y * n + x][k] + lv[y * n + x + 1][k] + lv[(y + 1) * n + x][k] + lv[(y + 1) * n + x + 1][k]) / 4.0) }).collect(); mips.push(d.iter().flat_map(|p| [gam(p[0]), gam(p[1]), gam(p[2]), (p[3] * 255.0 + 0.5) as u8]).collect()); lv = d; n = h; }
    }
    Ok((g.blocks(m.layers as u32, &mips)?, avg))
}
pub fn load(g: &Gfx) -> Option<World> {
    let m = meta(); std::thread::scope(|sc| {
        let f = sc.spawn(|| { let d = far(&gunzip(include_bytes!("../data/far.vox"))?); g.quads(&d).ok() }); let a = sc.spawn(|| atlas(g, &m).ok());
        let (mut q, kc) = near(&gunzip(include_bytes!("../data/world.vox"))?, &m); mow(&mut q, &kc, &m); let qb = g.quads(&q).ok()?; drop(q); let k = g.quads(&kc).ok()?.1;
        let mut pal = vec![[0f32; 4]; 2048]; for i in 0..m.tint.len() / 3 { for j in 0..3 { pal[i][j] = (m.tint[i * 3 + j] as f32 / 255.0).powf(2.2); } pal[i][3] = m.tint[i * 3 + 2] as f32 / 255.0; } for i in 0..m.lamp.len() / 3 { for j in 0..3 { pal[1024 + i][j] = (m.lamp[i * 3 + j] as f32 / 255.0).powi(2); } }
        let pal = g.tex(1024, 2, RGBA32F, false, Some((bytes(&pal), 16384))).ok()?.srv?; let (tex, avg) = a.join().ok()??; let f = f.join().ok()??; Some((qb, k, kc, pal, tex, avg, f))
    }).map(|(q, k, kc, pal, tex, avg, f)| World { q, k, f, tex, pal, kc, avg, m })
}
