// Адрес скачивания сайт узнаёт сам: на https://ник.github.io/репозиторий/ он ведёт в релизы этого же репозитория.
// Если сайт лежит в другом месте, впиши сюда 'ник/репозиторий'.
const REPO = '';
const $ = (s, e = document) => e.querySelector(s), $$ = (s, e = document) => [...e.querySelectorAll(s)];
const root = document.documentElement; root.classList.add('js');
const calm = matchMedia('(prefers-reduced-motion: reduce)');

// ---------- кнопка ----------
const repo = REPO || (location.hostname.endsWith('.github.io') ? location.hostname.split('.')[0] + '/' + (location.pathname.split('/').find(Boolean) || 'promiscuity') : '');
const notes = $$('.note'), tell = s => notes.forEach(n => n.textContent = s), ua = navigator.userAgent;
const phone = /Android|iPhone|iPad|Mobile/.test(ua) || (/Mac/.test(ua) && navigator.maxTouchPoints > 1), mac = !phone && /Mac/.test(ua);
const FILES = { win: 'promiscuity.exe', mac: 'promiscuity-mac.zip' };
function link(a, os) {
  if (repo) a.href = `https://github.com/${repo}/releases/latest/download/${FILES[os]}`;
  else a.addEventListener('click', e => { e.preventDefault(); tell('Лаунчер ещё не выложен. Кнопка заработает, когда он появится на GitHub.'); });
}
for (const a of $$('.get')) link(a, mac ? 'mac' : 'win');
link($('.mac'), 'mac');
if (phone) tell('Открой эту страницу на компе'); else if (mac) tell('Для macOS'); else if (!/Windows/.test(ua)) tell('Есть для Windows и macOS');

// ---------- стрелки: простой значок в один цвет ----------
const DOWN = ['....###....', '....###....', '....###....', '....###....', '###.###.###', '.#########.', '..#######..', '...#####...', '....###....', '.....#.....'];
const turn = g => [...g[0]].map((_, x) => g.map(r => r[x]).reverse().join(''));
function arrow(shape) {
  const n = 2, c = document.createElement('canvas'), w = shape[0].length * n, h = shape.length * n + 2, g = c.getContext('2d'); c.width = w; c.height = h;
  for (const [color, low] of [['#5a3410', 2], ['#ffd23f', 0]]) shape.forEach((r, y) => [...r].forEach((q, x) => { if (q === '#') { g.fillStyle = color; g.fillRect(x * n, y * n + low, n, n); } }));
  c.style.width = `calc(${w} * var(--k))`; c.style.height = `calc(${h} * var(--k))`; return c;
}
const LEFT = turn(DOWN), SHAPES = { down: DOWN, left: LEFT, right: turn(turn(LEFT)) }, sides = $$('.a-left, .a-right');
for (const a of $$('.a-top')) a.append(arrow(DOWN));
function aimSides(tall) { for (const a of sides) a.replaceChildren(arrow(tall ? DOWN : SHAPES[a.dataset.dir])); }

// ---------- первый экран: взлётная полоса ----------
// Кадр 720 на 520 крупных пикселей. Точка схода полосы (360, 260), кнопка встаёт ровно на неё.
const VX = 360, VY = 260, IW = 720, IH = 520, hero = $('#hero'), view = $('#view'), fx = $('#fx'), pic = new Image();
const now = new Date(), hour = now.getHours() + now.getMinutes() / 60, winter = [11, 0, 1].includes(now.getMonth());
const part = winter ? (hour >= 8.5 && hour < 15.5 ? 'day' : hour >= 15.5 && hour < 17.5 ? 'evening' : 'night') : (hour >= 6 && hour < 18.5 ? 'day' : hour >= 18.5 && hour < 21.5 ? 'evening' : 'night');
root.classList.toggle('dusk', !winter && part === 'evening');
let k = 3, W = 480, H = 300, ay = 168, narrow = null, flakes = [];
function fit() {
  const w = hero.clientWidth, h = hero.clientHeight; k = Math.max(Math.min(Math.round(w / 480), Math.floor(h / 280)), 2, Math.ceil(w / IW), Math.ceil(h / 460)); W = Math.ceil(w / k); H = Math.ceil(h / k); ay = Math.round(H * .56);
  root.style.setProperty('--k', k + 'px'); root.style.setProperty('--ay', ay * k + 'px'); const tall = W < 330; if (tall !== narrow) aimSides(narrow = tall); root.classList.toggle('tall', tall);
  for (const c of [view, fx]) { c.width = W; c.height = H; c.style.width = W * k + 'px'; c.style.height = H * k + 'px'; }
  flakes = Array.from({ length: Math.round(W * H / 1500) }, () => ({ x: Math.random() * W, y: Math.random() * H, v: 9 + Math.random() * 14, s: Math.random() < .3 ? 2 : 1, p: Math.random() * 6 })); paint(); frame(last);
}
const ox = () => Math.round(W / 2) - VX, oy = () => ay - VY;
function paint() { if (pic.complete && pic.naturalWidth) view.getContext('2d').drawImage(pic, ox(), oy()); }
let last = 0, seen = true;
function frame(ms) {
  const dt = Math.min(.1, (ms - last) / 1000); last = ms; const t = ms / 1000, g = fx.getContext('2d'); g.clearRect(0, 0, W, H); if (calm.matches) return;
  for (const f of flakes) { f.y += f.v * dt * (winter ? 1 : .6); f.x += Math.sin(t * .8 + f.p) * 6 * dt + (winter ? 3 : 7) * dt; if (f.y > H) { f.y = -2; f.x = Math.random() * W; } if (f.x > W) f.x = -2; g.fillStyle = winter ? '#fff' : f.p < 3 ? '#f7b3cf' : '#f29ac0'; g.fillRect(Math.round(f.x), Math.round(f.y), f.s, winter ? f.s : 1); }
}
let due = 0;
function loop(ms) { if (seen && !document.hidden && ms >= due) { due = ms + 33; frame(ms); } requestAnimationFrame(loop); }
pic.onload = paint; pic.src = `img/hero-${winter ? 'snow-' : ''}${part}.webp`; fit(); addEventListener('resize', fit); requestAnimationFrame(loop);
new IntersectionObserver(e => seen = e[0].isIntersecting).observe(hero);

// ---------- экраны лаунчера ----------
const shots = $$('.window img'), steps = $$('#steps button');
steps.forEach((b, i) => b.addEventListener('click', () => { steps.forEach((o, j) => o.setAttribute('aria-pressed', i === j)); shots.forEach((o, j) => o.classList.toggle('on', i === j)); }));

// ---------- появление блоков ----------
const rise = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) { e.target.classList.add('in'); rise.unobserve(e.target); } }), { threshold: .12 });
for (const s of ['#steps', '#update', '#faq']) $$('h2, li, .words > p, .window, dl div, .qa > div', $(s)).forEach((e, i) => { e.classList.add('rise'); e.style.transitionDelay = Math.min(i, 5) * 70 + 'ms'; rise.observe(e); });
