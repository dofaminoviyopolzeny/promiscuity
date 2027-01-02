// Шейдеры фона. Всё считается на крупной пиксельной сетке и упрощается дизерингом.
// Матрицы из программы уже с глубиной 0..1. «Экранные» координаты g считаются снизу вверх, как в прототипе.
cbuffer FrameCB : register(b0) {
  float4x4 ShVP;
  float3 Zen; float Time; float3 Mid; float Build; float3 Hor; float GlowK; float3 Glow; float Lamp; float3 Disc; float Snow;
  float2 Fog; float ShTexel; float MipBias; float3 Sun; float StarK; float3 SunC; int Anim; float3 Sky; float RingK; float3 Gnd; float Cover;
  float3 Moon; float MoonPhase; float3 O; float SunVis; float3 Wave; float Flash; float3 Keep; float RefK;
  float4 Poke[4]; float4 PokeK; float3 Cl; float SeaY; float3 Cs; float FarBase; float3 Cd; float Veil;
  float3 Fw; float Pad1; float3 Rt; float Pad2; float3 Up; float Pad3; float2 Tan; float2 Off; float4 Sea[4];
};
cbuffer PassCB : register(b1) { float4x4 VP; float3 Eye; float Clip; float2 Px; float SS; float Mir; float2 Res; int Steps; float PBias; };
cbuffer PostCB : register(b2) { float2 BD; float2 SunP; float Asp, Near, Far, Bloom; float Edge, Dim, Levels, PSS; float2 PRes; float2 Pad4; float4 Foot; float3 TintSh; float Pad5; float3 Ray; float Pad6; };
cbuffer OutCB : register(b3) { float2 PicScale; float2 PicOff; float K; float PicOn; float PicDim; float UiOn; float2 Crew; float2 PicTexel; };

StructuredBuffer<uint4> Q : register(t0); StructuredBuffer<uint4> KS : register(t1); StructuredBuffer<uint4> FQ : register(t2);
Texture2D<float4> Pal : register(t3); Texture2DArray Tex : register(t4); Texture2D<uint> Id : register(t5); Texture2D Sh : register(t6); Texture2D<float> Noise : register(t7); Texture2D Ref : register(t8); Texture2D Skin : register(t9);
Texture2D T0 : register(t10); Texture2D T1 : register(t11); Texture2D T2 : register(t12); Texture2D T3 : register(t13); Texture2D<float> TD : register(t14); Texture2D T5 : register(t15);
SamplerState Blocks : register(s0); SamplerComparisonState Cmp : register(s1); SamplerState Lin : register(s2); SamplerState NearRep : register(s3); SamplerState Pt : register(s4);

float h13(float3 p) { p = frac(p * .1031); p += dot(p, p.zyx + 31.32); return frac((p.x + p.y) * p.z); }
float h12(float2 p) { float3 q = frac(p.xyx * .1031); q += dot(q, q.yzx + 33.33); return frac((q.x + q.y) * q.z); }
static const float BAY[16] = { 0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5 };
float bayer(float2 f) { int2 p = int2(f) & 3; return (BAY[p.y * 4 + p.x] + .5) / 16.; }
float2 gl(float4 pos) { return float2(pos.x, Res.y - pos.y); }

// небо как функция направления: из неё же берётся цвет дымки, поэтому даль растворяется без шва
float3 skyc(float3 d, float by) { float y = d.y + by * .03; float3 c = lerp(Hor, Mid, smoothstep(-.02, .20, y)); c = lerp(c, Zen, smoothstep(.15, .68, y)); float s = max(dot(d, Disc), 0.); return c + Glow * (pow(s, 4.) * .055 + pow(s, 28.) * .12) * GlowK; }
// море тумана ниже высоты Veil: пока человек мало наиграл, город под ним. Верх из кубов, как облака. MF: сколько тумана на точке
static float MF = 0.;
float3 mist(float3 c, float3 p, float by) {
  [branch] if (Veil < -900.) return c; float3 v = p - Eye; float t = length(v); float k = abs(v.y) > .001 ? saturate((Veil - Eye.y) / v.y) : 0.; float2 e = lerp(Eye.xz, p.xz, k) + float2(Time * 1.1, Time * .5);
  float n = Noise.SampleLevel(NearRep, (floor(e / 7.) + .5) / 128., 0) * .62 + Noise.SampleLevel(NearRep, (floor(e / 31. + 17.) + .5) / 128., 0) * .38; float H = Veil + (n - .5) * 22., a = Eye.y, b = p.y, lo = min(a, b), hi = max(a, b); float un = hi <= H ? 1. : lo >= H ? 0. : (H - lo) / (hi - lo);
  float f = 1. - exp(-t * un * .055); f = saturate(f + by * .10 * f * (1. - f) * 4.); MF = f; float3 top = lerp(Cs, Cl, saturate(.15 + n * 1.1)) * .92 + Glow * GlowK * .03; float3 far = lerp(Hor, Mid, .35); return lerp(c, lerp(top, far, smoothstep(180., 1500., t * (1. - .5 * un))), f);
}
float3 air(float3 c, float3 p, float by) { float3 v = p - Eye; float t = length(v); float3 d = v / max(t, 1e-3); float low = exp(-max(p.y + 1., 0.) / Fog.y); float f = 1. - exp(-pow(t * Fog.x, 1.25) * (.55 + .9 * low)); float3 hz = lerp(Mid, skyc(normalize(float3(d.x, max(d.y, 0.) + .025, d.z)), 0.), smoothstep(40., 1000., t)); return mist(lerp(c, hz, clamp(f + by * .03 * f, 0., 1.)), p, by); }

// Грани по 16 байт: место, форма, затенение, свет, оттенок. Форма (вектора, развёртка, слой) в палитре форм
int3 i3(uint x) { return int3(int(x << 24) >> 24, int(x << 16) >> 24, int(x << 8) >> 24); }
void quad(uint id, out uint4 q, out uint4 k, out float3 P, out float3 A, out float3 B, out float2 s) {
  q = Q[id]; k = KS[q.y >> 13]; s = float2((q.w >> 10) & 63u, (q.w >> 16) & 63u) + 1.;
  P = float3(q.x & 16383u, q.y & 8191u, q.x >> 14) / 16. + O; A = float3(i3(k.x)) * (s.x / 16.); B = float3(i3(k.y)) * (s.y / 16.);
}
void uvs(uint4 k, float2 s, out float2 u0, out float2 uA, out float2 uB) { u0 = float2(k.z & 255u, (k.z >> 8) & 255u) / 128.; uA = (float2((k.z >> 16) & 255u, k.z >> 24) / 128. - u0) * s.x; uB = (float2(k.w & 255u, (k.w >> 8) & 255u) / 128. - u0) * s.y; }
// дальний рельеф: одноцветные грани, шаг сетки растёт с расстоянием
void farq(uint id, out uint4 q, out float3 P, out float3 A, out float3 B) {
  q = FQ[id]; P = float3(int(q.x << 16) >> 16, int(q.x) >> 16, int(q.y << 16) >> 16); int d = int((q.y >> 16) & 255u); float w = float(q.z & 255u), h = float((q.z >> 8) & 255u), s = float((q.z >> 16) & 255u);
  if (d == 1) { A = float3(0, 0, h * s); B = float3(w * s, 0, 0); } else if (d == 2) { A = float3(0, h, 0); B = float3(w * s, 0, 0); } else if (d == 3) { P.z += s; A = float3(w * s, 0, 0); B = float3(0, h, 0); } else if (d == 4) { A = float3(0, 0, w * s); B = float3(0, h, 0); } else { P.x += s; A = float3(0, h, 0); B = float3(0, 0, w * s); }
}
// где блок прямо сейчас: xyz сдвиг, w жар. Минус один значит, что его ещё нет
float4 live(float3 cell, int ty, bool placed) {
  float4 r = 0; if (Anim == 0) return r; bool keep = distance(cell, Keep) < 48.;
  if (Build < 1. && placed && !keep) { // «город собирается»: волна от точки взгляда, блоки прилетают сверху, слой за слоем
    float w = clamp(distance(cell.xz, Wave.xy) / Wave.z, 0., 1.), h = clamp((cell.y - 2.) / 90., 0., 1.), n = h13(cell + 7.);
    float k = clamp((Build * 1.14 - (w * .46 + h * .34 + n * .08)) / .14, 0., 1.), q = 1. - k; if (k <= 0.) return float4(0, 0, 0, -1);
    if (k < 1.) r = float4((h13(cell + 1.) - .5) * q * q * 10., q * q * (14. + n * 30.), (h13(cell + 2.) - .5) * q * q * 10., smoothstep(0., .35, q) * step(.001, k)); }
  if (ty == 6 && (Build >= 1. || keep)) return float4(0, 0, 0, -1); // луг под постройками виден, только пока их нет
  [unroll] for (int i = 0; i < 4; i++) { float t = Time - Poke[i].w; if (t >= 0. && t <= 4.) { float g = PokeK[i], d = distance(cell + .5, Poke[i].xyz), x = (d - t * 34. * g) / (5. * g); r.y += exp(-x * x) * exp(-t * 1.1) * 2.6 * g * smoothstep(0., .12, t) * step(d, 140. * g); } }
  return r;
}
float3 sway(float3 p, float3 cell) { if (frac(p.y + .02) <= .1) return 0; float s = sin(Time * 1.6 + cell.x * .8 + cell.z * .6) + .5 * sin(Time * 2.9 + cell.z * 1.7); return float3(.05, 0., .03) * s; }

// ---------- первый проход: номер грани в каждый пиксель ----------
struct VI { nointerpolation uint2 I : I; float3 T : T; float4 pos : SV_Position; };
VI near_v(uint id, uint c) {
  VI o; uint4 q, k; float3 P, A, B; float2 s, u0, uA, uB; quad(id, q, k, P, A, B, s); uvs(k, s, u0, uA, uB);
  float a = float(c & 1), b = float(c >> 1); float3 p = P + A * a + B * b; int ty = int((k.x >> 24) & 15u);
  if (Anim > 0 || ty == 3) { float3 cell = floor(P + .5 * (A + B) - normalize(cross(A, B)) * .03); float4 m = live(cell, ty, ((q.w >> 26) & 1u) > 0u); if (ty == 3) p += sway(p, cell); p += m.xyz; if (m.w < 0.) p = float3(0., -9999., 0.); }
  o.I = uint2(id + 1u, k.w >> 16); o.T = float3(u0 + uA * a + uB * b, p.y); o.pos = mul(VP, float4(p, 1.)); return o;
}
VI far_v(uint id, uint c) { VI o; uint4 q; float3 P, A, B; farq(id, q, P, A, B); float3 p = P + A * float(c & 1) + B * float(c >> 1); o.I = uint2((id + 1u) | 0x80000000u, 0u); o.T = float3(0., 0., p.y); o.pos = mul(VP, float4(p, 1.)); return o; }
VI vs_geo(uint v : SV_VertexID, uint base : BASE) { return near_v(base + (v >> 2), v & 3); }
VI vs_far(uint v : SV_VertexID, uint base : BASE) { return far_v(base + (v >> 2), v & 3); }
VI vs_list(uint v : SV_VertexID) { if (v & 0x40000000u) return far_v((v & 0x3fffffffu) >> 2, v & 3); return near_v(v >> 2, v & 3); }
uint ps_geo(VI i) : SV_Target { return i.I.x; }
uint ps_far(VI i) : SV_Target { if (i.T.z < Clip) discard; return i.I.x; }
uint ps_cut(VI i) : SV_Target { float a = Tex.SampleBias(Blocks, float3(i.T.xy, float(i.I.y)), PBias).a; if ((a < .42 && i.I.x < 0x80000000u) || i.T.z < Clip) discard; return i.I.x; }

// ---------- что видно с места: видеокарта сама отмечает номера и собирает из них список ----------
RWByteAddressBuffer Mask : register(u0); RWByteAddressBuffer Idx : register(u1); RWByteAddressBuffer Args : register(u2);
[numthreads(8, 8, 1)] void cs_mark(uint3 t : SV_DispatchThreadID) { uint v = Id.Load(int3(t.xy, 0)); if (v == 0) return; uint i = (v >> 31) ? uint(FarBase) + (v & 0x7fffffffu) - 1 : v - 1, b = 1u << (i & 31), o; if (!(Mask.Load((i >> 5) * 4) & b)) Mask.InterlockedOr((i >> 5) * 4, b, o); }
[numthreads(64, 1, 1)] void cs_pack(uint3 t : SV_DispatchThreadID) {
  uint w = Mask.Load(t.x * 4), n = countbits(w), at, cap; if (n == 0) return; Idx.GetDimensions(cap); cap /= 4; Args.InterlockedAdd(0, n * 6, at); uint fb = uint(FarBase);
  [loop] while (w != 0) { uint id = t.x * 32 + firstbitlow(w); w &= w - 1; uint v = id < fb ? id * 4 : 0x40000000u | ((id - fb) * 4); if (at + 6 <= cap) { Idx.Store3(at * 4, uint3(v, v + 1, v + 2)); Idx.Store3(at * 4 + 12, uint3(v + 2, v + 1, v + 3)); } at += 6; }
}

float shadow(float3 p, float3 n) {
  float3 s = mul(ShVP, float4(p + n * .40, 1.)).xyz; float2 c = s.xy * .5 + .5, e = abs(c - .5); float o = max(e.x, e.y); if (o > .499) return 1.; float z = s.z - .00035, t = ShTexel * .6; c.y = 1. - c.y;
  float r = .25 * (Sh.SampleCmpLevelZero(Cmp, c + float2(-t, -t), z).r + Sh.SampleCmpLevelZero(Cmp, c + float2(t, -t), z).r + Sh.SampleCmpLevelZero(Cmp, c + float2(-t, t), z).r + Sh.SampleCmpLevelZero(Cmp, c + float2(t, t), z).r); return lerp(r, 1., smoothstep(.44, .499, o));
}
// кольцо света от клика бежит по блокам
float ring(float3 c, float T) { float r = 0.; if (RingK > 0.) [unroll] for (int i = 0; i < 4; i++) { float t = T - Poke[i].w; if (t >= 0. && t <= 4.) { float g = PokeK[i], d = distance(c, Poke[i].xyz), x = (d - t * 34. * g) / (1.5 * g + .7); r = max(r, exp(-x * x) * exp(-t * .62) * smoothstep(1., .75, d / (140. * g))); } } return r; }

// ---------- второй проход: каждый пиксель красится ровно один раз ----------
struct O2 { float4 c : SV_Target0; float4 n : SV_Target1; };
O2 ps_shade(float4 pos : SV_Position) {
  O2 r; uint I = Id.Load(int3(pos.xy, 0)); if (I == 0u) discard; float2 g = gl(pos); float by = bayer(floor(g / SS)) - .5; float2 e = g * Px * 2. - 1.; uint id = (I & 0x7fffffffu) - 1;
  float3 X = Rt * Tan.x, Y = Up * Tan.y, d = Fw + X * (e.x + Off.x) + Y * (e.y + Off.y); X *= 2. * Px.x; Y *= 2. * Px.y; d.y *= Mir; X.y *= Mir; Y.y *= Mir; uint4 q; float3 P, A, B;
  [branch] if ((I >> 31) > 0u) {
    farq(id, q, P, A, B); float3 n = normalize(cross(A, B)), p = Eye + d * (dot(P - Eye, n) / dot(d, n)); float s = float((q.z >> 16) & 255u), o = float(q.z >> 24) / 255.; float3 c = floor((p - n * .05) / max(1., s * .5)), al = pow(float3(q.w & 255u, (q.w >> 8) & 255u, (q.w >> 16) & 255u) / 255., 2.2) * (.80 + .36 * h13(c));
    if (Snow > 0. && n.y > .5 && h12(c.xz) < Snow * .9) al = lerp(al, float3(.80, .87, .97), .93);
    al *= lerp(Gnd, Sky, n.y * .5 + .5) * o * o + SunC * (max(dot(n, Sun), 0.) * .86 + float(q.y >> 24) * .08); r.c = float4(air(al, p, by), 1.); r.n = float4(n * (1. - MF) * .5 + .5, 0.); return r; }
  uint4 k; float2 s, u0, uA, uB; quad(id, q, k, P, A, B, s); uvs(k, s, u0, uA, uB); int ty = int((k.x >> 24) & 15u); float3 N = cross(A, B), n = normalize(N), cell = floor(P + .5 * (A + B) - n * .03); float4 m = live(cell, ty, ((q.w >> 26) & 1u) > 0u);
  if (ty == 3) { float3 a = sway(P, cell), b = sway(P + A, cell) - a, c = sway(P + B, cell) - a; P += a; A += b; B += c; N = cross(A, B); } P += m.xyz;
  float dn = dot(d, N), t = dot(P - Eye, N) / dn, nn = 1. / dot(N, N); float3 p = Eye + d * t, h = p - P, dx = t * (X - d * (dot(X, N) / dn)), dy = t * (Y - d * (dot(Y, N) / dn)), bn = cross(B, N) * nn, na = cross(N, A) * nn;
  float2 f = clamp(float2(dot(h, bn), dot(h, na)), 0., 1.); float mb = exp2(MipBias); float3 al = Tex.SampleGrad(Blocks, float3(u0 + uA * f.x + uB * f.y, float(k.w >> 16)), (uA * dot(dx, bn) + uB * dot(dx, na)) * mb, (uA * dot(dy, bn) + uB * dot(dy, na)) * mb).rgb;
  float4 ao4 = float4(q.z & 31u, (q.z >> 5) & 31u, (q.z >> 10) & 31u, (q.z >> 15) & 31u) / 31.; float vao = lerp(lerp(ao4.x, ao4.y, f.x), lerp(ao4.z, ao4.w, f.x), f.y), sky = float((q.w >> 22) & 15u) / 15., em = float(k.y >> 24) / 255.;
  al *= Pal.Load(int3(q.w & 1023u, 0, 0)).rgb; float3 li = Pal.Load(int3((q.z >> 20) & 255u, 1, 0)).rgb; bool leafy = ty == 1 || ty == 5; if (ty == 5) al *= float3(1., .66, .80);
  float2 c2 = floor(p.xz - n.xz * .02);
  if (Snow > 0.) { float3 sn = float3(.80, .87, .97);
    if (ty == 3) al = lerp(al, sn, Snow * (.16 + .5 * smoothstep(.15, .95, frac(p.y)) * step(.35, h12(floor(p.xz * 5.) + floor(p.y * 4.)))));
    else if (n.y > .5) { float g2 = sky * Snow, rr = h12(floor(p.xz * 4.)) * .22 + h12(c2) * .2 + h12(floor(c2 / 3.) + 3.) * .26 + h12(floor(c2 / 7.) + 9.) * .32; if (g2 > rr * .92 + .08) al = lerp(al, sn, .93); }
    else if (n.y > -.5 && sky > .75 && frac(p.y) > .80 && h12(floor(p.xz * 3.) + cell.y) < Snow * .75) al = lerp(al, sn, .85); }
  if (ty == 3) n = float3(0., 1., 0.);
  float nl = max(dot(n, Sun), 0.), sh = 0.; [branch] if (nl > 0.) sh = shadow(p, n); float ao = .14 + .86 * vao * (.30 * vao + .70); float3 lit = al * (lerp(Gnd, Sky, n.y * .5 + .5) * ao + SunC * (nl * sh + (leafy ? .14 * sh : 0.)));
  float fl = .94 + .06 * sin(Time * 7. + h13(cell) * 40.); float3 lamp = li * Lamp * fl; lit += al * lamp * 4.2 + lamp * .045;
  if (em > 0.) lit += al * al * (1.2 + Lamp * 5.) * em + float3(1., .62, .28) * al * Lamp * em * 1.2;
  float hot = max(m.w, 0.); lit = lerp(lit, lit * .55 + float3(1., .62, .26) * (.16 + al * 1.5), hot * .7); float rg = ring(floor(p - n * .03) + .5, Time); lit += float3(.52, 1., .10) * (.20 + al * 1.5) * rg * (1.1 + Lamp); lit = air(lit, p, by);
  r.c = float4(lit, 1.); r.n = float4(n * (1. - MF) * .5 + .5, clamp(em * (.25 + Lamp) + hot * .35 + rg * .5, 0., 1.) * (1. - MF)); return r;
}

// ---------- вода ----------
struct VW { float3 p : P; nointerpolation float3 n : N; nointerpolation float b : B; float4 pos : SV_Position; };
VW wat(float3 P, float3 A, float3 B, float b, uint c) { VW o; o.p = P + A * float(c & 1) + B * float(c >> 1); o.n = normalize(cross(A, B)); o.b = b; o.pos = mul(VP, float4(o.p, 1.)); return o; }
VW vs_sea(uint v : SV_VertexID, uint base : BASE) { float4 s = Sea[(v >> 2) & 3]; return wat(float3(s.x, SeaY, s.y), float3(0, 0, s.w), float3(s.z, 0, 0), .78, v & 3); }
VW vs_water(uint v : SV_VertexID, uint base : BASE) { uint4 q, k; float3 P, A, B; float2 s; quad(base + (v >> 2), q, k, P, A, B, s); return wat(P, A, B, Pal.Load(int3(q.w & 1023u, 0, 0)).a, v & 3); }
O2 ps_water(VW i) {
  O2 r; float2 g = gl(i.pos); float by = bayer(floor(g / SS)) - .5; float3 v = i.p - Eye; float t = length(v); float3 d = v / t, c; float bl = 0.; float3 light = Sky * 1.15 + SunC * .42 * max(Sun.y, 0.);
  if (abs(i.n.y) < .5) { float2 q = floor(float2(dot(i.p.xz, float2(abs(i.n.z), abs(i.n.x))) * 2., (i.p.y + Time * 11.) * .7)); float s = h12(q); c = (float3(.05, .22, .42) + (s > .78 ? float3(.42, .62, .78) : (float3)(s * .05))) * light; }
  else { // рябь: клетка крупнее с расстоянием, чтобы даль не мерцала
    float S = exp2(max(0., floor(log2(max(t / 60., 1.))))) * .5; float2 w = (floor(i.p.xz / S) + .5) * S; float T = floor(Time * 6.) / 6.;
    float a = sin(w.x * .31 + w.y * .62 + T * 1.7) + sin(w.x * -.47 + w.y * .38 - T * 1.3) * .8 + sin(w.x * 1.13 + w.y * 1.71 + T * 2.6) * .5 * smoothstep(260., 40., t); float e = cos(w.x * .53 - w.y * .44 + T * 1.5) + cos(w.y * 1.27 + w.x * .7 - T * 2.2) * .6 * smoothstep(260., 40., t);
    float fr = .05 + .88 * pow(1. - clamp(-d.y, 0., 1.), 3.4); float3 rr = normalize(float3(d.x + a * .012, -d.y, d.z + e * .012)), rf;
    [branch] if (RefK > .5) { float2 u = clamp(g * Px + float2(e * 1.3, a * 2.6) * Px * SS * lerp(1.6, .55, clamp(t / 420., 0., 1.)), .001, .999); rf = Ref.SampleLevel(Lin, float2(u.x, 1. - u.y), 0).rgb; } else rf = skyc(rr, by);
    float3 body = lerp(float3(.012, .085, .17), float3(.030, .20, .30), i.b) * light; float sh = shadow(i.p, float3(0., 1., 0.)); body *= lerp(.72, 1., sh);
    c = lerp(body, rf, fr); if (a * e > 1.55) c += light * .05 + rf * .10;
    float3 q = normalize(float3(d.x + a * .05, -d.y + .01, d.z + e * .05)); float k = pow(max(dot(q, Disc), 0.), 220.) * GlowK; c += Glow * k * 1.5; bl += k * .4; k = pow(max(dot(q, Moon), 0.), 260.) * StarK; c += float3(.8, .9, 1.15) * k * 1.1; bl += k * .22; }
  float rg = ring(floor(i.p) + .5, Time); c += float3(.52, 1., .10) * rg * .55; bl += rg * .35;
  r.c = float4(air(c, i.p, by), 1.); r.n = float4(.5, .5, .5, clamp(bl, 0., .6) * (1. - MF)); return r;
}

// ---------- небо: солнце и луна квадратные, облака кубические ----------
struct VF { float2 q : Q; float4 pos : SV_Position; }; // q снизу вверх
VF vs_full(uint v : SV_VertexID) { VF o; float2 p = float2((v << 1) & 2, v & 2); o.q = p; o.pos = float4(p * 2. - 1., 0., 1.); return o; }
VF vs_sky(uint v : SV_VertexID) { VF o = vs_full(v); o.pos.z = 1.; return o; }
float2 uv(float2 q) { return float2(q.x, 1. - q.y); }
float cov(float2 c, float th) { float a = Noise.SampleLevel(NearRep, (c + .5) / 128., 0), b = Noise.SampleLevel(NearRep, (c * .29 + float2(41.3, 17.9)) / 128., 0); return step(th, a * .55 + b * .45); }
bool sheet(float3 o, float3 d, float y0, float y1, float S, float2 dr, float th, float far, out float T, out float3 N) {
  T = 0; N = 0; float a = (y0 - o.y) / d.y, b = (y1 - o.y) / d.y; if (a > b) { float s = a; a = b; b = s; } a = max(a, 0.); if (b <= a || a > far) return false;
  float3 p = o + d * (a + .001); float2 q = (p.xz + dr) / S; int2 c = int2(floor(q)); float2 dd = d.xz / S; int2 st = int2(dd.x > 0. ? 1 : -1, dd.y > 0. ? 1 : -1); float2 inv = 1. / max(abs(dd), 1e-6);
  float2 tm = float2(st.x > 0 ? 1. - (q.x - float(c.x)) : q.x - float(c.x), st.y > 0 ? 1. - (q.y - float(c.y)) : q.y - float(c.y)) * inv + a; N = float3(0., d.y > 0. ? -1. : 1., 0.); float t = a; bool hit = false;
  [loop] for (int i = 0; i < Steps; i++) { if (cov(float2(c), th) > .5) { T = t; hit = true; break; } if (tm.x < tm.y) { t = tm.x; tm.x += inv.x; c.x += st.x; N = float3(-float(st.x), 0., 0.); } else { t = tm.y; tm.y += inv.y; c.y += st.y; N = float3(0., 0., -float(st.y)); } if (t > b || t > far) break; }
  return hit;
}
O2 ps_sky(VF i) {
  O2 r; float2 s = i.q * 2. - 1.; float3 d = normalize(Fw + Rt * (s.x + Off.x) * Tan.x + Up * (s.y + Off.y) * Tan.y), o = Eye; if (Mir < 0.) { d.y = -d.y; o.y = -2.225 - o.y; } d.y = max(d.y, Mir < 0. ? .002 : d.y); float2 px = floor(gl(i.pos) / SS); float by = bayer(px) - .5;
  float3 col = skyc(d, by); float bl = 0.;
  [branch] if (StarK > .01 && d.y > -.02) { float3 a = abs(d); float2 q = a.y > a.x && a.y > a.z ? d.xz / a.y : a.x > a.z ? d.zy / a.x + 7. : d.xy / a.z + 13.; float bd = dot(d, normalize(float3(.55, .42, -.72))) * 3.2, band = exp(-bd * bd); col += float3(.16, .15, .34) * band * (.55 + .45 * Noise.SampleLevel(NearRep, floor(q * 60.) / 128., 0)) * StarK * .32 * smoothstep(0., .25, d.y);
    float2 c = floor(q * 150.); float h = h12(c), lim = .9925 - band * .010; if (h > lim) { float tw = .6 + .4 * sin(Time * (1. + h12(c + 5.) * 2.5) + h * 900.); col += float3(.75, .85, 1.1) * tw * StarK * (h > .9985 ? 1.7 : .5) * smoothstep(0., .14, d.y); } }
  float3 ax = normalize(cross(Disc, float3(0., 1., 0.))), ay = cross(ax, Disc); float2 m = float2(dot(d, ax), dot(d, ay));
  if (dot(d, Disc) > 0. && SunVis > .01 && max(abs(m.x), abs(m.y)) < .044) { float q = max(abs(m.x), abs(m.y)) / .044; col = lerp(col, q > .74 ? float3(3.2, 1.75, .55) : float3(3.9, 3.0, 1.6), SunVis); bl = SunVis * .45; }
  float3 mx = normalize(cross(Moon, float3(0., 1., 0.))), my = cross(mx, Moon); m = float2(dot(d, mx), dot(d, my)) / .036;
  if (StarK > .05 && dot(d, Moon) > 0.) { float g = length(m); col += float3(.20, .27, .50) * exp(-g * .34) * .34 * StarK; if (max(abs(m.x), abs(m.y)) < 1.) { float2 c = floor((m * .5 + .5) * 8.); float x = (c.x - 3.5) / 4.; float lm = MoonPhase < .5 ? step(1. - MoonPhase * 4., x + .001) : step(x, 1. - (MoonPhase - .5) * 4.); float cr = h12(c + 3.) > .70 ? .62 : 1.; if (lm > .5) { col = lerp(col, float3(1.0, 1.08, 1.28) * cr, StarK); bl = .36 * StarK; } else col = lerp(col, float3(.05, .07, .17), .7 * StarK); } }
  float T; float3 N; [branch] if (d.y > .004) {
    [unroll] for (int k = 1; k >= 0; k--) { float hi = k == 1 ? 250. : 134., hh = k == 1 ? 5. : 13., th = k == 1 ? .72 : lerp(.90, .40, Cover), S = k == 1 ? 34. : 19., wd = k == 1 ? 1.1 : 2.0; if (sheet(o, d, hi, hi + hh, S, float2(Time * wd + 90., 40. * float(k) + Time * wd * .3), th, 5200., T, N)) { float cy = clamp((o.y + d.y * T - hi) / hh, 0., 1.);
      float nl = max(dot(N, Sun), 0.); float3 c = N.y < -.5 ? lerp(Cd, Cs, .55) : lerp(lerp(Cd, Cs, .75), lerp(Cs, Cl, .55 + .45 * nl), smoothstep(-.15, .95, cy)); float sd = max(dot(d, Disc), 0.); c += Glow * (pow(sd, 8.) * .12 + pow(sd, 60.) * .22) * GlowK; float f = 1. - exp(-pow(T / (k == 1 ? 2300. : 1500.), 1.4)); float3 hz = skyc(normalize(float3(d.x, d.y * .5 + .02, d.z)), by); c = lerp(c, hz, clamp(f + by * .05, 0., 1.)); float al = k == 1 ? .42 : .94; col = lerp(col, c, al * (1. - f * .35)); bl *= 1. - al; } } }
  if (Mir > 0.) { col = mist(col, o + d * 3000., by); bl *= 1. - MF; } r.c = float4(col + Flash, 1.); r.n = float4(.5, .5, .5, bl); return r;
}

// ---------- кубики: дым, лепестки, снег, осколки, очки, кенты ----------
struct VC { nointerpolation float3 n : N; nointerpolation float4 c : C; nointerpolation float e : E; float3 p : P; float4 pos : SV_Position; };
static const float3 FN[6] = { float3(1, 0, 0), float3(-1, 0, 0), float3(0, 1, 0), float3(0, -1, 0), float3(0, 0, 1), float3(0, 0, -1) };
VC vs_cube(uint v : SV_VertexID, float4 iP : A, float4 iC : B, float4 iS : D) {
  VC o; int f = v / 6, c = v % 6; float2 q = c == 0 ? float2(-1, -1) : c == 1 || c == 3 ? float2(1, -1) : c == 2 || c == 5 ? float2(-1, 1) : float2(1, 1); float3 n = FN[f], a = abs(n.y) > .5 ? float3(1, 0, 0) : float3(0, 1, 0), b = cross(n, a), l = n + a * q.x + b * q.y;
  float s = sin(iS.w), k = cos(iS.w); l *= .5 * iS.xyz; float3 p = iP.xyz + float3(k * l.x + s * l.z, l.y, -s * l.x + k * l.z); o.n = float3(k * n.x + s * n.z, n.y, -s * n.x + k * n.z); o.c = iC; o.e = iP.w; o.p = p; o.pos = mul(VP, float4(p, 1.)); return o;
}
O2 ps_cube(VC i) { O2 r; if (i.p.y < Clip) discard; float b = bayer(floor(gl(i.pos) / SS)); if (i.c.a < .995 && i.c.a < b) discard; float3 n = normalize(i.n), a = i.c.rgb, c = a * (lerp(Gnd, Sky, n.y * .5 + .5) * .9 + SunC * max(dot(n, Sun), 0.) * .9) + a * i.e * 3.; r.c = float4(air(c, i.p, b - .5), 1.); r.n = float4(n * .5 + .5, i.e * .8); return r; }

// ---------- свечение, лучи и сборка кадра ----------
float4 ps_bright(VF i) : SV_Target { float3 c = 0; float w, h; T0.GetDimensions(w, h); float2 t = 1. / float2(w, h); [unroll] for (int y = 0; y < 2; y++) [unroll] for (int x = 0; x < 2; x++) { float2 q = uv(i.q) + (float2(x, y) - .5) * t * 2.; c += min(T0.SampleLevel(Lin, q, 0).rgb, 6.) * T1.SampleLevel(Pt, q, 0).a; } return float4(c * .25, 1.); }
float4 ps_blur(VF i) : SV_Target { float w, h; T0.GetDimensions(w, h); float2 t = BD / float2(w, h), q = uv(i.q); float3 c = T0.SampleLevel(Lin, q, 0).rgb * .227; c += (T0.SampleLevel(Lin, q + t * 1.385, 0).rgb + T0.SampleLevel(Lin, q - t * 1.385, 0).rgb) * .316; c += (T0.SampleLevel(Lin, q + t * 3.231, 0).rgb + T0.SampleLevel(Lin, q - t * 3.231, 0).rgb) * .0703; return float4(c, 1.); }
float ps_rays(VF i) : SV_Target { float s = 0., w, h; T0.GetDimensions(w, h); float j = bayer(floor(i.pos.xy)); [loop] for (int k = 0; k < 20; k++) { float2 q = lerp(i.q, SunP, (float(k) + j) / 20. * .94), e = abs(q - .5); if (max(e.x, e.y) > .5) s += .6; else s += step(.999999, TD.SampleLevel(Pt, uv(q), 0)); } s /= 20.; float r = length((i.q - SunP) * float2(Asp, 1.)); return s * s * exp(-r * 1.9); }
float lin(float d) { float z = d * 2. - 1.; return 2. * Near * Far / (Far + Near - z * (Far - Near)); }
// ---------- кенты: модель игрока из игры, в полном разрешении окна ----------
struct VD { float4 pos : SV_Position; float2 t : TEXCOORD0; nointerpolation float4 c : TEXCOORD1; };
// D.w это размер в скине и вид грани: 0 скин, 1 просто цвет, 2 тень под ногами, 3 ещё не собранная часть тела
VD vs_doll(uint v : SV_VertexID, float4 iP : A, float4 iC : B, float4 iS : D) {
  VD o; uint c = v < 3 ? v : v == 3 ? 2 : v == 4 ? 1 : 3; float i = float(c & 1), j = float(c >> 1); float3 p = iP.xyz + iC.xyz * i + iS.xyz * j * (i > .5 ? iS.w : 1.); float k = floor(iC.w / 4225.), r = iC.w - k * 4225.; float2 s = float2(fmod(r, 65.), floor(r / 65. + .001)) - 32.;
  float3 n = normalize(cross(iS.xyz, iC.xyz)), f = normalize(float3(-Fw.x, 0., -Fw.z)), t = float3(f.z, 0., -f.x); float l = saturate(.46 + .42 * max(dot(n, f), 0.) + .54 * max(n.y, 0.) + .24 * max(-dot(n, t), 0.) + .08 * max(dot(n, t), 0.));
  o.pos = mul(VP, float4(p, 1.)); o.t = k > .5 && k < 2.5 ? float2(i, j) * 2. - 1. : float2(fmod(iP.w, 128.), floor(iP.w / 128.)) + s * float2(i, j); o.c = k > .5 && k < 1.5 ? float4(floor(iP.w / 65536.), fmod(floor(iP.w / 256.), 256.), fmod(iP.w, 256.), 1.) : float4(l, l, l, k); return o;
}
float4 ps_doll(VD i) : SV_Target {
  if (lin(TD.Load(int3(int2(i.pos.xy * Px), 0))) < lin(i.pos.z) - .16) discard; if (i.c.a > 1.5 && i.c.a < 2.5) { float a = saturate(1. - dot(i.t, i.t)); return float4(0., 0., 0., a * .5 * Dim); }
  float day = 1. - Lamp; float3 tone = lerp(float3(.93, .84, .72), 1., day) * lerp(1., SunC / max(SunC.x, max(SunC.y, SunC.z)), .08 + .2 * day) * Dim; if (i.c.a > .5 && i.c.a < 1.5) return float4(i.c.rgb / 255. * Dim, 1.);
  float4 s = Skin.Load(int3(int2(floor(i.t)), 0)); if (s.a < .5) discard; float a = i.c.a > 2.5 ? .28 : 1.; return float4(s.rgb * i.c.rgb * tone + Flash * .5, 1.) * a;
}
float dep(int2 p) { int s = int(PSS); p = clamp(p, 0, int2(PRes) - 1); float m = 1.; [loop] for (int y = 0; y < s; y++) [loop] for (int x = 0; x < s; x++) m = min(m, TD.Load(int3(p * s + int2(x, y), 0))); return lin(m); }
float3 aces(float3 x) { return clamp((x * (2.51 * x + .03)) / (x * (2.43 * x + .59) + .14), 0., 1.); }
// T0 цвет, T1 нормали, T2 T3 свечение, T5 лучи. Здесь p сверху вниз, gp снизу вверх
float4 ps_post(VF i) : SV_Target {
  int2 p = int2(i.pos.xy), gp = int2(p.x, int(PRes.y) - 1 - p.y); int s = int(PSS); float3 c = 0; float2 q = uv(i.q);
  [loop] for (int y = 0; y < s; y++) [loop] for (int x = 0; x < s; x++) { float3 k = T0.Load(int3(p * s + int2(x, y), 0)).rgb; c += k / (1. + max(k.r, max(k.g, k.b)) * .25); } c /= PSS * PSS; c /= max(1. - max(c.r, max(c.g, c.b)) * .25, .05);
  int3 c0 = int3(p * s + int2(0, s - 1), 0); float d = dep(p), e = 0., hi = 0.; float3 n0 = T1.Load(c0).xyz * 2. - 1.; float gm = length(n0) > .5 ? 1. : 0.;
  if (gm > .5 && d < 900.) { float a = dep(p + int2(1, 0)), b = dep(p - int2(1, 0)), f = dep(p - int2(0, 1)), g = dep(p + int2(0, 1)); float th = 1.6 + d * .030; e = max(max(a - d, b - d), max(f - d, g - d)); e = smoothstep(th, th * 2.6, e) * (1. - smoothstep(120., 620., d)) * smoothstep(.5, 1., length(n0));
    int2 pu = max(p - int2(0, 1), 0); float3 n1 = T1.Load(int3(pu * s + int2(0, s - 1), 0)).xyz * 2. - 1.; if (abs(f - d) < .6 + d * .006 && n0.y < .4 && n1.y > .6) hi = 1. - smoothstep(60., 240., d); }
  c *= 1. - e * Edge; c *= 1. + hi * .14; c += (T2.SampleLevel(Lin, q, 0).rgb * .55 + T3.SampleLevel(Lin, q, 0).rgb * .75) * Bloom; if (Ray.r > .001) c += Ray * T5.SampleLevel(Lin, q, 0).r;
  c = aces(c * .92); c = pow(c, 1. / 2.2); float l = dot(c, float3(.3, .59, .11)); c = lerp((float3)l, c, 1.08); c = lerp(c, c * TintSh, (1. - l) * .35);
  c *= Dim; { float lv = gm > .5 ? Levels * 1.6 : Levels; c = floor(c * lv + bayer(float2(gp))) / lv; }
  if (Foot.z > 0.) { float2 w = (float2(gp) + .5) / Foot.xy; float k = clamp((1. - length(w)) * 1.9, 0., 1.); k = max(k, clamp(1.4 * (1. - float(gp.y) / Foot.w), 0., .8)) * Foot.z; k = floor(k * 5. + bayer(float2(gp))) / 5.; c = lerp(c, float3(.071, .079, .114), k * .92); }
  return float4(c, 1.);
}
// окно: снизу мир или своя картинка, сверху интерфейс, всё целыми крупными пикселями
float4 ps_out(VF i) : SV_Target { int3 p = int3(int2(i.pos.xy / K), 0); float3 c = float3(.0784, .0863, .1216); [branch] if (PicOn > 1.5) c = lerp(c * 0, T1.SampleLevel(Pt, i.pos.xy * PicScale + PicOff, 0).rgb, PicDim); else if (PicOn > .5) c = T1.SampleLevel(Lin, i.pos.xy * PicScale + PicOff, 0).rgb * PicDim; else if (PicOn > -.5) { c = T0.Load(p).rgb; if (Crew.x > 0.) { float4 h = T3.SampleLevel(Lin, i.pos.xy * Crew, 0); c = c * (1. - h.a) + h.rgb; } } float4 u = T2.Load(int3(int2(i.pos.xy), 0)); return float4(c * (1. - u.a) + u.rgb, 1.); }
