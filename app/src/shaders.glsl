// Те же шейдеры, что в shaders.hlsl, для видеокарт без Direct3D (Mac): OpenGL 4.1. Меняешь один файл, поменяй и второй.
// Каждая программа собирается из всего файла с одним из имён E_... Верх картинки в первой строке, как в Direct3D: вершины переворачивает main.
layout(std140) uniform FrameCB {
  mat4 ShVP;
  vec3 Zen; float Time; vec3 Mid; float Build; vec3 Hor; float GlowK; vec3 Glow; float Lamp; vec3 Disc; float Snow;
  vec2 Fog; float ShTexel; float MipBias; vec3 Sun; float StarK; vec3 SunC; int Anim; vec3 Sky; float RingK; vec3 Gnd; float Cover;
  vec3 Moon; float MoonPhase; vec3 O; float SunVis; vec3 Wave; float Flash; vec3 Keep; float RefK;
  vec4 Poke[4]; vec4 PokeK; vec3 Cl; float SeaY; vec3 Cs; float FarBase; vec3 Cd; float Veil;
  vec3 Fw; float Pad1; vec3 Rt; float Pad2; vec3 Up; float Pad3; vec2 Tan; vec2 Off; vec4 Sea[4];
};
layout(std140) uniform PassCB { mat4 VP; vec3 Eye; float Clip; vec2 Px; float SS; float Mir; vec2 Res; int Steps; float PBias; 
};
layout(std140) uniform PostCB { vec2 BD; vec2 SunP; float Asp, Near, Far, Bloom; float Edge, Dim, Levels, PSS; vec2 PRes; vec2 Pad4; vec4 Foot; vec3 TintSh; float Pad5; vec3 Ray; float Pad6; 
};
layout(std140) uniform OutCB { vec2 PicScale; vec2 PicOff; float K; float PicOn; float PicDim; float UiOn; vec2 Crew; vec2 PicTexel; 
};
uniform usampler2D Q; uniform usampler2D KS; uniform usampler2D FQ; uniform sampler2D Pal; uniform sampler2DArray Tex; uniform usampler2D Id; uniform sampler2DShadow Sh; uniform sampler2D Noise; uniform sampler2D Ref; uniform sampler2D Skin;
uniform sampler2D T0; uniform sampler2D T1; uniform sampler2D T2; uniform sampler2D T3; uniform sampler2D TD; uniform sampler2D T5;
uvec4 buf(usampler2D s, uint i) { return texelFetch(s, ivec2(int(i & 4095u), int(i >> 12)), 0); } // большие массивы лежат в текстурах шириной 4096
float sstep(float a, float b, float x) { float t = clamp((x - a) / (b - a), 0., 1.); return t * t * (3. - 2. * t); } // встроенная не умеет края наоборот
float h13(vec3 p) { p = fract(p * .1031); p += dot(p, p.zyx + 31.32); return fract((p.x + p.y) * p.z); }
float h12(vec2 p) { vec3 q = fract(p.xyx * .1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
const float BAY[16] = float[16]( 0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5);
float bayer(vec2 f) { ivec2 p = ivec2(f) & 3; return (BAY[p.y * 4 + p.x] + .5) / 16.; }
vec2 gl(vec4 pos) { return vec2(pos.x, Res.y - pos.y); }

// небо как функция направления: из неё же берётся цвет дымки, поэтому даль растворяется без шва
vec3 skyc(vec3 d, float by) { float y = d.y + by * .03; vec3 c = mix(Hor, Mid, sstep(-.02, .20, y)); c = mix(c, Zen, sstep(.15, .68, y)); float s = max(dot(d, Disc), 0.); return c + Glow * (pow(s, 4.) * .055 + pow(s, 28.) * .12) * GlowK; }
// море тумана ниже высоты Veil: пока человек мало наиграл, город под ним. Верх из кубов, как облака. MF: сколько тумана на точке
float MF = 0.;
vec3 mist(vec3 c, vec3 p, float by) {
  if (Veil < -900.) return c; vec3 v = p - Eye; float t = length(v); float k = abs(v.y) > .001 ? clamp((Veil - Eye.y) / v.y, 0., 1.) : 0.; vec2 e = mix(Eye.xz, p.xz, k) + vec2(Time * 1.1, Time * .5);
  float n = textureLod(Noise, (floor(e / 7.) + .5) / 128., 0.).r * .62 + textureLod(Noise, (floor(e / 31. + 17.) + .5) / 128., 0.).r * .38; float H = Veil + (n - .5) * 22., a = Eye.y, b = p.y, lo = min(a, b), hi = max(a, b); float un = hi <= H ? 1. : lo >= H ? 0. : (H - lo) / (hi - lo);
  float f = 1. - exp(-t * un * .055); f = clamp(f + by * .10 * f * (1. - f) * 4., 0., 1.); MF = f; vec3 top = mix(Cs, Cl, clamp(.15 + n * 1.1, 0., 1.)) * .92 + Glow * GlowK * .03; vec3 far = mix(Hor, Mid, .35); return mix(c, mix(top, far, sstep(180., 1500., t * (1. - .5 * un))), f);
}
vec3 air(vec3 c, vec3 p, float by) { vec3 v = p - Eye; float t = length(v); vec3 d = v / max(t, 1e-3); float low = exp(-max(p.y + 1., 0.) / Fog.y); float f = 1. - exp(-pow(t * Fog.x, 1.25) * (.55 + .9 * low)); vec3 hz = mix(Mid, skyc(normalize(vec3(d.x, max(d.y, 0.) + .025, d.z)), 0.), sstep(40., 1000., t)); return mist(mix(c, hz, clamp(f + by * .03 * f, 0., 1.)), p, by); }

// Грани по 16 байт: место, форма, затенение, свет, оттенок. Форма (вектора, развёртка, слой) в палитре форм
ivec3 i3(uint x) { return ivec3(int(x << 24) >> 24, int(x << 16) >> 24, int(x << 8) >> 24); }
void quad(uint id, out uvec4 q, out uvec4 k, out vec3 P, out vec3 A, out vec3 B, out vec2 s) {
  q = buf(Q, id); k = buf(KS, q.y >> 13); s = vec2((q.w >> 10) & 63u, (q.w >> 16) & 63u) + 1.;
  P = vec3(q.x & 16383u, q.y & 8191u, q.x >> 14) / 16. + O; A = vec3(i3(k.x)) * (s.x / 16.); B = vec3(i3(k.y)) * (s.y / 16.);
}
void uvs(uvec4 k, vec2 s, out vec2 u0, out vec2 uA, out vec2 uB) { u0 = vec2(k.z & 255u, (k.z >> 8) & 255u) / 128.; uA = (vec2((k.z >> 16) & 255u, k.z >> 24) / 128. - u0) * s.x; uB = (vec2(k.w & 255u, (k.w >> 8) & 255u) / 128. - u0) * s.y; }
// дальний рельеф: одноцветные грани, шаг сетки растёт с расстоянием
void farq(uint id, out uvec4 q, out vec3 P, out vec3 A, out vec3 B) {
  q = buf(FQ, id); P = vec3(int(q.x << 16) >> 16, int(q.x) >> 16, int(q.y << 16) >> 16); int d = int((q.y >> 16) & 255u); float w = float(q.z & 255u), h = float((q.z >> 8) & 255u), s = float((q.z >> 16) & 255u);
  if (d == 1) { A = vec3(0, 0, h * s); B = vec3(w * s, 0, 0); } else if (d == 2) { A = vec3(0, h, 0); B = vec3(w * s, 0, 0); } else if (d == 3) { P.z += s; A = vec3(w * s, 0, 0); B = vec3(0, h, 0); } else if (d == 4) { A = vec3(0, 0, w * s); B = vec3(0, h, 0); } else { P.x += s; A = vec3(0, h, 0); B = vec3(0, 0, w * s); }
}
// где блок прямо сейчас: xyz сдвиг, w жар. Минус один значит, что его ещё нет
vec4 live(vec3 cell, int ty, bool placed) {
  vec4 r = vec4(0.); if (Anim == 0) return r; bool keep = distance(cell, Keep) < 48.;
  if (Build < 1. && placed && !keep) { // «город собирается»: волна от точки взгляда, блоки прилетают сверху, слой за слоем
    float w = clamp(distance(cell.xz, Wave.xy) / Wave.z, 0., 1.), h = clamp((cell.y - 2.) / 90., 0., 1.), n = h13(cell + 7.);
    float k = clamp((Build * 1.14 - (w * .46 + h * .34 + n * .08)) / .14, 0., 1.), q = 1. - k; if (k <= 0.) return vec4(0, 0, 0, -1);
    if (k < 1.) r = vec4((h13(cell + 1.) - .5) * q * q * 10., q * q * (14. + n * 30.), (h13(cell + 2.) - .5) * q * q * 10., sstep(0., .35, q) * step(.001, k)); }
  if (ty == 6 && (Build >= 1. || keep)) return vec4(0, 0, 0, -1); // луг под постройками виден, только пока их нет
  for (int i = 0; i < 4; i++) { float t = Time - Poke[i].w; if (t >= 0. && t <= 4.) { float g = PokeK[i], d = distance(cell + .5, Poke[i].xyz), x = (d - t * 34. * g) / (5. * g); r.y += exp(-x * x) * exp(-t * 1.1) * 2.6 * g * sstep(0., .12, t) * step(d, 140. * g); } }
  return r;
}
vec3 sway(vec3 p, vec3 cell) { if (fract(p.y + .02) <= .1) return vec3(0.); float s = sin(Time * 1.6 + cell.x * .8 + cell.z * .6) + .5 * sin(Time * 2.9 + cell.z * 1.7); return vec3(.05, 0., .03) * s; }

// ---------- первый проход: номер грани в каждый пиксель ----------
struct VI { uvec2 I; vec3 T; vec4 pos; };
VI near_v(uint id, uint c) {
  VI o; uvec4 q, k; vec3 P, A, B; vec2 s, u0, uA, uB; quad(id, q, k, P, A, B, s); uvs(k, s, u0, uA, uB);
  float a = float(c & 1), b = float(c >> 1); vec3 p = P + A * a + B * b; int ty = int((k.x >> 24) & 15u);
  if (Anim > 0 || ty == 3) { vec3 cell = floor(P + .5 * (A + B) - normalize(cross(A, B)) * .03); vec4 m = live(cell, ty, ((q.w >> 26) & 1u) > 0u); if (ty == 3) p += sway(p, cell); p += m.xyz; if (m.w < 0.) p = vec3(0., -9999., 0.); }
  o.I = uvec2(id + 1u, k.w >> 16); o.T = vec3(u0 + uA * a + uB * b, p.y); o.pos = (VP * vec4(p, 1.)); return o;
}
VI far_v(uint id, uint c) { VI o; uvec4 q; vec3 P, A, B; farq(id, q, P, A, B); vec3 p = P + A * float(c & 1) + B * float(c >> 1); o.I = uvec2((id + 1u) | 0x80000000u, 0u); o.T = vec3(0., 0., p.y); o.pos = (VP * vec4(p, 1.)); return o; }
#ifdef E_vs_geo
uniform uint uBase; flat out uvec2 xI; out vec3 xT;
VI vs_geo(uint v, uint base) { return near_v(base + (v >> 2), v & 3u); }
void main() { VI o = vs_geo(uint(gl_VertexID), uBase); xI = o.I; xT = o.T; vec4 p = o.pos; gl_Position = vec4(p.x, -p.y, 2. * p.z - p.w, p.w); }
#endif
#ifdef E_vs_far
uniform uint uBase; flat out uvec2 xI; out vec3 xT;
VI vs_far(uint v, uint base) { return far_v(base + (v >> 2), v & 3u); }
void main() { VI o = vs_far(uint(gl_VertexID), uBase); xI = o.I; xT = o.T; vec4 p = o.pos; gl_Position = vec4(p.x, -p.y, 2. * p.z - p.w, p.w); }
#endif
#ifdef E_vs_list
flat out uvec2 xI; out vec3 xT;
VI vs_list(uint v) { if ((v & 0x40000000u) != 0u) return far_v((v & 0x3fffffffu) >> 2, v & 3u); return near_v(v >> 2, v & 3u); }
void main() { VI o = vs_list(uint(gl_VertexID)); xI = o.I; xT = o.T; vec4 p = o.pos; gl_Position = vec4(p.x, -p.y, 2. * p.z - p.w, p.w); }
#endif
#ifdef E_ps_geo
layout(location = 0) out uint o0; flat in uvec2 xI; in vec3 xT;
uint ps_geo(VI i) { return i.I.x; }
void main() { VI i; i.I = xI; i.T = xT; i.pos = gl_FragCoord; o0 = ps_geo(i); }
#endif
#ifdef E_ps_far
layout(location = 0) out uint o0; flat in uvec2 xI; in vec3 xT;
uint ps_far(VI i) { if (i.T.z < Clip) discard; return i.I.x; }
void main() { VI i; i.I = xI; i.T = xT; i.pos = gl_FragCoord; o0 = ps_far(i); }
#endif
#ifdef E_ps_cut
layout(location = 0) out uint o0; flat in uvec2 xI; in vec3 xT;
uint ps_cut(VI i) { float a = texture(Tex, vec3(i.T.xy, float(i.I.y)), PBias).a; if ((a < .42 && i.I.x < 0x80000000u) || i.T.z < Clip) discard; return i.I.x; }
void main() { VI i; i.I = xI; i.T = xT; i.pos = gl_FragCoord; o0 = ps_cut(i); }
#endif

float shadow(vec3 p, vec3 n) {
  vec3 s = (ShVP * vec4(p + n * .40, 1.)).xyz; vec2 c = s.xy * .5 + .5, e = abs(c - .5); float o = max(e.x, e.y); if (o > .499) return 1.; float z = s.z - .00035, t = ShTexel * .6; c.y = 1. - c.y;
  float r = .25 * (textureLod(Sh, vec3(c + vec2(-t, -t), z), 0.) + textureLod(Sh, vec3(c + vec2(t, -t), z), 0.) + textureLod(Sh, vec3(c + vec2(-t, t), z), 0.) + textureLod(Sh, vec3(c + vec2(t, t), z), 0.)); return mix(r, 1., sstep(.44, .499, o));
}
// кольцо света от клика бежит по блокам
float ring(vec3 c, float T) { float r = 0.; if (RingK > 0.) for (int i = 0; i < 4; i++) { float t = T - Poke[i].w; if (t >= 0. && t <= 4.) { float g = PokeK[i], d = distance(c, Poke[i].xyz), x = (d - t * 34. * g) / (1.5 * g + .7); r = max(r, exp(-x * x) * exp(-t * .62) * sstep(1., .75, d / (140. * g))); } } return r; }

// ---------- второй проход: каждый пиксель красится ровно один раз ----------
struct O2 { vec4 c; vec4 n; };
#ifdef E_ps_shade
layout(location = 0) out vec4 o0; layout(location = 1) out vec4 o1; 
O2 ps_shade(vec4 pos) {
  O2 r; uint I = texelFetch(Id, ivec2(pos.xy), 0).r; if (I == 0u) discard; vec2 g = gl(pos); float by = bayer(floor(g / SS)) - .5; vec2 e = g * Px * 2. - 1.; uint id = (I & 0x7fffffffu) - 1;
  vec3 X = Rt * Tan.x, Y = Up * Tan.y, d = Fw + X * (e.x + Off.x) + Y * (e.y + Off.y); X *= 2. * Px.x; Y *= 2. * Px.y; d.y *= Mir; X.y *= Mir; Y.y *= Mir; uvec4 q; vec3 P, A, B;
  if ((I >> 31) > 0u) {
    farq(id, q, P, A, B); vec3 n = normalize(cross(A, B)), p = Eye + d * (dot(P - Eye, n) / dot(d, n)); float s = float((q.z >> 16) & 255u), o = float(q.z >> 24) / 255.; vec3 c = floor((p - n * .05) / max(1., s * .5)), al = pow(vec3(q.w & 255u, (q.w >> 8) & 255u, (q.w >> 16) & 255u) / 255., vec3(2.2)) * (.80 + .36 * h13(c));
    if (Snow > 0. && n.y > .5 && h12(c.xz) < Snow * .9) al = mix(al, vec3(.80, .87, .97), .93);
    al *= mix(Gnd, Sky, n.y * .5 + .5) * o * o + SunC * (max(dot(n, Sun), 0.) * .86 + float(q.y >> 24) * .08); r.c = vec4(air(al, p, by), 1.); r.n = vec4(n * (1. - MF) * .5 + .5, 0.); return r; }
  uvec4 k; vec2 s, u0, uA, uB; quad(id, q, k, P, A, B, s); uvs(k, s, u0, uA, uB); int ty = int((k.x >> 24) & 15u); vec3 N = cross(A, B), n = normalize(N), cell = floor(P + .5 * (A + B) - n * .03); vec4 m = live(cell, ty, ((q.w >> 26) & 1u) > 0u);
  if (ty == 3) { vec3 a = sway(P, cell), b = sway(P + A, cell) - a, c = sway(P + B, cell) - a; P += a; A += b; B += c; N = cross(A, B); } P += m.xyz;
  float dn = dot(d, N), t = dot(P - Eye, N) / dn, nn = 1. / dot(N, N); vec3 p = Eye + d * t, h = p - P, dx = t * (X - d * (dot(X, N) / dn)), dy = t * (Y - d * (dot(Y, N) / dn)), bn = cross(B, N) * nn, na = cross(N, A) * nn;
  vec2 f = clamp(vec2(dot(h, bn), dot(h, na)), 0., 1.); float mb = exp2(MipBias); vec3 al = textureGrad(Tex, vec3(u0 + uA * f.x + uB * f.y, float(k.w >> 16)), (uA * dot(dx, bn) + uB * dot(dx, na)) * mb, (uA * dot(dy, bn) + uB * dot(dy, na)) * mb).rgb;
  vec4 ao4 = vec4(q.z & 31u, (q.z >> 5) & 31u, (q.z >> 10) & 31u, (q.z >> 15) & 31u) / 31.; float vao = mix(mix(ao4.x, ao4.y, f.x), mix(ao4.z, ao4.w, f.x), f.y), sky = float((q.w >> 22) & 15u) / 15., em = float(k.y >> 24) / 255.;
  al *= texelFetch(Pal, ivec2(int(q.w & 1023u), int( 0)), 0).rgb; vec3 li = texelFetch(Pal, ivec2(int((q.z >> 20) & 255u), int( 1)), 0).rgb; bool leafy = ty == 1 || ty == 5; if (ty == 5) al *= vec3(1., .66, .80);
  vec2 c2 = floor(p.xz - n.xz * .02);
  if (Snow > 0.) { vec3 sn = vec3(.80, .87, .97);
    if (ty == 3) al = mix(al, sn, Snow * (.16 + .5 * sstep(.15, .95, fract(p.y)) * step(.35, h12(floor(p.xz * 5.) + floor(p.y * 4.)))));
    else if (n.y > .5) { float g2 = sky * Snow, rr = h12(floor(p.xz * 4.)) * .22 + h12(c2) * .2 + h12(floor(c2 / 3.) + 3.) * .26 + h12(floor(c2 / 7.) + 9.) * .32; if (g2 > rr * .92 + .08) al = mix(al, sn, .93); }
    else if (n.y > -.5 && sky > .75 && fract(p.y) > .80 && h12(floor(p.xz * 3.) + cell.y) < Snow * .75) al = mix(al, sn, .85); }
  if (ty == 3) n = vec3(0., 1., 0.);
  float nl = max(dot(n, Sun), 0.), sh = 0.; if (nl > 0.) sh = shadow(p, n); float ao = .14 + .86 * vao * (.30 * vao + .70); vec3 lit = al * (mix(Gnd, Sky, n.y * .5 + .5) * ao + SunC * (nl * sh + (leafy ? .14 * sh : 0.)));
  float fl = .94 + .06 * sin(Time * 7. + h13(cell) * 40.); vec3 lamp = li * Lamp * fl; lit += al * lamp * 4.2 + lamp * .045;
  if (em > 0.) lit += al * al * (1.2 + Lamp * 5.) * em + vec3(1., .62, .28) * al * Lamp * em * 1.2;
  float hot = max(m.w, 0.); lit = mix(lit, lit * .55 + vec3(1., .62, .26) * (.16 + al * 1.5), hot * .7); float rg = ring(floor(p - n * .03) + .5, Time); lit += vec3(.52, 1., .10) * (.20 + al * 1.5) * rg * (1.1 + Lamp); lit = air(lit, p, by);
  r.c = vec4(lit, 1.); r.n = vec4(n * (1. - MF) * .5 + .5, clamp(em * (.25 + Lamp) + hot * .35 + rg * .5, 0., 1.) * (1. - MF)); return r;
}
void main() { O2 r = ps_shade(gl_FragCoord); o0 = r.c; o1 = r.n; }
#endif

// ---------- вода ----------
struct VW { vec3 p; vec3 n; float b; vec4 pos; };
VW wat(vec3 P, vec3 A, vec3 B, float b, uint c) { VW o; o.p = P + A * float(c & 1) + B * float(c >> 1); o.n = normalize(cross(A, B)); o.b = b; o.pos = (VP * vec4(o.p, 1.)); return o; }
#ifdef E_vs_sea
uniform uint uBase; out vec3 wP; flat out vec3 wN; flat out float wB;
VW vs_sea(uint v, uint base) { vec4 s = Sea[(v >> 2) & 3u]; return wat(vec3(s.x, SeaY, s.y), vec3(0, 0, s.w), vec3(s.z, 0, 0), .78, v & 3u); }
void main() { VW o = vs_sea(uint(gl_VertexID), uBase); wP = o.p; wN = o.n; wB = o.b; vec4 p = o.pos; gl_Position = vec4(p.x, -p.y, 2. * p.z - p.w, p.w); }
#endif
#ifdef E_vs_water
uniform uint uBase; out vec3 wP; flat out vec3 wN; flat out float wB;
VW vs_water(uint v, uint base) { uvec4 q, k; vec3 P, A, B; vec2 s; quad(base + (v >> 2), q, k, P, A, B, s); return wat(P, A, B, texelFetch(Pal, ivec2(int(q.w & 1023u), int( 0)), 0).a, v & 3u); }
void main() { VW o = vs_water(uint(gl_VertexID), uBase); wP = o.p; wN = o.n; wB = o.b; vec4 p = o.pos; gl_Position = vec4(p.x, -p.y, 2. * p.z - p.w, p.w); }
#endif
#ifdef E_ps_water
layout(location = 0) out vec4 o0; layout(location = 1) out vec4 o1; in vec3 wP; flat in vec3 wN; flat in float wB;
O2 ps_water(VW i) {
  O2 r; vec2 g = gl(i.pos); float by = bayer(floor(g / SS)) - .5; vec3 v = i.p - Eye; float t = length(v); vec3 d = v / t, c; float bl = 0.; vec3 light = Sky * 1.15 + SunC * .42 * max(Sun.y, 0.);
  if (abs(i.n.y) < .5) { vec2 q = floor(vec2(dot(i.p.xz, vec2(abs(i.n.z), abs(i.n.x))) * 2., (i.p.y + Time * 11.) * .7)); float s = h12(q); c = (vec3(.05, .22, .42) + (s > .78 ? vec3(.42, .62, .78) : vec3(s * .05))) * light; }
  else { // рябь: клетка крупнее с расстоянием, чтобы даль не мерцала
    float S = exp2(max(0., floor(log2(max(t / 60., 1.))))) * .5; vec2 w = (floor(i.p.xz / S) + .5) * S; float T = floor(Time * 6.) / 6.;
    float a = sin(w.x * .31 + w.y * .62 + T * 1.7) + sin(w.x * -.47 + w.y * .38 - T * 1.3) * .8 + sin(w.x * 1.13 + w.y * 1.71 + T * 2.6) * .5 * sstep(260., 40., t); float e = cos(w.x * .53 - w.y * .44 + T * 1.5) + cos(w.y * 1.27 + w.x * .7 - T * 2.2) * .6 * sstep(260., 40., t);
    float fr = .05 + .88 * pow(1. - clamp(-d.y, 0., 1.), 3.4); vec3 rr = normalize(vec3(d.x + a * .012, -d.y, d.z + e * .012)), rf;
    if (RefK > .5) { vec2 u = clamp(g * Px + vec2(e * 1.3, a * 2.6) * Px * SS * mix(1.6, .55, clamp(t / 420., 0., 1.)), .001, .999); rf = textureLod(Ref, vec2(u.x, 1. - u.y), 0.).rgb; } else rf = skyc(rr, by);
    vec3 body = mix(vec3(.012, .085, .17), vec3(.030, .20, .30), i.b) * light; float sh = shadow(i.p, vec3(0., 1., 0.)); body *= mix(.72, 1., sh);
    c = mix(body, rf, fr); if (a * e > 1.55) c += light * .05 + rf * .10;
    vec3 q = normalize(vec3(d.x + a * .05, -d.y + .01, d.z + e * .05)); float k = pow(max(dot(q, Disc), 0.), 220.) * GlowK; c += Glow * k * 1.5; bl += k * .4; k = pow(max(dot(q, Moon), 0.), 260.) * StarK; c += vec3(.8, .9, 1.15) * k * 1.1; bl += k * .22; }
  float rg = ring(floor(i.p) + .5, Time); c += vec3(.52, 1., .10) * rg * .55; bl += rg * .35;
  r.c = vec4(air(c, i.p, by), 1.); r.n = vec4(.5, .5, .5, clamp(bl, 0., .6) * (1. - MF)); return r;
}
void main() { VW i; i.p = wP; i.n = wN; i.b = wB; i.pos = gl_FragCoord; O2 r = ps_water(i); o0 = r.c; o1 = r.n; }
#endif

// ---------- небо: солнце и луна квадратные, облака кубические ----------
struct VF { vec2 q; vec4 pos; }; // q снизу вверх
#if defined(E_vs_full) || defined(E_vs_sky)
out vec2 fQ;
VF vs_full(uint v) { VF o; vec2 p = vec2((v << 1) & 2u, v & 2u); o.q = p; o.pos = vec4(p * 2. - 1., 0., 1.); return o; }
#ifdef E_vs_full
void main() { VF o = vs_full(uint(gl_VertexID)); fQ = o.q; vec4 p = o.pos; gl_Position = vec4(p.x, -p.y, 2. * p.z - p.w, p.w); }
#endif
#endif
#ifdef E_vs_sky
VF vs_sky(uint v) { VF o = vs_full(v); o.pos.z = 1.; return o; }
void main() { VF o = vs_sky(uint(gl_VertexID)); fQ = o.q; vec4 p = o.pos; gl_Position = vec4(p.x, -p.y, 2. * p.z - p.w, p.w); }
#endif
vec2 uv(vec2 q) { return vec2(q.x, 1. - q.y); }
float cov(vec2 c, float th) { float a = textureLod(Noise, (c + .5) / 128., 0.).r, b = textureLod(Noise, (c * .29 + vec2(41.3, 17.9)) / 128., 0.).r; return step(th, a * .55 + b * .45); }
bool sheet(vec3 o, vec3 d, float y0, float y1, float S, vec2 dr, float th, float far, out float T, out vec3 N) {
  T = 0.; N = vec3(0.); float a = (y0 - o.y) / d.y, b = (y1 - o.y) / d.y; if (a > b) { float s = a; a = b; b = s; } a = max(a, 0.); if (b <= a || a > far) return false;
  vec3 p = o + d * (a + .001); vec2 q = (p.xz + dr) / S; ivec2 c = ivec2(floor(q)); vec2 dd = d.xz / S; ivec2 st = ivec2(dd.x > 0. ? 1 : -1, dd.y > 0. ? 1 : -1); vec2 inv = 1. / max(abs(dd), 1e-6);
  vec2 tm = vec2(st.x > 0 ? 1. - (q.x - float(c.x)) : q.x - float(c.x), st.y > 0 ? 1. - (q.y - float(c.y)) : q.y - float(c.y)) * inv + a; N = vec3(0., d.y > 0. ? -1. : 1., 0.); float t = a; bool hit = false;
  for (int i = 0; i < Steps; i++) { if (cov(vec2(c), th) > .5) { T = t; hit = true; break; } if (tm.x < tm.y) { t = tm.x; tm.x += inv.x; c.x += st.x; N = vec3(-float(st.x), 0., 0.); } else { t = tm.y; tm.y += inv.y; c.y += st.y; N = vec3(0., 0., -float(st.y)); } if (t > b || t > far) break; }
  return hit;
}
#ifdef E_ps_sky
layout(location = 0) out vec4 o0; layout(location = 1) out vec4 o1; in vec2 fQ;
O2 ps_sky(VF i) {
  O2 r; vec2 s = i.q * 2. - 1.; vec3 d = normalize(Fw + Rt * (s.x + Off.x) * Tan.x + Up * (s.y + Off.y) * Tan.y), o = Eye; if (Mir < 0.) { d.y = -d.y; o.y = -2.225 - o.y; } d.y = max(d.y, Mir < 0. ? .002 : d.y); vec2 px = floor(gl(i.pos) / SS); float by = bayer(px) - .5;
  vec3 col = skyc(d, by); float bl = 0.;
  if (StarK > .01 && d.y > -.02) { vec3 a = abs(d); vec2 q = a.y > a.x && a.y > a.z ? d.xz / a.y : a.x > a.z ? d.zy / a.x + 7. : d.xy / a.z + 13.; float bd = dot(d, normalize(vec3(.55, .42, -.72))) * 3.2, band = exp(-bd * bd); col += vec3(.16, .15, .34) * band * (.55 + .45 * textureLod(Noise, floor(q * 60.) / 128., 0.).r) * StarK * .32 * sstep(0., .25, d.y);
    vec2 c = floor(q * 150.); float h = h12(c), lim = .9925 - band * .010; if (h > lim) { float tw = .6 + .4 * sin(Time * (1. + h12(c + 5.) * 2.5) + h * 900.); col += vec3(.75, .85, 1.1) * tw * StarK * (h > .9985 ? 1.7 : .5) * sstep(0., .14, d.y); } }
  vec3 ax = normalize(cross(Disc, vec3(0., 1., 0.))), ay = cross(ax, Disc); vec2 m = vec2(dot(d, ax), dot(d, ay));
  if (dot(d, Disc) > 0. && SunVis > .01 && max(abs(m.x), abs(m.y)) < .044) { float q = max(abs(m.x), abs(m.y)) / .044; col = mix(col, q > .74 ? vec3(3.2, 1.75, .55) : vec3(3.9, 3.0, 1.6), SunVis); bl = SunVis * .45; }
  vec3 mx = normalize(cross(Moon, vec3(0., 1., 0.))), my = cross(mx, Moon); m = vec2(dot(d, mx), dot(d, my)) / .036;
  if (StarK > .05 && dot(d, Moon) > 0.) { float g = length(m); col += vec3(.20, .27, .50) * exp(-g * .34) * .34 * StarK; if (max(abs(m.x), abs(m.y)) < 1.) { vec2 c = floor((m * .5 + .5) * 8.); float x = (c.x - 3.5) / 4.; float lm = MoonPhase < .5 ? step(1. - MoonPhase * 4., x + .001) : step(x, 1. - (MoonPhase - .5) * 4.); float cr = h12(c + 3.) > .70 ? .62 : 1.; if (lm > .5) { col = mix(col, vec3(1.0, 1.08, 1.28) * cr, StarK); bl = .36 * StarK; } else col = mix(col, vec3(.05, .07, .17), .7 * StarK); } }
  float T; vec3 N; if (d.y > .004) {
    for (int k = 1; k >= 0; k--) { float hi = k == 1 ? 250. : 134., hh = k == 1 ? 5. : 13., th = k == 1 ? .72 : mix(.90, .40, Cover), S = k == 1 ? 34. : 19., wd = k == 1 ? 1.1 : 2.0; if (sheet(o, d, hi, hi + hh, S, vec2(Time * wd + 90., 40. * float(k) + Time * wd * .3), th, 5200., T, N)) { float cy = clamp((o.y + d.y * T - hi) / hh, 0., 1.);
      float nl = max(dot(N, Sun), 0.); vec3 c = N.y < -.5 ? mix(Cd, Cs, .55) : mix(mix(Cd, Cs, .75), mix(Cs, Cl, .55 + .45 * nl), sstep(-.15, .95, cy)); float sd = max(dot(d, Disc), 0.); c += Glow * (pow(sd, 8.) * .12 + pow(sd, 60.) * .22) * GlowK; float f = 1. - exp(-pow(T / (k == 1 ? 2300. : 1500.), 1.4)); vec3 hz = skyc(normalize(vec3(d.x, d.y * .5 + .02, d.z)), by); c = mix(c, hz, clamp(f + by * .05, 0., 1.)); float al = k == 1 ? .42 : .94; col = mix(col, c, al * (1. - f * .35)); bl *= 1. - al; } } }
  if (Mir > 0.) { col = mist(col, o + d * 3000., by); bl *= 1. - MF; } r.c = vec4(col + Flash, 1.); r.n = vec4(.5, .5, .5, bl); return r;
}
void main() { VF i; i.q = fQ; i.pos = gl_FragCoord; O2 r = ps_sky(i); o0 = r.c; o1 = r.n; }
#endif

// ---------- кубики: дым, лепестки, снег, осколки, очки, кенты ----------
struct VC { vec3 n; vec4 c; float e; vec3 p; vec4 pos; };
const vec3 FN[6] = vec3[6]( vec3(1, 0, 0), vec3(-1, 0, 0), vec3(0, 1, 0), vec3(0, -1, 0), vec3(0, 0, 1), vec3(0, 0, -1) );
#ifdef E_vs_cube
layout(location = 0) in vec4 aA; layout(location = 1) in vec4 aB; layout(location = 2) in vec4 aD; flat out vec3 cN; flat out vec4 cC; flat out float cE; out vec3 cP;
VC vs_cube(uint v, vec4 iP, vec4 iC, vec4 iS) {
  VC o; int f = int(v) / 6, c = int(v) % 6; vec2 q = c == 0 ? vec2(-1, -1) : c == 1 || c == 3 ? vec2(1, -1) : c == 2 || c == 5 ? vec2(-1, 1) : vec2(1, 1); vec3 n = FN[f], a = abs(n.y) > .5 ? vec3(1, 0, 0) : vec3(0, 1, 0), b = cross(n, a), l = n + a * q.x + b * q.y;
  float s = sin(iS.w), k = cos(iS.w); l *= .5 * iS.xyz; vec3 p = iP.xyz + vec3(k * l.x + s * l.z, l.y, -s * l.x + k * l.z); o.n = vec3(k * n.x + s * n.z, n.y, -s * n.x + k * n.z); o.c = iC; o.e = iP.w; o.p = p; o.pos = (VP * vec4(p, 1.)); return o;
}
void main() { VC o = vs_cube(uint(gl_VertexID), aA, aB, aD); cN = o.n; cC = o.c; cE = o.e; cP = o.p; vec4 p = o.pos; gl_Position = vec4(p.x, -p.y, 2. * p.z - p.w, p.w); }
#endif
#ifdef E_ps_cube
layout(location = 0) out vec4 o0; layout(location = 1) out vec4 o1; flat in vec3 cN; flat in vec4 cC; flat in float cE; in vec3 cP;
O2 ps_cube(VC i) { O2 r; if (i.p.y < Clip) discard; float b = bayer(floor(gl(i.pos) / SS)); if (i.c.a < .995 && i.c.a < b) discard; vec3 n = normalize(i.n), a = i.c.rgb, c = a * (mix(Gnd, Sky, n.y * .5 + .5) * .9 + SunC * max(dot(n, Sun), 0.) * .9) + a * i.e * 3.; r.c = vec4(air(c, i.p, b - .5), 1.); r.n = vec4(n * .5 + .5, i.e * .8); return r; }
void main() { VC i; i.n = cN; i.c = cC; i.e = cE; i.p = cP; i.pos = gl_FragCoord; O2 r = ps_cube(i); o0 = r.c; o1 = r.n; }
#endif

// ---------- свечение, лучи и сборка кадра ----------
#ifdef E_ps_bright
layout(location = 0) out vec4 o0; in vec2 fQ;
vec4 ps_bright(VF i) { vec3 c = vec3(0.); float w, h; w = float(textureSize(T0, 0).x); h = float(textureSize(T0, 0).y); vec2 t = 1. / vec2(w, h); for (int y = 0; y < 2; y++) for (int x = 0; x < 2; x++) { vec2 q = uv(i.q) + (vec2(x, y) - .5) * t * 2.; c += min(textureLod(T0, q, 0.).rgb, 6.) * textureLod(T1, q, 0.).a; } return vec4(c * .25, 1.); }
void main() { VF i; i.q = fQ; i.pos = gl_FragCoord; o0 = ps_bright(i); }
#endif
#ifdef E_ps_blur
layout(location = 0) out vec4 o0; in vec2 fQ;
vec4 ps_blur(VF i) { float w, h; w = float(textureSize(T0, 0).x); h = float(textureSize(T0, 0).y); vec2 t = BD / vec2(w, h), q = uv(i.q); vec3 c = textureLod(T0, q, 0.).rgb * .227; c += (textureLod(T0, q + t * 1.385, 0.).rgb + textureLod(T0, q - t * 1.385, 0.).rgb) * .316; c += (textureLod(T0, q + t * 3.231, 0.).rgb + textureLod(T0, q - t * 3.231, 0.).rgb) * .0703; return vec4(c, 1.); }
void main() { VF i; i.q = fQ; i.pos = gl_FragCoord; o0 = ps_blur(i); }
#endif
#ifdef E_ps_rays
layout(location = 0) out float o0; in vec2 fQ;
float ps_rays(VF i) { float s = 0., w, h; w = float(textureSize(T0, 0).x); h = float(textureSize(T0, 0).y); float j = bayer(floor(i.pos.xy)); for (int k = 0; k < 20; k++) { vec2 q = mix(i.q, SunP, (float(k) + j) / 20. * .94), e = abs(q - .5); if (max(e.x, e.y) > .5) s += .6; else s += step(.999999, textureLod(TD, uv(q), 0.).r); } s /= 20.; float r = length((i.q - SunP) * vec2(Asp, 1.)); return s * s * exp(-r * 1.9); }
void main() { VF i; i.q = fQ; i.pos = gl_FragCoord; o0 = ps_rays(i); }
#endif
float lin(float d) { float z = d * 2. - 1.; return 2. * Near * Far / (Far + Near - z * (Far - Near)); }
// ---------- кенты: модель игрока из игры, в полном разрешении окна ----------
#ifdef E_vs_doll
layout(location = 0) in vec4 aA; layout(location = 1) in vec4 aB; layout(location = 2) in vec4 aD; out vec2 dT; flat out vec4 dC;
// D.w это размер в скине и вид грани: 0 скин, 1 просто цвет, 2 тень под ногами, 3 ещё не собранная часть тела
void main() {
  int v = gl_VertexID, c = v < 3 ? v : v == 3 ? 2 : v == 4 ? 1 : 3; float i = float(c & 1), j = float(c >> 1); vec3 p = aA.xyz + aB.xyz * i + aD.xyz * j * (i > .5 ? aD.w : 1.); float k = floor(aB.w / 4225.), r = aB.w - k * 4225.; vec2 s = vec2(mod(r, 65.), floor(r / 65. + .001)) - 32.;
  vec3 n = normalize(cross(aD.xyz, aB.xyz)), f = normalize(vec3(-Fw.x, 0., -Fw.z)), t = vec3(f.z, 0., -f.x); float l = clamp(.46 + .42 * max(dot(n, f), 0.) + .54 * max(n.y, 0.) + .24 * max(-dot(n, t), 0.) + .08 * max(dot(n, t), 0.), 0., 1.);
  vec4 q = VP * vec4(p, 1.); gl_Position = vec4(q.x, -q.y, 2. * q.z - q.w, q.w); dT = k > .5 && k < 2.5 ? vec2(i, j) * 2. - 1. : vec2(mod(aA.w, 128.), floor(aA.w / 128.)) + s * vec2(i, j); dC = k > .5 && k < 1.5 ? vec4(floor(aA.w / 65536.), mod(floor(aA.w / 256.), 256.), mod(aA.w, 256.), 1.) : vec4(l, l, l, k);
}
#endif
#ifdef E_ps_doll
layout(location = 0) out vec4 o0; in vec2 dT; flat in vec4 dC;
void main() {
  if (lin(texelFetch(TD, ivec2(gl_FragCoord.xy * Px), 0).r) < lin(gl_FragCoord.z) - .16) discard; if (dC.a > 1.5 && dC.a < 2.5) { float a = clamp(1. - dot(dT, dT), 0., 1.); o0 = vec4(0., 0., 0., a * .5 * Dim); return; }
  float day = 1. - Lamp; vec3 tone = mix(vec3(.93, .84, .72), vec3(1.), day) * mix(vec3(1.), SunC / max(SunC.x, max(SunC.y, SunC.z)), .08 + .2 * day) * Dim; if (dC.a > .5 && dC.a < 1.5) { o0 = vec4(dC.rgb / 255. * Dim, 1.); return; }
  vec4 s = texelFetch(Skin, ivec2(floor(dT)), 0); if (s.a < .5) discard; float a = dC.a > 2.5 ? .28 : 1.; o0 = vec4(s.rgb * dC.rgb * tone + Flash * .5, 1.) * a;
}
#endif
float dep(ivec2 p) { int s = int(PSS); p = clamp(p, ivec2(0), ivec2(PRes) - 1); float m = 1.; for (int y = 0; y < s; y++) for (int x = 0; x < s; x++) m = min(m, texelFetch(TD, ivec2(p * s + ivec2(x, y)), 0).r); return lin(m); }
vec3 aces(vec3 x) { return clamp((x * (2.51 * x + .03)) / (x * (2.43 * x + .59) + .14), 0., 1.); }
// T0 цвет, T1 нормали, T2 T3 свечение, T5 лучи. Здесь p сверху вниз, gp снизу вверх
#ifdef E_ps_post
layout(location = 0) out vec4 o0; in vec2 fQ;
vec4 ps_post(VF i) {
  ivec2 p = ivec2(i.pos.xy), gp = ivec2(p.x, int(PRes.y) - 1 - p.y); int s = int(PSS); vec3 c = vec3(0.); vec2 q = uv(i.q);
  for (int y = 0; y < s; y++) for (int x = 0; x < s; x++) { vec3 k = texelFetch(T0, ivec2(p * s + ivec2(x, y)), 0).rgb; c += k / (1. + max(k.r, max(k.g, k.b)) * .25); } c /= PSS * PSS; c /= max(1. - max(c.r, max(c.g, c.b)) * .25, .05);
  ivec3 c0 = ivec3(p * s + ivec2(0, s - 1), 0); float d = dep(p), e = 0., hi = 0.; vec3 n0 = texelFetch(T1, c0.xy, 0).xyz * 2. - 1.; float gm = length(n0) > .5 ? 1. : 0.;
  if (gm > .5 && d < 900.) { float a = dep(p + ivec2(1, 0)), b = dep(p - ivec2(1, 0)), f = dep(p - ivec2(0, 1)), g = dep(p + ivec2(0, 1)); float th = 1.6 + d * .030; e = max(max(a - d, b - d), max(f - d, g - d)); e = sstep(th, th * 2.6, e) * (1. - sstep(120., 620., d)) * sstep(.5, 1., length(n0));
    ivec2 pu = max(p - ivec2(0, 1), 0); vec3 n1 = texelFetch(T1, ivec2(pu * s + ivec2(0, s - 1)), 0).xyz * 2. - 1.; if (abs(f - d) < .6 + d * .006 && n0.y < .4 && n1.y > .6) hi = 1. - sstep(60., 240., d); }
  c *= 1. - e * Edge; c *= 1. + hi * .14; c += (textureLod(T2, q, 0.).rgb * .55 + textureLod(T3, q, 0.).rgb * .75) * Bloom; if (Ray.r > .001) c += Ray * textureLod(T5, q, 0.).r;
  c = aces(c * .92); c = pow(c, vec3(1. / 2.2)); float l = dot(c, vec3(.3, .59, .11)); c = mix(vec3(l), c, 1.08); c = mix(c, c * TintSh, (1. - l) * .35);
  c *= Dim; { float lv = gm > .5 ? Levels * 1.6 : Levels; c = floor(c * lv + bayer(vec2(gp))) / lv; }
  if (Foot.z > 0.) { vec2 w = (vec2(gp) + .5) / Foot.xy; float k = clamp((1. - length(w)) * 1.9, 0., 1.); k = max(k, clamp(1.4 * (1. - float(gp.y) / Foot.w), 0., .8)) * Foot.z; k = floor(k * 5. + bayer(vec2(gp))) / 5.; c = mix(c, vec3(.071, .079, .114), k * .92); }
  return vec4(c, 1.);
}
void main() { VF i; i.q = fQ; i.pos = gl_FragCoord; o0 = ps_post(i); }
#endif
// окно: снизу мир или своя картинка, сверху интерфейс, всё целыми крупными пикселями
#ifdef E_ps_out
layout(location = 0) out vec4 o0; in vec2 fQ;
vec4 ps_out(VF i) { ivec3 p = ivec3(ivec2(i.pos.xy / K), 0); vec3 c = vec3(.0784, .0863, .1216); if (PicOn > 1.5) c = mix(c * 0, texelFetch(T1, clamp(ivec2((i.pos.xy * PicScale + PicOff) * vec2(textureSize(T1, 0))), ivec2(0), textureSize(T1, 0) - 1), 0).rgb, PicDim); else if (PicOn > .5) c = textureLod(T1, i.pos.xy * PicScale + PicOff, 0.).rgb * PicDim; else if (PicOn > -.5) { c = texelFetch(T0, p.xy, 0).rgb; if (Crew.x > 0.) { vec4 h = textureLod(T3, i.pos.xy * Crew, 0.); c = c * (1. - h.a) + h.rgb; } } vec4 u = texelFetch(T2, ivec2(i.pos.xy), 0); return vec4(c * (1. - u.a) + u.rgb, 1.); }
void main() { VF i; i.q = fQ; i.pos = gl_FragCoord; o0 = ps_out(i); }
#endif
