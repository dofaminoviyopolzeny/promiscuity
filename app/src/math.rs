// Мелкая математика и случайные числа.
use std::cell::Cell;
pub type V3 = [f32; 3];
pub type M4 = [f32; 16];
pub const RAD: f32 = std::f32::consts::PI / 180.0;
pub fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
pub fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
pub fn mad(a: V3, b: V3, k: f32) -> V3 { [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k] }
pub fn scale(a: V3, k: f32) -> V3 { [a[0] * k, a[1] * k, a[2] * k] }
pub fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
pub fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
pub fn len(a: V3) -> f32 { dot(a, a).sqrt() }
pub fn norm(a: V3) -> V3 { let l = len(a); scale(a, 1.0 / if l > 0.0 { l } else { 1.0 }) }
pub fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
pub fn mix3(a: V3, b: V3, t: f32) -> V3 { [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)] }
pub fn clamp(x: f32, a: f32, b: f32) -> f32 { x.max(a).min(b) }
pub fn sat(x: f32) -> f32 { clamp(x, 0.0, 1.0) }
pub fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = sat((x - a) / (b - a)); t * t * (3.0 - 2.0 * t) }
pub fn wrap(d: f32) -> f32 { (d + 180.0).rem_euclid(360.0) - 180.0 }
pub fn ease(k: f32, dt: f32) -> f32 { 1.0 - (-k * dt).exp() }
pub fn mul(a: &M4, b: &M4) -> M4 { let mut o = [0.0; 16]; for c in 0..4 { for r in 0..4 { o[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum(); } } o }
pub fn look_at(e: V3, t: V3, up: V3) -> (M4, V3, V3, V3) { let f = norm(sub(t, e)); let r = norm(cross(f, up)); let u = cross(r, f); ([r[0], u[0], -f[0], 0.0, r[1], u[1], -f[1], 0.0, r[2], u[2], -f[2], 0.0, -dot(r, e), -dot(u, e), dot(f, e), 1.0], r, u, f) }
// глубина 0..1, как любит Direct3D
pub fn persp(tx: f32, ty: f32, n: f32, f: f32, ox: f32, oy: f32) -> M4 { [1.0 / tx, 0.0, 0.0, 0.0, 0.0, 1.0 / ty, 0.0, 0.0, ox, oy, f / (n - f), -1.0, 0.0, 0.0, f * n / (n - f), 0.0] }
pub fn ortho(l: f32, n: f32, f: f32) -> M4 { [1.0 / l, 0.0, 0.0, 0.0, 0.0, 1.0 / l, 0.0, 0.0, 0.0, 0.0, -1.0 / (f - n), 0.0, 0.0, 0.0, -n / (f - n), 1.0] }
pub fn dir_of(yaw: f32, pitch: f32) -> V3 { let (y, p) = (yaw * RAD, pitch * RAD); [y.sin() * p.cos(), p.sin(), y.cos() * p.cos()] }
pub fn hex(h: u32) -> V3 { [16, 8, 0].map(|s| ((h >> s & 255) as f32 / 255.0).powf(2.2)) }
thread_local!(static SEED: Cell<u64> = Cell::new(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1) | 1));
pub fn rnd() -> f32 { SEED.with(|s| { let mut x = s.get(); x ^= x << 13; x ^= x >> 7; x ^= x << 17; s.set(x); (x >> 40) as f32 / 16777216.0 }) }
pub fn pick(n: usize) -> usize { ((rnd() * n as f32) as usize).min(n - 1) }
