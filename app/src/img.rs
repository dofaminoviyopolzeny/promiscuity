// PNG: чтение своих картинок (8 бит, RGB или RGBA) и запись снимков.
use miniz_oxide::{deflate::compress_to_vec_zlib, inflate::decompress_to_vec_zlib};
pub struct Img { pub w: usize, pub h: usize, pub px: Vec<[u8; 4]> }
pub fn png(b: &[u8]) -> Option<Img> {
    let be = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize; if b.len() < 40 || &b[1..4] != b"PNG" { return None; } let (w, h, bpp) = (be(16), be(20), match (b[24], b[25]) { (8, 2) => 3, (8, 6) => 4, _ => return None }); let (mut i, mut z) = (8, vec![]);
    while i + 8 <= b.len() { let n = be(i); if &b[i + 4..i + 8] == b"IDAT" { z.extend_from_slice(b.get(i + 8..i + 8 + n)?); } i += n + 12; }
    let mut r = decompress_to_vec_zlib(&z).ok()?; let s = w * bpp; if r.len() < (s + 1) * h { return None; } let mut px = Vec::with_capacity(w * h);
    for y in 0..h { let (o, f) = (y * (s + 1) + 1, r[y * (s + 1)]); for x in 0..s {
            let a = if x >= bpp { r[o + x - bpp] as i32 } else { 0 }; let u = if y > 0 { r[o + x - s - 1] as i32 } else { 0 }; let c = if y > 0 && x >= bpp { r[o + x - s - 1 - bpp] as i32 } else { 0 };
            let p = match f { 1 => a, 2 => u, 3 => (a + u) / 2, 4 => { let (pa, pb, pc) = ((u - c).abs(), (a - c).abs(), (a + u - 2 * c).abs()); if pa <= pb && pa <= pc { a } else if pb <= pc { u } else { c } } _ => 0 }; r[o + x] = r[o + x].wrapping_add(p as u8); }
        px.extend(r[o..o + s].chunks(bpp).map(|p| [p[0], p[1], p[2], if bpp == 4 { p[3] } else { 255 }])); }
    Some(Img { w, h, px })
}
pub fn write(path: &str, w: u32, h: u32, bgra: &[u8]) -> std::io::Result<()> {
    let mut raw = Vec::with_capacity((w * 3 + 1) as usize * h as usize); for r in bgra.chunks((w * 4) as usize) { raw.push(0); for p in r.chunks(4) { raw.extend_from_slice(&[p[2], p[1], p[0]]); } }
    let crc = |d: &[u8]| { let mut c = !0u32; for &b in d { c ^= b as u32; for _ in 0..8 { c = if c & 1 > 0 { c >> 1 ^ 0xEDB88320 } else { c >> 1 }; } } !c }; let mut o = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut put = |k: &[u8], d: &[u8]| { o.extend_from_slice(&(d.len() as u32).to_be_bytes()); let s = o.len(); o.extend_from_slice(k); o.extend_from_slice(d); let c = crc(&o[s..]); o.extend_from_slice(&c.to_be_bytes()); };
    let mut h0 = w.to_be_bytes().to_vec(); h0.extend_from_slice(&h.to_be_bytes()); h0.extend_from_slice(&[8, 2, 0, 0, 0]); put(b"IHDR", &h0); put(b"IDAT", &compress_to_vec_zlib(&raw, 4)); put(b"IEND", &[]); std::fs::write(path, o)
}
