// Картинки без Windows: PNG, JPG, WebP, GIF, BMP читает библиотека image. Снаружи то же, что own_win.rs.
use super::HEAVY; use crate::core::util::Res;
use image::{codecs::gif::GifDecoder, imageops::{self, FilterType}, AnimationDecoder, DynamicImage, Frames, ImageDecoder, ImageFormat, ImageReader, RgbaImage};
use std::{io::Cursor, path::Path, sync::Arc};
#[derive(Clone)] struct Raw(Arc<Vec<u8>>); impl AsRef<[u8]> for Raw { fn as_ref(&self) -> &[u8] { &self.0 } }
pub struct Pic { raw: Raw, pub w: u32, pub h: u32, pub gif: bool, it: Option<Frames<'static>>, cv: Option<RgbaImage>, wait: f32 }
fn err<E>(_: E) -> String { "Не открывается. Нужна PNG, JPG или GIF".into() }
fn frames(r: &Raw) -> Option<Frames<'static>> { Some(GifDecoder::new(Cursor::new(r.clone())).ok()?.into_frames()) }
// фотографии с телефона лежат на боку, это записано внутри файла
fn full(r: &Raw) -> Option<DynamicImage> { let mut d = ImageReader::new(Cursor::new(r.clone())).with_guessed_format().ok()?; d.no_limits(); let mut d = d.into_decoder().ok()?; let o = d.orientation().ok(); let mut i = DynamicImage::from_decoder(d).ok()?; if let Some(o) = o { i.apply_orientation(o); } Some(i) }
// середина под размер w на h, точки RGBA
fn fit(i: &RgbaImage, w: u32, h: u32) -> RgbaImage { let (iw, ih) = i.dimensions(); let k = (w as f64 / iw as f64).max(h as f64 / ih as f64); let (cw, ch) = (((w as f64 / k).round() as u32).clamp(1, iw), ((h as f64 / k).round() as u32).clamp(1, ih)); let c = imageops::crop_imm(i, (iw - cw) / 2, (ih - ch) / 2, cw, ch); if k >= 2.0 { imageops::resize(&*c, w, h, FilterType::Nearest) } else if k >= 1.0 { imageops::resize(&*c, w, h, FilterType::Triangle) } else { imageops::thumbnail(&*c, w, h) } }
impl Pic {
    pub fn open(p: &Path) -> Res<Pic> {
        let m = std::fs::metadata(p).map_err(|_| "Не нашёл этот файл")?; if m.len() > HEAVY { return Err("Больше 60 МБ.\nНайди полегче.".into()); } let raw = Raw(Arc::new(std::fs::read(p).map_err(err)?)); let r = ImageReader::new(Cursor::new(raw.clone())).with_guessed_format().map_err(err)?; let gif = r.format().ok_or("").map_err(err)? == ImageFormat::Gif; let d = r.into_decoder().map_err(err)?; let (w, h) = d.dimensions();
        if w == 0 || h == 0 || w > 20000 || h > 20000 || (gif && w * h > 40_000_000) { return Err("Слишком большая картинка".into()); } let gif = gif && frames(&raw).is_some_and(|f| f.take(2).filter(|f| f.is_ok()).count() > 1); Ok(Pic { raw, w, h, gif, it: None, cv: None, wait: 0.0 })
    }
    // вырезать середину под размер W на H, точки BGRA
    pub fn cover(&self, w: u32, h: u32) -> Option<Vec<u32>> { if w == 0 || h == 0 { return None; } let one; let i = match &self.cv { Some(i) => i, None => { one = full(&self.raw)?.into_rgba8(); &one } }; Some(fit(i, w, h).pixels().map(|p| { let c = |v: u8| v as u32 * p[3] as u32 / 255; 0xff000000 | c(p[0]) << 16 | c(p[1]) << 8 | c(p[2]) }).collect()) }
    // следующий кадр гифки, если пришло его время
    pub fn tick(&mut self, dt: f32) -> bool { if !self.gif { return false; } self.wait -= dt; if self.wait > 0.0 { return false; } let mut f = self.it.as_mut().and_then(|i| i.next()); if !matches!(f, Some(Ok(_))) { self.it = frames(&self.raw); f = self.it.as_mut().and_then(|i| i.next()); } let Some(Ok(f)) = f else { self.wait = 1.0; return false }; let (n, d) = f.delay().numer_denom_ms(); let ms = n as f32 / d.max(1) as f32; self.wait = if ms < 20.0 { 0.1 } else { ms / 1000.0 }; self.cv = Some(f.into_buffer()); true }
    pub fn left(&self) -> f32 { self.wait.max(0.0) }
}
// любая картинка из памяти маленьким квадратом: значки модов
pub fn small(b: &[u8], w: u32, h: u32) -> Option<Vec<u32>> { let r = ImageReader::new(Cursor::new(b)).with_guessed_format().ok()?; let (iw, ih) = ImageReader::with_format(Cursor::new(b), r.format()?).into_dimensions().ok()?; if iw == 0 || ih == 0 || iw > 8192 || ih > 8192 { return None; } let i = r.decode().ok()?.into_rgba8(); Some(fit(&i, w, h).pixels().map(|p| (p[3] as u32) << 24 | (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect()) }
