'use strict';
// Home, the new-tab page: daily photo, big clock, greeting, today's focus, a quote, and optional
// to-dos, focus timer, countdowns and weather. Everything you type stays in this PC's Flanker profile.
(() => {
const H = $('start'); H.classList.add('home');
const KEY = 'flanker.home';
const day = (d = new Date()) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
const uid = () => Math.random().toString(36).slice(2, 10);
const DEF = { name: '', h24: false, show: { search: true, weather: true, focus: true, quote: true, todo: true, timer: true, counts: true, sites: false, greet: true, seconds: false },
  focus: { date: '', text: '', done: false }, lists: [{ id: 'today', name: 'Today', items: [] }, { id: 'inbox', name: 'Inbox', items: [] }], list: 'today',
  timer: { focus: 25, short: 5, long: 15, sound: 'off', vol: 0.5 }, counts: [], wx: { mode: 'here', city: '', unit: 'c', last: null }, own: '', photo: null };
let st; try { st = Object.assign({}, DEF, JSON.parse(localStorage.getItem(KEY) || '{}')); st.show = Object.assign({}, DEF.show, st.show); st.timer = Object.assign({}, DEF.timer, st.timer); st.wx = Object.assign({}, DEF.wx, st.wx); } catch { st = structuredClone(DEF); }
const save = () => localStorage.setItem(KEY, JSON.stringify(st));
const B = (cls, ...kids) => el('button', cls, ...kids);
const ico = (k, s = 18) => svg(I[k] || I.globe, s);

// ---- layout ----
const bgA = el('div', 'bg'), bgB = el('div', 'bg'), veil = el('div', 'veil');
const search = $('search'); search.prepend(ico('search', 17));
const tl = el('div', 'hc tl');
const wx = B('hbtn', ''); wx.id = 'wx'; wx.title = 'Weather'; const pins = el('div'); pins.id = 'pins';
const tr = el('div', 'hc tr', wx, pins);
const clock = el('div'); clock.id = 'clock'; const greet = el('div'); greet.id = 'greet';
const askname = el('form'); askname.id = 'askname'; const nameIn = el('input', 'line'); nameIn.maxLength = 40; nameIn.spellcheck = false; nameIn.autocomplete = 'off'; askname.append(el('label', '', 'Hello, what’s your name?'), nameIn);
const focus = el('div'); focus.id = 'focus'; const sites = $('sites'); sites.classList.add('home-sites');
const mid = el('div', 'hmid', clock, greet, askname, focus, sites);
const gear = B('hbtn', ico('gear_six', 20)); gear.id = 'hgear'; gear.title = 'Settings for this page'; gear.setAttribute('aria-label', gear.title);
const credit = el('div'); credit.id = 'credit'; const bl = el('div', 'hc bl', gear, credit);
const quote = el('div'); quote.id = 'quote'; const bc = el('div', 'hc bc', quote);
const bTimer = B('hbtn', ico('timer'), el('span', 'n', 'Focus')), bCount = B('hbtn', ico('hourglass_medium'), el('span', 'n', 'Countdowns')), bTodo = B('hbtn', ico('list_checks'), el('span', 'n', 'To-do'));
// as you asked: To-do top left, search bottom right
tl.append(bTodo); const br = el('div', 'hc br', bTimer, bCount, search);
H.replaceChildren(bgA, bgB, veil, tl, tr, mid, bl, bc, br);

// ---- panels that open above their button ----
const panels = [];
function panel(btn, title, build, cls = '') {
  const p = el('section', 'hp ' + cls); p.hidden = true; p.setAttribute('aria-label', title); H.append(p); panels.push([p, btn]);
  btn.setAttribute('aria-expanded', 'false');
  btn.onclick = () => { const open = p.hidden; closePanels(); if (open) { build(p); p.hidden = false; btn.setAttribute('aria-expanded', 'true'); play(p, [{ opacity: 0, transform: 'translateY(8px) scale(.97)' }, { opacity: 1, transform: 'none' }], { duration: 260 }); p.querySelector('input.add, input')?.focus(); } };
  p.rebuild = () => { if (!p.hidden) build(p); };
  return p;
}
function closePanels() { for (const [p, b] of panels) { p.hidden = true; b.setAttribute('aria-expanded', 'false'); } }
H.addEventListener('pointerdown', e => { if (!e.target.closest('.hp, .hbtn, #hset')) closePanels(); });
H.addEventListener('keydown', e => { if (e.key === 'Escape') { closePanels(); closeSettings(); } });

// ---- clock and greeting ----
function tick() {
  if (H.hidden) return;
  const d = new Date(); let h = d.getHours(); const m = String(d.getMinutes()).padStart(2, '0');
  let text = st.h24 ? `${String(h).padStart(2, '0')}:${m}` : `${(h % 12) || 12}:${m}`;
  if (st.show.seconds) text += ':' + String(d.getSeconds()).padStart(2, '0');
  if (clock.dataset.t !== text) { clock.dataset.t = text; clock.textContent = text; }
  const part = h < 12 ? 'morning' : h < 18 ? 'afternoon' : 'evening';
  const g = st.name ? `Good ${part}, ${st.name}.` : `Good ${part}.`; if (greet.textContent !== g) greet.textContent = g;
  if (st.focus.date && st.focus.date !== day()) { st.focus = { date: '', text: '', done: false }; save(); drawFocus(); }
  drawPins(); drawTimerButton();
}
setInterval(tick, 1000);

// ---- your name, then today's focus ----
askname.onsubmit = e => { e.preventDefault(); const v = nameIn.value.trim(); if (!v) return; st.name = v; save(); draw(); };
function drawFocus() {
  focus.hidden = !st.show.focus || !st.name;
  if (focus.hidden) return;
  if (!st.focus.text || st.focus.date !== day()) {
    const f = el('form', 'focusq'), i = el('input', 'line'); i.maxLength = 120; i.spellcheck = false; i.autocomplete = 'off'; i.setAttribute('aria-label', 'Main focus for today');
    f.append(el('label', '', 'What is your main focus for today?'), i); f.onsubmit = e => { e.preventDefault(); const v = i.value.trim(); if (!v) return; st.focus = { date: day(), text: v, done: false }; save(); drawFocus(); play(focus.firstChild, [{ opacity: 0, transform: 'translateY(10px)' }, { opacity: 1, transform: 'none' }], { duration: 380 }); };
    focus.replaceChildren(f); return;
  }
  const box = B('tick', svg(I.check, 16)); box.setAttribute('role', 'checkbox'); box.setAttribute('aria-checked', st.focus.done); box.setAttribute('aria-label', 'Done');
  const x = B('fx', svg(I.x, 15)); x.title = 'Clear'; x.setAttribute('aria-label', 'Clear today’s focus');
  const row = el('div', 'frow' + (st.focus.done ? ' done' : ''), box, el('span', 'ft', st.focus.text), x), cheer = el('div', 'cheer', st.focus.done ? 'Nicely done.' : '');
  box.onclick = () => { st.focus.done = !st.focus.done; save(); row.classList.toggle('done', st.focus.done); box.setAttribute('aria-checked', st.focus.done); cheer.textContent = st.focus.done ? ['Nicely done.', 'Well done!', 'That’s the one.', 'Great work.'][Math.floor(Math.random() * 4)] : ''; cheer.classList.toggle('on', st.focus.done); if (st.focus.done) play(box, [{ transform: 'scale(1)' }, { transform: 'scale(1.3)', offset: .4 }, { transform: 'none' }], { duration: 420 }); };
  x.onclick = () => { st.focus = { date: '', text: '', done: false }; save(); drawFocus(); };
  focus.replaceChildren(el('div', 'fdone', el('span', 'lbl', 'Today'), row, cheer)); if (st.focus.done) cheer.classList.add('on');
}

// ---- quote of the day ----
function drawQuote() {
  bc.hidden = !st.show.quote; if (bc.hidden || !window.QUOTES) return;
  const n = Math.floor(Date.now() / 864e5 - new Date().getTimezoneOffset() / 1440), [q, who] = QUOTES[((n % QUOTES.length) + QUOTES.length) % QUOTES.length];
  quote.replaceChildren(`“${q}”`, el('span', 'who', who));
}

// ---- photo ----
let shown = '', front = bgA;
function showPhoto(src) {
  if (!src || src === shown) return; const first = !shown; shown = src;
  // the photo you already have appears at once; only a new one fades in
  if (first) { front.style.transition = 'none'; front.style.backgroundImage = `url("${src}")`; front.classList.add('on'); front.offsetWidth; front.style.transition = ''; return; }
  const i = new Image();
  i.onload = () => { const back = front === bgA ? bgB : bgA; back.style.backgroundImage = `url("${src}")`; back.classList.add('on'); front.classList.remove('on'); front = back; };
  i.src = src;
}
function drawCredit() {
  const p = st.own ? null : st.photo; credit.replaceChildren();
  if (st.own) { credit.append(el('div', 'pt', 'Your photo')); return; }
  if (!p) return;
  const link = (t, u) => { const a = el('a', '', t); a.onclick = () => send('newtab', u); return a; };
  // file names like '004 Chital in Keoladeo National Park Photo by Giles Laurent' become 'Chital in Keoladeo National Park'
  const title = (p.title || '').replace(/^[\d\s_-]+/, '').replace(/\s*[-,(]?\s*(photo|photograph|image)\s+by\s+.*$/i, '').replace(/\s*\(edited\)$/i, '').trim();
  credit.append(el('div', 'pt', title || 'Photo of the day'));
  const by = el('div', 'by'); by.append('Photo by ', p.authorLink ? link(p.author || 'unknown', p.authorLink) : (p.author || 'unknown'), ' on ', link(p.via || 'Wikimedia Commons', p.viaLink || p.page)); if (p.license) by.append(` (${p.license})`); credit.append(by);
}
function photo() { if (st.own) { showPhoto(st.own); drawCredit(); return; } if (st.photo?.day === day() && st.photo.src) { showPhoto(st.photo.src); drawCredit(); } else send('home', 'photo'); }

// ---- weather ----
const WX = c => c === 0 ? ['Clear', 'sun'] : c <= 2 ? ['Partly cloudy', 'cloud_sun'] : c === 3 ? ['Cloudy', 'cloud'] : c <= 48 ? ['Fog', 'cloud_fog'] : c <= 67 ? ['Rain', 'cloud_rain'] : c <= 77 ? ['Snow', 'cloud_snow'] : c <= 82 ? ['Showers', 'cloud_rain'] : c <= 86 ? ['Snow showers', 'cloud_snow'] : ['Thunderstorm', 'cloud_lightning'];
function wxIcon(code, isDay) { let k = WX(code)[1]; if (!isDay) k = k === 'sun' ? 'moon' : k === 'cloud_sun' ? 'cloud_moon' : k; return k; }
let wxAsked = 0;
function weather(force) {
  tr.hidden = !st.show.weather && !st.counts.some(c => c.pin);
  wx.hidden = !st.show.weather; if (wx.hidden) return;
  const w = st.wx.last; drawWx(w);
  if (!force && w && Date.now() - w.at < 30 * 6e4 && w.unit === st.wx.unit) return;
  if (Date.now() - wxAsked < 10000) return; wxAsked = Date.now();
  if (st.wx.mode === 'city' && st.wx.city) send('home', `weather:${st.wx.city}|${st.wx.unit}`);
  else navigator.geolocation.getCurrentPosition(p => send('home', `here:${p.coords.latitude.toFixed(3)},${p.coords.longitude.toFixed(3)}|${st.wx.unit}`), () => { if (!st.wx.last) wx.replaceChildren(el('span', 'c', 'Set your city for weather')); }, { maximumAge: 30 * 6e4, timeout: 15000 });
}
function drawWx(w) {
  if (!w || w.error) { if (w?.error) wx.replaceChildren(el('span', 'c', w.error === 'City not found' ? 'City not found' : 'Weather unavailable')); return; }
  wx.replaceChildren(el('span', 't', ico(wxIcon(w.code, w.day), 24), `${Math.round(w.temp)}°`), el('span', 'c', w.city || WX(w.code)[0]));
  wx.title = `${WX(w.code)[0]}, high ${Math.round(w.hi)}°, low ${Math.round(w.lo)}°`;
}
const wxp = panel(wx, 'Weather', p => {
  const w = st.wx.last; if (!w || w.error) { p.replaceChildren(el('header', '', el('b', '', 'Weather')), el('div', 'body', el('div', 'muted', 'No weather yet. Set your city in this page’s settings.'))); return; }
  const names = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'], d = w.days || {};
  const days = el('div', 'days', ...(d.time || []).map((t, i) => el('div', '', el('span', '', i ? names[new Date(t + 'T12:00').getDay()] : 'Today'), ico(wxIcon(d.weather_code?.[i] ?? 0, 1), 26), el('b', '', `${Math.round(d.temperature_2m_max[i])}°`), el('span', '', `${Math.round(d.temperature_2m_min[i])}°`))));
  p.replaceChildren(el('header', '', el('b', '', `${w.city || 'Weather'}, ${WX(w.code)[0].toLowerCase()}`)), el('div', 'body', days, el('div', 'muted', 'Forecast from Open-Meteo')));
}); wxp.id = 'wxp';

// ---- to-do lists ----
let todoNew = '';
const todo = panel(bTodo, 'To-do', p => {
  p.classList.add('fromtop');
  const L = st.lists.find(l => l.id === st.list) || st.lists[0]; st.list = L.id;
  const lists = el('div', 'lists', ...st.lists.map(l => { const b = B('', l.name, el('span', 'cnt', String(l.items.filter(i => !i.done).length || ''))); b.setAttribute('aria-pressed', l.id === L.id); b.onclick = () => { st.list = l.id; save(); todo.rebuild(); }; b.ondblclick = () => { if (l.id === 'today' || l.id === 'inbox') return; const n = prompt('Rename list', l.name); if (n?.trim()) { l.name = n.trim(); save(); todo.rebuild(); } }; return b; }), (() => { const b = B('', '+ New list'); b.onclick = () => { const n = prompt('Name of the new list'); if (n?.trim()) { const l = { id: uid(), name: n.trim(), items: [] }; st.lists.push(l); st.list = l.id; save(); todo.rebuild(); } }; return b; })());
  const items = L.items.length ? L.items.map(it => { const t = B('tick', svg(I.check, 13)); t.setAttribute('role', 'checkbox'); t.setAttribute('aria-checked', it.done); const rm = B('rm', svg(I.x, 13)); rm.setAttribute('aria-label', 'Delete'); const r = el('div', 'ti' + (it.done ? ' done' : ''), t, el('span', 'tx', it.text), rm); t.onclick = () => { it.done = !it.done; save(); todo.rebuild(); drawTodoButton(); }; rm.onclick = () => { L.items = L.items.filter(x => x !== it); save(); todo.rebuild(); drawTodoButton(); }; return r; }) : [el('div', 'muted', L.id === 'today' ? 'Nothing for today yet. Add something below.' : 'This list is empty.')];
  const add = el('input', 'add'); add.placeholder = 'New to-do'; add.maxLength = 300; add.value = todoNew; add.oninput = () => todoNew = add.value;
  add.onkeydown = e => { if (e.key === 'Enter' && add.value.trim()) { L.items.push({ id: uid(), text: add.value.trim(), done: false }); todoNew = ''; save(); todo.rebuild(); drawTodoButton(); todo.querySelector('input.add')?.focus(); } };
  const foot = el('div', 'foot'); const clear = B('', 'Clear done'); clear.onclick = () => { L.items = L.items.filter(i => !i.done); save(); todo.rebuild(); }; foot.append(clear);
  if (L.id !== 'today' && L.id !== 'inbox') { const del = B('', 'Delete list'); del.onclick = () => { if (confirm(`Delete the list “${L.name}”?`)) { st.lists = st.lists.filter(l => l !== L); st.list = 'today'; save(); todo.rebuild(); drawTodoButton(); } }; foot.append(del); }
  p.replaceChildren(el('header', '', el('b', '', 'To-do')), lists, el('div', 'body', ...items, add), foot);
});
function drawTodoButton() { const n = st.lists.find(l => l.id === 'today')?.items.filter(i => !i.done).length || 0; bTodo.querySelector('.n').textContent = n ? `To-do (${n})` : 'To-do'; }

// ---- focus timer, with sounds made on the spot (no recordings) ----
const T = { mode: 'focus', left: st.timer.focus * 60, running: false, end: 0, rounds: 0 };
let actx = null, noise = null;
function sound(kind) {
  if (noise) { try { noise.stop(); } catch {} noise = null; }
  if (kind === 'off' || !T.running) return;
  actx ||= new AudioContext(); const n = actx.sampleRate * 4, buf = actx.createBuffer(2, n, actx.sampleRate);
  for (let ch = 0; ch < 2; ch++) { const d = buf.getChannelData(ch); let last = 0; for (let i = 0; i < n; i++) { const w = Math.random() * 2 - 1; if (kind === 'brown' || kind === 'waves') { last = (last + 0.02 * w) / 1.02; d[i] = last * 3.5; } else d[i] = w * (kind === 'rain' ? (Math.random() < 0.0008 ? 1 : 0.35) : 0.5); } }
  const src = actx.createBufferSource(); src.buffer = buf; src.loop = true;
  const f = actx.createBiquadFilter(); f.type = kind === 'rain' ? 'highpass' : kind === 'wind' ? 'bandpass' : 'lowpass'; f.frequency.value = kind === 'rain' ? 900 : kind === 'wind' ? 500 : 1200; f.Q.value = kind === 'wind' ? 0.7 : 0.5;
  const g = actx.createGain(); g.gain.value = st.timer.vol * (kind === 'rain' ? 0.35 : 0.6);
  if (kind === 'wind' || kind === 'waves') { const lfo = actx.createOscillator(), depth = actx.createGain(); lfo.frequency.value = kind === 'waves' ? 0.09 : 0.18; depth.gain.value = g.gain.value * 0.8; lfo.connect(depth).connect(g.gain); lfo.start(); if (kind === 'wind') { const fl = actx.createOscillator(), fd = actx.createGain(); fl.frequency.value = 0.07; fd.gain.value = 250; fl.connect(fd).connect(f.frequency); fl.start(); } }
  src.connect(f).connect(g).connect(actx.destination); src.start(); noise = src; noise.gain = g;
}
function chime() { actx ||= new AudioContext(); const t = actx.currentTime; for (const [f, d] of [[880, 0], [1320, 0.18]]) { const o = actx.createOscillator(), g = actx.createGain(); o.frequency.value = f; g.gain.setValueAtTime(0.0001, t + d); g.gain.exponentialRampToValueAtTime(0.25, t + d + 0.02); g.gain.exponentialRampToValueAtTime(0.0001, t + d + 1.2); o.connect(g).connect(actx.destination); o.start(t + d); o.stop(t + d + 1.3); } }
const mins = m => ({ focus: st.timer.focus, short: st.timer.short, long: st.timer.long })[m];
const mmss = s => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`;
function timerTick() {
  if (!T.running) return; T.left = Math.max(0, (T.end - Date.now()) / 1000);
  if (T.left <= 0) { T.running = false; chime(); if (T.mode === 'focus') { T.rounds++; T.mode = T.rounds % 4 ? 'short' : 'long'; } else T.mode = 'focus'; T.left = mins(T.mode) * 60; sound('off'); }
  timer.rebuild(); drawTimerButton();
}
setInterval(timerTick, 500);
function drawTimerButton() { bTimer.querySelector('.n').textContent = T.running ? mmss(T.left) : 'Focus'; bTimer.classList.toggle('live', T.running); }
const timer = panel(bTimer, 'Focus timer', p => {
  const seg = el('div', 'seg', ...[['focus', 'Focus'], ['short', 'Short break'], ['long', 'Long break']].map(([m, t]) => { const b = B('', t); b.setAttribute('aria-pressed', T.mode === m); b.onclick = () => { T.mode = m; T.running = false; T.left = mins(m) * 60; sound('off'); timer.rebuild(); drawTimerButton(); }; return b; }));
  const total = mins(T.mode) * 60, bar = el('div', 'ring2', el('span')); bar.firstChild.style.width = `${(1 - T.left / total) * 100}%`;
  const go = B('go', T.running ? 'Pause' : T.left < total ? 'Resume' : 'Start'), reset = B('', 'Reset');
  go.onclick = () => { if (T.running) { T.running = false; T.left = Math.max(0, (T.end - Date.now()) / 1000); } else { T.running = true; T.end = Date.now() + T.left * 1000; } sound(st.timer.sound); timer.rebuild(); drawTimerButton(); };
  reset.onclick = () => { T.running = false; T.left = mins(T.mode) * 60; sound('off'); timer.rebuild(); drawTimerButton(); };
  const snd = el('select'); for (const [v, t] of [['off', 'No sound'], ['rain', 'Rain'], ['wind', 'Wind'], ['waves', 'Waves'], ['brown', 'Soft noise']]) { const o = el('option', '', t); o.value = v; o.selected = st.timer.sound === v; snd.append(o); } snd.onchange = () => { st.timer.sound = snd.value; save(); sound(snd.value); };
  const vol = el('input'); vol.type = 'range'; vol.min = 0; vol.max = 1; vol.step = 0.05; vol.value = st.timer.vol; vol.oninput = () => { st.timer.vol = +vol.value; save(); if (noise?.gain) noise.gain.gain.value = st.timer.vol * 0.6; };
  const num = (k, label) => { const i = el('input'); i.type = 'number'; i.min = 1; i.max = 180; i.value = st.timer[k]; i.onchange = () => { st.timer[k] = Math.min(180, Math.max(1, +i.value || DEF.timer[k])); save(); if (!T.running && T.mode === k) { T.left = st.timer[k] * 60; timer.rebuild(); } }; return el('label', 'field', label, i); };
  p.replaceChildren(el('header', '', el('b', '', 'Focus timer')), el('div', 'body', seg, el('div', 'big', mmss(T.left)), bar, el('div', 'tctl', go, reset), el('label', 'field', 'Sound', snd), el('label', 'field', 'Volume', vol), num('focus', 'Focus, minutes'), num('short', 'Short break, minutes'), num('long', 'Long break, minutes')));
});

// ---- countdowns ----
const until = d => Math.round((new Date(d + 'T00:00') - new Date(day() + 'T00:00')) / 864e5);
const say = n => n === 0 ? 'Today' : n === 1 ? 'Tomorrow' : n > 0 ? `${n} days` : n === -1 ? 'Yesterday' : `${-n} days ago`;
const counts = panel(bCount, 'Countdowns', p => {
  const rows = st.counts.length ? [...st.counts].sort((a, b) => a.date.localeCompare(b.date)).map(c => { const pin = B('', svg(I.map_pin, 15)); pin.title = c.pin ? 'Stop showing on the page' : 'Show on the page'; pin.setAttribute('aria-pressed', !!c.pin); pin.onclick = () => { c.pin = !c.pin; save(); counts.rebuild(); weather(); drawPins(); }; const rm = B('', svg(I.x, 14)); rm.title = 'Delete'; rm.onclick = () => { st.counts = st.counts.filter(x => x !== c); save(); counts.rebuild(); drawPins(); weather(); }; return el('div', 'cd', el('span', 'nm', c.name, el('small', '', new Date(c.date + 'T12:00').toLocaleDateString([], { day: 'numeric', month: 'long', year: 'numeric' }))), el('span', 'd', say(until(c.date))), el('span', '', pin, rm)); }) : [el('div', 'muted', 'Count down to a trip, an exam or a birthday.')];
  const name = el('input'); name.type = 'text'; name.placeholder = 'What is coming up?'; name.maxLength = 60; const date = el('input'); date.type = 'date'; date.value = day(new Date(Date.now() + 7 * 864e5)); const add = B('', 'Add');
  const f = el('form', 'cdform', name, date, add); f.onsubmit = e => { e.preventDefault(); if (!name.value.trim() || !date.value) return; st.counts.push({ id: uid(), name: name.value.trim(), date: date.value, pin: true }); save(); counts.rebuild(); drawPins(); weather(); };
  p.replaceChildren(el('header', '', el('b', '', 'Countdowns')), el('div', 'body', ...rows, f));
});
function drawPins() { const l = st.show.counts ? st.counts.filter(c => c.pin) : []; const key = l.map(c => c.id + until(c.date)).join(); if (pins.dataset.k === key) return; pins.dataset.k = key; pins.replaceChildren(...l.map(c => { const n = until(c.date); return el('div', '', el('b', '', n === 0 ? 'Today' : n > 0 ? `${n}d` : `${-n}d ago`), ` ${c.name}`); })); }

// ---- settings for this page ----
const hset = el('div'); hset.id = 'hset'; hset.hidden = true; H.append(hset);
let sec = 'general';
function closeSettings() { hset.hidden = true; }
gear.onclick = () => { closePanels(); hset.hidden = false; drawSettings(); play(hset.firstChild, [{ opacity: 0, transform: 'scale(.96)' }, { opacity: 1, transform: 'none' }], { duration: 280 }); };
hset.onpointerdown = e => { if (e.target === hset) closeSettings(); };
const sw = (on, label, note, set) => { const i = el('input', 'sw'); i.type = 'checkbox'; i.checked = on; i.setAttribute('role', 'switch'); i.onchange = () => set(i.checked); const t = el('span', '', label); if (note) t.append(el('small', '', note)); return el('label', 'field', t, i); };
function drawSettings() {
  const nav = el('nav', 'snav', el('b', '', 'Home'), ...[['general', 'General'], ['look', 'Appearance'], ['photos', 'Photos'], ['weather', 'Weather']].map(([k, t]) => { const b = B('', t); b.setAttribute('aria-pressed', sec === k); b.onclick = () => { sec = k; drawSettings(); }; return b; }));
  const pane = el('div', 'spane'); const x = B('xclose', svg(I.x, 15)); x.setAttribute('aria-label', 'Close'); x.onclick = closeSettings;
  const show = (k, label, note) => sw(st.show[k], label, note, v => { st.show[k] = v; save(); draw(); });
  if (sec === 'general') {
    const n = el('input'); n.type = 'text'; n.value = st.name; n.maxLength = 40; n.onchange = () => { st.name = n.value.trim(); save(); draw(); };
    pane.append(el('h3', '', 'General'), el('label', 'field', el('span', '', 'Your name', el('small', '', 'Used in the greeting.')), n), sw(st.h24, '24-hour clock', '', v => { st.h24 = v; save(); tick(); }), show('seconds', 'Show seconds'), show('greet', 'Greeting'));
  } else if (sec === 'look') {
    pane.append(el('h3', '', 'Appearance'), el('p', '', 'Choose what Home shows. The clock and settings are always there.'), show('focus', 'Today’s main focus'), show('quote', 'Daily quote'), show('todo', 'To-do lists'), show('timer', 'Focus timer'), show('counts', 'Countdowns'), show('weather', 'Weather'), show('search', 'Search box'), show('sites', 'Most visited sites'));
  } else if (sec === 'photos') {
    const next = B('sbtn', 'Show another photo'); next.onclick = () => { st.photo = null; st.own = ''; save(); send('home', 'ownclear'); send('home', 'next'); };
    const own = el('input'); own.type = 'file'; own.accept = 'image/jpeg,image/png,image/webp'; own.hidden = true; const pick = B('sbtn', 'Use my own photo'); pick.onclick = () => own.click();
    own.onchange = () => { const f = own.files[0]; if (!f || f.size > 25e6) return; const r = new FileReader(); r.onload = () => send('home', 'own:' + String(r.result).split(',')[1]); r.readAsDataURL(f); };
    const key = el('input'); key.type = 'text'; key.placeholder = hasKey ? 'Key saved. Paste a new one to replace it' : 'Paste your Unsplash Access Key'; key.spellcheck = false; key.autocomplete = 'off';
    const saveKey = B('sbtn main', 'Save key'); saveKey.onclick = () => { if (key.value.trim().length < 20) return; send('home', 'key:' + key.value.trim()); key.value = ''; hasKey = true; st.photo = null; save(); drawSettings(); };
    const getKey = B('sbtn', 'Get a free key'); getKey.onclick = () => send('newtab', 'https://unsplash.com/oauth/applications');
    pane.append(el('h3', '', 'Photos'), el('p', '', st.own ? 'Showing your own photo.' : hasKey ? 'A new landscape photo from Unsplash every day, credited in the bottom left.' : 'Today’s photo comes from Wikimedia Commons. Add a free Unsplash key for scenic photos like Momentum’s.'),
      el('div', 'field', el('span', '', 'Photo'), el('span', '', next, ' ', pick, own)), el('div', 'field', el('span', '', 'Unsplash key', el('small', '', 'Kept on this PC only.')), el('span', '', key)), el('div', 'field', el('span', ''), el('span', '', getKey, ' ', saveKey)));
  } else {
    const city = el('input'); city.type = 'text'; city.placeholder = 'For example, Hyderabad'; city.value = st.wx.city; city.onchange = () => { st.wx.city = city.value.trim(); st.wx.mode = st.wx.city ? 'city' : 'here'; st.wx.last = null; save(); weather(true); drawSettings(); };
    const unit = el('div', 'seg', ...[['c', '°C'], ['f', '°F']].map(([u, t]) => { const b = B('', t); b.setAttribute('aria-pressed', st.wx.unit === u); b.onclick = () => { st.wx.unit = u; st.wx.last = null; save(); weather(true); drawSettings(); }; return b; }));
    pane.append(el('h3', '', 'Weather'), el('p', '', 'From Open-Meteo. With no city set, Flanker asks Windows where this PC is; turn on Location in Windows settings if the weather does not appear.'),
      sw(st.wx.mode === 'here', 'Use my location', '', v => { st.wx.mode = v ? 'here' : 'city'; if (v) { st.wx.city = ''; } st.wx.last = null; save(); weather(true); drawSettings(); }), el('label', 'field', el('span', '', 'City'), city), el('div', 'field', el('span', '', 'Units'), unit));
  }
  hset.replaceChildren(el('div', 'sheet', nav, pane, x));
}
let hasKey = false;

// ---- draw everything ----
function draw() {
  const named = !!st.name;
  askname.hidden = named; greet.hidden = !named || !st.show.greet; search.hidden = !st.show.search; tl.hidden = !st.show.todo;
  bTodo.hidden = !st.show.todo; bTimer.hidden = !st.show.timer; bCount.hidden = !st.show.counts; br.hidden = !(st.show.search || st.show.timer || st.show.counts);
  sites.hidden = !st.show.sites; drawFocus(); drawQuote(); drawTodoButton(); weather(); drawPins(); tick(); photo();
  for (const [p] of panels) if (!p.hidden) p.rebuild();
}
chrome.webview.addEventListener('message', ({ data: m }) => {
  if (m.photo) { if (!m.photo.error) { st.photo = { ...m.photo, day: day() }; save(); if (!st.own) { showPhoto(st.photo.src); drawCredit(); } } }
  if (m.own) { st.own = m.own; save(); showPhoto(st.own); drawCredit(); if (!hset.hidden) drawSettings(); }
  if (m.weather) { st.wx.last = { ...m.weather, at: Date.now() }; save(); drawWx(st.wx.last); wxp.rebuild(); }
  if ('hasKey' in m) { hasKey = m.hasKey; if (!hset.hidden) drawSettings(); }
});
// redraw whenever the page comes into view (a new tab)
new MutationObserver(() => { if (!H.hidden) { draw(); if (!st.name) setTimeout(() => nameIn.focus(), 50); } else { closePanels(); closeSettings(); } }).observe(H, { attributes: true, attributeFilter: ['hidden'] });
send('home', 'hasKey'); draw();
})();
