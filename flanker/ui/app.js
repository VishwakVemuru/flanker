'use strict';
// Flanker's own interface: top bar, sidebar and start page. Titles, addresses and icons come from websites,
// so they are only ever inserted as text or image data, never as HTML.
const $ = id => document.getElementById(id), root = document.documentElement, I = window.ICONS;
const send = (c, v = '') => chrome.webview.postMessage(c + '|' + v);
const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
const svg = (d, s) => { const n = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), p = document.createElementNS(n.namespaceURI, 'path'); for (const [k, v] of [['width', s], ['height', s], ['viewBox', '0 0 256 256'], ['aria-hidden', 'true']]) n.setAttribute(k, v); p.setAttribute('d', d); p.setAttribute('fill', 'currentColor'); n.append(p); return n; };
const el = (tag, cls, ...kids) => { const n = document.createElement(tag); if (cls) n.className = cls; n.append(...kids); return n; };
const play = (n, frames, o) => n && !still ? n.animate(frames, { duration: 420, easing: 'cubic-bezier(.3,1.45,.5,1)', ...o }) : null;
const nice = u => { if (u === 'flanker://settings') return 'Settings'; if (u === 'flanker://notes') return 'Notes'; if (u === 'flanker://archive') return 'Archive'; if (u === 'flanker://history') return 'History'; if (u === 'flanker://bookmarks') return 'Bookmarks'; try { const x = new URL(u); return /^https?:$/.test(x.protocol) ? x.hostname.replace(/^www\./, '') : u; } catch { return u; } };

let S = { tabs: [], active: 0 }, icons = {}, rows = new Map(), closing = new Set();
for (const [id, d, s] of [['pin', I.side, 20], ['back', I.back, 20], ['fwd', I.fwd, 20], ['reload', I.reload, 20], ['min', I.min, 16], ['max', I.max, 14], ['quit', I.x, 16]]) $(id).append(svg(d, s));

// ---- top bar ----
const nudge = (id, d) => play($(id).firstChild, [{ transform: 'none' }, { transform: `translateX(${d}px)`, offset: .35 }, { transform: 'none' }]);
$('back').onclick = () => { nudge('back', -6); send('back'); };
$('fwd').onclick = () => { nudge('fwd', 6); send('fwd'); };
$('reload').onclick = () => { play($('reload').firstChild, [{ transform: 'none' }, { transform: 'rotate(360deg)' }], { duration: 620 }); send('reload'); };
$('splitx').onclick = () => send('unsplit');
$('shield').onclick = () => { const p = $('shieldp'); if (p.hidden) openShield(); else closeShield(); };
for (const id of ['min', 'max', 'quit']) $(id).onclick = () => send(id);
const url = $('url'), here = () => S.tabs.find(t => t.id === S.active);
url.onfocus = () => { url.value = here()?.url ?? ''; url.select(); };
url.onblur = () => { url.value = nice(here()?.url ?? ''); };
url.onkeydown = e => { if (e.key === 'Escape') url.blur(); };
$('form').onsubmit = e => { e.preventDefault(); const v = url.value.trim(); if (v) { send('go', v); url.blur(); } };
$('search').onsubmit = e => { e.preventDefault(); const i = $('search').querySelector('input'), v = i.value.trim(); if (v) { send('go', v); i.value = ''; } };

// ---- tabs ----
const list = $('list'), ind = $('ind'), ghost = $('ghost');
const fresh = el('button', 'row new', el('span', 'icon', svg(I.plus, 18)), el('span', 'name', 'New tab')); fresh.title = 'New tab (Ctrl+T)';
fresh.onclick = () => { play(fresh.querySelector('svg'), [{ transform: 'none' }, { transform: 'rotate(90deg)' }]); send('new'); };
list.append(fresh);
function row(t) {
  const n = el('div', 'row'), main = n; n.tabIndex = 0; n.setAttribute('role', 'button');
  const icon = el('span', 'icon'), name = el('span', 'name'), moon = el('span', 'moon', svg(I.moon, 14)), sound = el('span', 'sound', svg(I.sound, 15)), x = el('button', 'x', svg(I.x, 13)); x.title = 'Close tab (Ctrl+W)'; x.setAttribute('aria-label', 'Close tab');
  main.onclick = () => send('show', t.id); n.onkeydown = e => { if (e.target === n && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); send('show', t.id); } };
  n.onauxclick = e => { if (e.button === 1) shut(t.id); };
  n.oncontextmenu = e => { e.preventDefault(); tabMenu(t.id, e.clientX, e.clientY); };
  x.onclick = e => { e.stopPropagation(); shut(t.id); };
  n.append(icon, name, moon, sound, x); n.parts = { icon, name, sound }; n.icon = null; return n;
}
function shut(id) { // fold away, then really close
  const n = rows.get(id); if (!n || closing.has(id)) return; closing.add(id);
  const a = play(n, [{ height: '38px', opacity: 1, transform: 'none', marginBottom: '0px' }, { height: '38px', opacity: 0, transform: 'translateX(-26px)', marginBottom: '0px', offset: .45 }, { height: '0px', opacity: 0, transform: 'translateX(-26px)', marginBottom: '-2px' }], { duration: 260, easing: 'ease-in-out', fill: 'forwards' });
  a ? a.onfinish = () => send('close', id) : send('close', id);
}
function paintIcon(id) { const n = rows.get(id); if (!n) return; const u = S.tabs.find(t => t.id === id)?.url; if (/^flanker:\/\/(history|bookmarks|settings|notes|archive)$/.test(u)) { const k = u.endsWith('history') ? 'clock' : u.endsWith('settings') ? 'gear_six' : u.endsWith('notes') ? 'note' : u.endsWith('archive') ? 'archive' : 'star'; if (n.icon !== k) { n.icon = k; n.parts.icon.replaceChildren(svg(I[k], 18)); } return; } const d = icons[id] || ''; if (n.icon === d) return; n.icon = d; if (d) { const i = new Image(); i.alt = ''; i.src = d; n.parts.icon.replaceChildren(i); } else n.parts.icon.replaceChildren(svg(I.globe, 18)); }
let top0 = null;
function highlight() { // stretches towards the new tab, then its tail catches up
  const on = rows.get(S.active); if (!on) { ind.style.opacity = 0; top0 = null; return; }
  const b = on.offsetTop, a = top0; ind.style.opacity = 1; ind.style.top = b + 'px'; top0 = b; if (a === null || a === b) return;
  play(ind, [{ top: a + 'px', height: '38px' }, { top: Math.min(a, b) + 'px', height: Math.abs(a - b) + 38 + 'px', offset: .4 }, { top: b + 'px', height: '38px' }], { duration: 340, easing: 'ease-out' });
}
list.onpointerover = e => { const r = e.target.closest('.row'); if (!r) { ghost.style.opacity = 0; return; } if (ghost.style.opacity !== '1') { ghost.style.transition = 'opacity .18s'; ghost.style.top = r.offsetTop + 'px'; ghost.offsetTop; ghost.style.transition = ''; } ghost.style.top = r.offsetTop + 'px'; ghost.style.opacity = 1; };
list.onpointerleave = () => { ghost.style.opacity = 0; };

function render(s) {
  const before = here(); S = s; const t = here();
  // only the tabs of the Space you are in
  const vis = s.tabs.filter(x => (x.space || '') === (s.space || '')), ids = new Set(vis.map(t => t.id)); drawSpaces(s);
  for (const [id, n] of rows) if (!ids.has(id)) { n.remove(); rows.delete(id); closing.delete(id); delete icons[id]; }
  let prev = ind;
  for (const x of vis) {
    let n = rows.get(x.id), made = !n; if (made) { n = row(x); rows.set(x.id, n); }
    if (prev.nextSibling !== n) prev.after(n); prev = n;
    const name = x.title || (x.url ? nice(x.url) : 'New tab'); if (n.parts.name.textContent !== name) n.parts.name.textContent = name;
    const asleep = !!x.sleep && x.id !== s.active; n.classList.toggle('asleep', asleep);
    n.title = name + (asleep ? ' (asleep: opens when you click it)' : x.why ? ` (kept awake: ${x.why.toLowerCase()})` : '') + (x.muted ? ' (muted)' : ''); n.setAttribute('aria-current', x.id === s.active); n.classList.toggle('busy', x.loading); n.parts.sound.hidden = !(x.audio || x.muted); n.parts.sound.style.opacity = x.muted ? .4 : ''; paintIcon(x.id);
    if (made && rows.size > 1) play(n, [{ opacity: 0, transform: 'translateY(-10px)' }, { opacity: 1, transform: 'none' }], { duration: 220, easing: 'ease-out' });
  }
  for (const [id, n] of rows) n.classList.toggle('paired', !!s.split?.includes(id));
  $('splitx').hidden = !s.split; if (s.split && !$('splitx').firstChild) $('splitx').append(svg(I.split, 16), el('span', '', 'Split'), svg(I.x, 12));
  highlight();
  $('start').hidden = !!t?.url; inner(t); prefsShown(t); notesShown(t); archShown(t);
  const web = /^(https?|file):/.test(t?.url ?? ''); star.hidden = !/^https?:|^file:/.test(t?.url ?? ''); star.setAttribute('aria-pressed', !!s.starred); if (star.firstChild !== starIcon) star.replaceChildren(starIcon); if (!pouring) starIcon.liquid.setAttribute('d', 'M0 256V' + (s.starred ? 0 : 256) + 'H256V256z'); star.title = s.starred ? 'Remove bookmark (Ctrl+D)' : 'Bookmark this page (Ctrl+D)'; star.setAttribute('aria-label', star.title); $('reload').disabled = !web; const have = s.store && exts.some(x => x.id === s.store); $('addext').hidden = !s.store; $('addext').textContent = have ? 'Added' : 'Add to Flanker'; $('addext').disabled = !!have; $('back').disabled = !s.back; $('fwd').disabled = !s.fwd; $('reload').disabled = !t?.url;
  if (document.activeElement !== url || before?.id !== t?.id) { url.value = nice(t?.url ?? ''); }
  const c = $('form').classList; c.toggle('done', c.contains('loading') && !t?.loading); c.toggle('loading', !!t?.loading);
  const sh = $('shield'); sh.hidden = !/^http/.test(t?.url ?? ''); sh.className = s.off ? 'off' : ''; sh.replaceChildren(svg(s.off ? I.shieldoff : I.shield, 18), s.off ? 'Off' : s.blocked ? String(s.blocked) : '');
  sh.title = s.off ? 'Ad blocking is off for this site. Click to turn it on.' : `${s.blocked} ads and trackers blocked. Click to turn blocking off for this site.`; sh.setAttribute('aria-label', sh.title);
  root.classList.toggle('pinned', s.pinned); $('pin').setAttribute('aria-pressed', s.pinned); $('pin').title = s.pinned ? 'Stop keeping tabs open' : 'Keep tabs open'; $('pin').setAttribute('aria-label', $('pin').title);
  if (!t?.url && before?.id !== t?.id) setTimeout(() => $('search').querySelector('input').focus(), 30);
}
// Some sites use a white icon in dark mode: put those on a dark tile.
function pale(i) { const c = document.createElement('canvas'); c.width = c.height = 16; const g = c.getContext('2d', { willReadFrequently: true }); g.drawImage(i, 0, 0, 16, 16); const p = g.getImageData(0, 0, 16, 16).data; let n = 0, light = 0; for (let k = 0; k < p.length; k += 4) if (p[k + 3] > 60) { n++; if (Math.min(p[k], p[k + 1], p[k + 2]) > 205) light++; } return n && light / n > .8; }
function sites(l) {
  $('sites').replaceChildren(...l.map(s => { const tile = el('span', 'tile'); if (s.icon) { const i = new Image(); i.alt = ''; i.onload = () => tile.classList.toggle('ink', !!pale(i)); i.src = s.icon; tile.append(i); } else tile.append(svg(I.globe, 30)); const b = el('button', '', tile, el('span', '', s.site)); b.title = s.site; b.onclick = () => send('go', s.url); return b; }));
}

// ---- sidebar that opens on hover ----
// 1. picture of the page strip  2. show it exactly where the page is  3. cut that strip out of the page  4. slide the glass over
const side = $('side'), W = 226; let open = false, timer = 0, waiting = null, loop = 0, t0 = 0;
window.timings = [];
const frame = () => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
const picture = () => new Promise(r => { waiting = r; send('peek', W); setTimeout(() => { if (waiting === r) { waiting = null; r(''); } }, 400); });
const paint = async data => { if (!data) return false; const i = $('strip'); i.src = 'data:image/jpeg;base64,' + data; try { await i.decode(); } catch { return false; } return true; };
let ready = null;
let full = false;
function enter() { clearTimeout(timer); if (open || S.pinned || full) return; t0 = performance.now(); ready = here()?.url ? picture() : null; timer = setTimeout(slide, 110); }
async function slide() {
  if (open) return; open = true; const page = ready; let ok = true;
  // no website behind (Home, Settings): no picture either, and nothing left over from the last opening
  if (!page) { finish(); send('cut', 0); }
  root.classList.toggle('onhome', !page); // over our own pages the glass can simply blur what is behind it
  if (page) { ok = await paint(await page); if (!open) return; root.classList.add('showing'); root.classList.toggle('plain', !ok); await frame(); send('cut', W); await frame(); if (!open) { finish(); return; } } else root.classList.remove('plain');
  root.classList.add('move', 'open'); timings.push(Math.round(performance.now() - t0));
  if (!still) side.querySelectorAll('.name').forEach((n, i) => i < 24 && n.animate([{ opacity: 0, transform: 'translateX(-10px)' }, { opacity: 1, transform: 'none' }], { duration: 220, delay: i * 14, easing: 'ease-out', fill: 'backwards' }));
  if (page) refresh();
}
async function refresh() { // keep what is behind the glass alive, gently
  const me = ++loop; while (open && me === loop) { await new Promise(r => setTimeout(r, 450)); if (!open || me !== loop) return; const d = await picture(); if (open && me === loop) await paint(d); }
}
const finish = () => { root.classList.remove('showing', 'move'); $('strip').removeAttribute('src'); };
function leave() { if (!$('tabmenu').hidden) return; clearTimeout(timer); timer = setTimeout(hide, open ? 240 : 0); }
function hide() { if (!open) return; open = false; loop++; root.classList.remove('open'); setTimeout(async () => { if (open) return; send('cut', 0); await frame(); await frame(); if (!open) finish(); }, still ? 0 : 250); }
side.onmouseenter = enter; side.onmouseleave = leave;
addEventListener('blur', () => { if (open) hide(); }); // a click into the website
side.addEventListener('focusin', e => { if (e.target.matches(':focus-visible')) enter(); }); side.addEventListener('focusout', leave);
$('pin').onclick = () => { clearTimeout(timer); open = false; loop++; root.classList.remove('open', 'showing', 'move'); send('pin', S.pinned ? 0 : 1); };
addEventListener('resize', () => { map(); if (open) hide(); });
function map() { // bend only along the right edge of the 248 px panel
  const w = 248, h = Math.max(1, innerHeight - 49), c = document.createElement('canvas'); c.width = w; c.height = 1; const g = c.getContext('2d'), im = g.createImageData(w, 1);
  for (let x = 0; x < w; x++) { const t = Math.max(0, 1 - (w - x) / 34); im.data.set([128 - 127 * t * t * t, 128, 128, 255], x * 4); } g.putImageData(im, 0, 0);
  const m = $('map'); m.setAttribute('href', c.toDataURL()); m.setAttribute('width', w); m.setAttribute('height', h);
}
map();

// ---- memory ----
const mem = $('mem'), memo = $('memo'); let rules = { on: true, limit: 1000 };
mem.onclick = () => { memo.hidden = !memo.hidden; $('dlp').hidden = true; };
$('napon').onchange = e => { rules.on = e.target.checked; send('sleep', JSON.stringify(rules)); };
$('limit').oninput = e => { rules.limit = +e.target.value; $('limitv').textContent = (rules.limit / 1000).toFixed(1) + ' GB'; };
$('limit').onchange = () => send('sleep', JSON.stringify(rules));
function memory(m) {
  rules = { on: m.on, limit: m.limit }; const part = Math.min(1, m.used / m.limit);
  $('fill').style.width = part * 100 + '%'; $('fill').classList.toggle('high', part > .9); $('used').textContent = `${m.used} MB of ${(m.limit / 1000).toFixed(1)} GB`;
  mem.title = `Flanker is using ${m.used} MB. Click to change when tabs sleep.`; $('napon').checked = m.on; if (document.activeElement !== $('limit')) { $('limit').value = m.limit; $('limitv').textContent = (m.limit / 1000).toFixed(1) + ' GB'; }
}
// ---- downloads ----
const dlb = $('dlb'), dlp = $('dlp'), dll = $('dll'); let dls = [], dlrows = new Map(), dlseen = new Set();
dlb.querySelector('.ring').prepend(Object.assign(svg(I.dl, 16), { classList: 'glyph' }));
dlb.onclick = () => { dlp.hidden = !dlp.hidden; memo.hidden = true; };
$('dlclear').onclick = () => send('dl', 'clear');
side.addEventListener('mouseleave', () => { dlp.hidden = true; });
const size = b => b >= 1e9 ? (b / 1073741824).toFixed(2) + ' GB' : b >= 1e6 ? (b / 1048576).toFixed(1) + ' MB' : b >= 1e3 ? Math.round(b / 1024) + ' KB' : b + ' B';
const left = s => s < 60 ? Math.max(1, Math.round(s)) + ' s left' : s < 3600 ? Math.round(s / 60) + ' min left' : (s / 3600).toFixed(1) + ' h left';
const kinds = [[/\.pdf$/i, 'pdf'], [/\.(png|jpe?g|gif|webp|avif|bmp|svg|ico|heic|tiff?)$/i, 'image'], [/\.(mp4|mkv|webm|mov|avi|m4v|wmv)$/i, 'video'], [/\.(mp3|m4a|wav|flac|ogg|opus|aac)$/i, 'audio'], [/\.(zip|7z|rar|tar|gz|bz2|xz|tgz)$/i, 'zip'], [/\.(docx?|odt|rtf)$/i, 'doc'], [/\.(xlsx?|ods|csv)$/i, 'sheet'], [/\.(js|ts|py|rs|c|cpp|h|java|go|rb|php|css|html?|json|xml|ya?ml|toml|sh|ps1|bat|sql|md)$/i, 'code'], [/\.(txt|log|ini|cfg)$/i, 'text']];
const kind = n => (kinds.find(([r]) => r.test(n)) || [0, 'file'])[1];
function act(icon, label, a, id) { const b = el('button', '', svg(I[icon], 15)); b.title = label; b.setAttribute('aria-label', label); b.onclick = e => { e.stopPropagation(); send('dl', a + ':' + id); }; return b; }
function dlrow(d) {
  let n = dlrows.get(d.id);
  if (!n) { n = el('div', 'dl'); n.parts = { kind: el('span', 'kind'), nm: el('span', 'nm'), acts: el('span', 'acts'), sub: el('span', 'sub'), track: el('span', 'track', el('span')) }; n.append(n.parts.kind, n.parts.nm, n.parts.acts, n.parts.track, n.parts.sub); n.onclick = () => { if (n.state === 'done') send('dl', 'open:' + n.did); }; dlrows.set(d.id, n); }
  n.did = d.id; n.state = d.state; n.className = 'dl ' + d.state + (d.gone ? ' gone' : '') + (d.state === 'going' && d.conns > 1 ? ' fast' : '');
  const k = kind(d.name); if (n.k !== k) { n.k = k; n.parts.kind.replaceChildren(svg(I[k], 20)); }
  n.parts.nm.textContent = d.name || 'Starting…'; n.title = d.name + (d.state === 'going' && d.speed ? `\n${size(d.speed)}/s` + (d.conns > 1 ? ` over ${d.conns} connections at once` : '') : '');
  const pct = d.total ? d.got / d.total * 100 : 0, going = d.state === 'going' || d.state === 'paused' || d.state === 'starting';
  n.parts.track.hidden = !going; n.parts.track.firstChild.style.width = pct + '%';
  n.parts.sub.textContent = d.state === 'starting' ? 'Asking the server…'
    : d.state === 'going' ? [d.total ? `${size(d.got)} of ${size(d.total)}` : size(d.got), d.speed && d.total ? left((d.total - d.got) / d.speed) : ''].filter(Boolean).join(', ')
    : d.state === 'paused' ? `Paused, ${size(d.got)}${d.total ? ' of ' + size(d.total) : ''}`
    : d.state === 'failed' ? (d.error || 'Failed') : d.state === 'cancelled' ? 'Cancelled'
    : d.gone ? 'Moved or deleted' : size(d.total || d.got);
  const a = d.state === 'going' ? [act('pause', 'Pause', 'pause', d.id), act('x', 'Cancel', 'cancel', d.id)]
    : d.state === 'paused' || d.state === 'failed' ? [act(d.state === 'failed' ? 'reload' : 'play', d.state === 'failed' ? 'Try again' : 'Resume', 'resume', d.id), act('x', 'Cancel', 'cancel', d.id)]
    : d.state === 'done' && !d.gone ? [act('folder', 'Show in folder', 'show', d.id)] : d.state === 'starting' ? [] : [act('x', 'Remove from list', 'remove', d.id)];
  n.parts.acts.replaceChildren(...a);
  return n;
}
function downloads(l) {
  const fresh = l.filter(d => !dlseen.has(d.id) && (d.state === 'going' || d.state === 'starting')); l.forEach(d => dlseen.add(d.id));
  dls = l; const ids = new Set(l.map(d => d.id)); for (const [id, n] of dlrows) if (!ids.has(id)) { n.remove(); dlrows.delete(id); }
  const order = [...l].sort((a, b) => (b.when || 1e12) - (a.when || 1e12) || b.id - a.id);
  dll.replaceChildren(...order.map(dlrow)); if (!order.length) dll.append(el('div', 'dlempty', 'Nothing downloaded yet'));
  const going = l.filter(d => d.state === 'going' || d.state === 'starting'), got = going.reduce((s, d) => s + d.got, 0), total = going.reduce((s, d) => s + d.total, 0), speed = going.reduce((s, d) => s + d.speed, 0);
  dlb.hidden = !l.length; dlb.classList.toggle('going', going.length > 0); dlb.classList.toggle('idle', !going.length);
  $('arc').style.strokeDasharray = `${going.length ? (total ? got / total * 100 : 8) : 100} 100`;
  $('dlsum').textContent = going.length ? `${going.length > 1 ? going.length + ' downloads, ' : ''}${speed ? size(speed) + '/s' : 'starting'}` : 'Downloads';
  dlb.title = going.length ? `Downloading ${going.length}: ${$('dlsum').textContent}` : 'Downloads';
  if (fresh.length) { const g = dlb.querySelector('.glyph'); play(g, [{ transform: 'translateY(-9px)', opacity: 0 }, { transform: 'translateY(2px)', opacity: 1, offset: .6 }, { transform: 'none' }], { duration: 520 }); play(dlb, [{ background: 'var(--hover)' }, { background: 'transparent' }], { duration: 900, easing: 'ease-out' }); }
  if (l.some(d => d.state === 'done' && !d.gone && dlrows.get(d.id)?.was === 'going')) play(dlb.querySelector('.glyph'), [{ transform: 'scale(1)' }, { transform: 'scale(1.25)', offset: .4 }, { transform: 'none' }], { duration: 480 });
  for (const d of l) { const n = dlrows.get(d.id); if (n) n.was = d.state; }
}
// ---- star, History, Bookmarks, suggestions ----
const HIST = 'flanker://history', MARKS = 'flanker://bookmarks', star = $('star');
// the star fills like a glass: the liquid rises, sloshes and settles (and drains when you take the bookmark away)
const starIcon = (() => {
  const ns = 'http://www.w3.org/2000/svg', mk = (t, a) => { const n = document.createElementNS(ns, t); for (const k in a) n.setAttribute(k, a[k]); return n; };
  const s = mk('svg', { width: 18, height: 18, viewBox: '0 0 256 256', 'aria-hidden': 'true', style: 'overflow:visible' }), clip = mk('clipPath', { id: 'starfill' });
  clip.append(mk('path', { d: I.starred })); const defs = mk('defs', {}); defs.append(clip);
  const g = mk('g', { 'clip-path': 'url(#starfill)' }), liquid = mk('path', { d: 'M0 256V256H256V256z', fill: '#F5B400' }); g.append(liquid);
  s.append(defs, g, mk('path', { d: I.star, fill: 'currentColor' })); s.liquid = liquid; return s;
})();
let pouring = 0;
function pour(full) {
  const p = starIcon.liquid, top = y => 'M0 256V' + y + 'H256V256z'; cancelAnimationFrame(pouring);
  if (still) { p.setAttribute('d', top(full ? 0 : 256)); return; }
  const t0 = performance.now(), T = full ? 1500 : 450;
  if (full) play(starIcon, [{ transform: 'scale(1)' }, { transform: 'scale(1.45)', offset: .2 }, { transform: 'scale(1.4)', offset: .7 }, { transform: 'scale(1)' }], { duration: T, easing: 'ease-in-out' });
  const step = n => { const k = Math.min(1, (n - t0) / T), up = 1 - Math.pow(1 - k, 2), y = full ? 240 - 260 * up : 256 * k, amp = full ? 34 * Math.pow(1 - k, 1.3) : 12 * (1 - k);
    let d = 'M0 256'; for (let x = 0; x <= 256; x += 16) d += 'L' + x + ' ' + (y + Math.sin(x / 38 + k * 17) * amp + (x - 128) / 128 * amp * .7 * Math.cos(k * 13)).toFixed(1);
    p.setAttribute('d', d + 'L256 256z'); if (k < 1) pouring = requestAnimationFrame(step); else { pouring = 0; p.setAttribute('d', top(full ? 0 : 256)); } };
  pouring = requestAnimationFrame(step);
}
star.onclick = () => { pour(!S.starred); send('star'); };
$('tomarks').append(svg(I.star, 18), el('span', '', 'Bookmarks')); $('tohist').append(svg(I.clock, 18), el('span', '', 'History'));
$('tomarks').onclick = () => send('page', MARKS); $('tohist').onclick = () => send('page', HIST);
const ago = w => { const d = new Date(w * 1000); return d.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }); };
const dayOf = w => { const d = new Date(w * 1000), t = new Date(); t.setHours(0, 0, 0, 0); const k = new Date(d); k.setHours(0, 0, 0, 0); const n = Math.round((t - k) / 864e5); return n === 0 ? 'Today' : n === 1 ? 'Yesterday' : d.toLocaleDateString([], { weekday: 'long', day: 'numeric', month: 'long', year: d.getFullYear() === t.getFullYear() ? undefined : 'numeric' }); };
const siteIcon = site => { const s = (window.siteList || []).find(x => x.site && site.endsWith(x.site) && x.icon); return s?.icon; };
function item(x, rm) {
  const dot = el('span', 'dot'), ic = siteIcon(x.site); if (ic) { const i = new Image(); i.alt = ''; i.src = ic; dot.append(i); } else dot.textContent = (x.site || '?')[0];
  const t = el('span', 't', x.title || x.site || x.url, el('small', '', x.site)), r = el('button', 'rm', svg(I.x, 13)); r.title = rm.label; r.setAttribute('aria-label', rm.label);
  const n = el('div', 'item', dot, t, el('time', '', x.when ? ago(x.when) : ''), r); n.tabIndex = 0; n.title = x.url;
  n.onclick = e => { if (e.ctrlKey || e.button === 1) send('newtab', x.url); else send('go', x.url); }; n.onkeydown = e => { if (e.key === 'Enter') send('go', x.url); };
  r.onclick = e => { e.stopPropagation(); rm.do(); play(n, [{ opacity: 1, transform: 'none' }, { opacity: 0, transform: 'translateX(-20px)' }], { duration: 200, easing: 'ease-in', fill: 'forwards' })?.finished.then(() => n.remove()) ?? n.remove(); };
  return n;
}
let hitems = [], hq = '';
function history(h) {
  if (h.q !== hq.toLowerCase()) return; hitems = h.before ? hitems.concat(h.items) : h.items;
  const out = []; let day = '';
  for (const x of hitems) { const d = dayOf(x.when); if (d !== day) { day = d; out.push(el('div', 'day', d)); } out.push(item(x, { label: 'Remove from history', do: () => send('unhist', JSON.stringify({ url: x.url, when: x.when })) })); }
  if (!hitems.length) out.push(el('div', 'none', hq ? 'Nothing in your history matches that.' : 'Pages you visit will be listed here.'));
  $('hl').replaceChildren(...out); $('hmore').hidden = h.items.length < 150;
}
let qt = 0; $('hq').oninput = e => { clearTimeout(qt); qt = setTimeout(() => { hq = e.target.value.trim(); send('hist', JSON.stringify({ q: hq })); }, 120); };
$('hmore').onclick = () => send('hist', JSON.stringify({ q: hq, before: hitems.at(-1)?.when || 0 }));
$('clear').onclick = () => { $('clearwhat').hidden = !$('clearwhat').hidden; };
for (const b of $('clearwhat').querySelectorAll('button')) b.onclick = () => { send('clearhist', b.dataset.span); $('clearwhat').hidden = true; };
let marks = [];
function bookmarks(l) { marks = l; drawMarks(); }
function drawMarks() {
  const q = $('mq').value.trim().toLowerCase(), l = marks.filter(m => !q || (m.title + ' ' + m.url).toLowerCase().includes(q));
  $('ml').replaceChildren(...l.map(m => item({ ...m, when: 0 }, { label: 'Remove bookmark', do: () => send('unmark', m.url) })), ...(l.length ? [] : [el('div', 'none', q ? 'No bookmarks match that.' : 'Press Ctrl+D or the star in the address bar to keep a page here.')]));
}
$('mq').oninput = drawMarks;
function inner(t) { // which of our own pages to show
  const u = t?.url || ''; $('hist').hidden = u !== HIST; $('marks').hidden = u !== MARKS;
  if (u === HIST && !inner.h) { inner.h = 1; hq = ''; $('hq').value = ''; send('hist', JSON.stringify({ q: '' })); } if (u !== HIST) inner.h = 0;
  if (u === MARKS && !inner.m) { inner.m = 1; send('marks'); } if (u !== MARKS) inner.m = 0;
}
// suggestions
const sug = $('sug'); let sel = -1, sitems = [], holed = false;
// one hole in the website covers whatever of ours is open over it
const hole = () => { const r = [sug, $('ask'), $('note'), $('shieldp'), $('tabmenu')].filter(n => !n.hidden).map(n => n.getBoundingClientRect()); if (!r.length) { if (holed) send('hole', ''); holed = false; return; } const x = Math.min(...r.map(b => b.left)), y = Math.min(...r.map(b => b.top)), w = Math.max(...r.map(b => b.right)) - x, h = Math.max(...r.map(b => b.bottom)) - y; send('hole', [x, y, w, h].map(Math.round).join(',')); holed = true; };
const looksLikeAddress = v => /^(https?:\/\/|file:\/\/\/|[a-z]:[\\/]|localhost)/i.test(v) || (!/\s/.test(v) && /^[^/?#]+\.[a-z]{2,}([/:?#]|$)/i.test(v));
function suggestions(s) {
  if (s.q !== url.value || document.activeElement !== url) return;
  const v = url.value.trim(); if (!v) { closeSug(); return; }
  const first = { url: v, title: looksLikeAddress(v) ? v : `${v}`, kind: looksLikeAddress(v) ? 'globe' : 'search', typed: true, site: looksLikeAddress(v) ? '' : 'Google search' };
  sitems = [first, ...s.items.filter(x => x.url !== v)].slice(0, 7); sel = -1;
  const f = $('form').getBoundingClientRect(); sug.style.left = f.left + 'px'; sug.style.width = f.width + 'px';
  sug.replaceChildren(...sitems.map((x, i) => { const n = el('div', 'sg', svg(I[x.kind] || I.globe, 16), el('span', 't', x.title || x.url, el('small', '', x.typed ? x.site : x.site))); n.setAttribute('role', 'option'); n.onpointerdown = e => { e.preventDefault(); pick(i); }; return n; }));
  sug.hidden = false; hole();
}
function closeSug() { if (!sug.hidden) { sug.hidden = true; hole(); } sel = -1; }
function pick(i) { const x = sitems[i]; if (!x) return; closeSug(); send('go', x.url); url.blur(); }
function mark(i) { sel = i; [...sug.children].forEach((n, k) => n.setAttribute('aria-selected', k === i)); if (i >= 0 && !sitems[i].typed) url.value = sitems[i].url; else if (i < 0 || sitems[i].typed) url.value = sitems[0]?.url ?? url.value; }
let st = 0; url.addEventListener('input', () => { clearTimeout(st); const v = url.value; if (!v.trim()) { closeSug(); return; } st = setTimeout(() => send('suggest', v), 40); });
url.addEventListener('keydown', e => {
  if (sug.hidden) return;
  if (e.key === 'ArrowDown') { e.preventDefault(); mark(Math.min(sel + 1, sitems.length - 1)); }
  else if (e.key === 'ArrowUp') { e.preventDefault(); mark(Math.max(sel - 1, 0)); }
  else if (e.key === 'Enter' && sel > 0) { e.preventDefault(); pick(sel); }
  else if (e.key === 'Escape') { closeSug(); }
});
url.addEventListener('blur', () => setTimeout(closeSug, 0));
addEventListener('resize', closeSug);
// ---- a site asks for something ----
let asks = [];
// 'use your camera', 'use your microphone' → 'use your camera and microphone'
const joinWhat = w => { const all = w.every(x => x.startsWith('use your ')), v = all ? w.map(x => x.slice(9)) : w, s = v.length > 1 ? v.slice(0, -1).join(', ') + ' and ' + v.at(-1) : v[0]; return all ? 'use your ' + s : s; };
$('askx').append(svg(I.x, 14));
function showAsk() {
  const box = $('ask'), mine = asks.filter(a => a.tab === S.active);
  if (!mine.length) { if (!box.hidden) { box.hidden = true; hole(); } return; }
  const site = mine[0].site, same = mine.filter(a => a.site === site), what = [...new Set(same.map(a => a.what))];
  const t = $('askt'); t.replaceChildren(el('b', '', site), ` wants to ${joinWhat(what)}`);
  const f = $('form').getBoundingClientRect(); box.style.left = Math.max(8, f.left) + 'px';
  const was = box.hidden; box.hidden = false; hole();
  if (was) play(box, [{ opacity: 0, transform: 'translateY(-8px) scale(.96)' }, { opacity: 1, transform: 'none' }], { duration: 300 });
  const answer = v => { for (const a of same) send('perm', a.id + ':' + v); asks = asks.filter(a => !same.includes(a)); showAsk(); };
  $('askyes').onclick = () => answer('allow'); $('askno').onclick = () => answer('block'); $('askx').onclick = () => answer('');
  box.onkeydown = e => { if (e.key === 'Escape') answer(''); };
}
// ---- extensions ----
let exts = [], noteTimer = 0;
$('toext').append(svg(I.puzzle, 18), el('span', '', 'Extensions'));
$('toext').onclick = () => { const p = $('extp'); p.hidden = !p.hidden; if (!p.hidden) { send('ext', 'list'); $('dlp').hidden = true; memo.hidden = true; } };
side.addEventListener('mouseleave', () => { $('extp').hidden = true; });
$('getext').onclick = () => send('newtab', 'https://chromewebstore.google.com/');
$('addext').onclick = () => { if (S.store) send('ext', 'install:' + S.store); };
function extensions(l) {
  exts = l;
  $('exts').replaceChildren(...l.filter(x => x.on).map(x => { const b = el('button', ''); b.title = x.name + (x.popup ? '' : ' (no window to open)'); b.setAttribute('aria-label', x.name); if (x.icon) { const i = new Image(); i.alt = ''; i.src = x.icon; b.append(i); } else b.append(svg(I.puzzle, 18)); b.onclick = () => { const r = b.getBoundingClientRect(); send('ext', `popup:${x.id}:${Math.round(r.right)}:${Math.round(r.bottom)}`); }; return b; }));
  $('extl').replaceChildren(...(l.length ? l.map(x => {
    const ic = x.icon ? Object.assign(new Image(), { alt: '', src: x.icon }) : svg(I.puzzle, 18), sw = el('input'); sw.type = 'checkbox'; sw.checked = x.on; sw.title = x.on ? 'Turn off' : 'Turn on'; sw.setAttribute('role', 'switch'); sw.setAttribute('aria-label', x.name + ' on');
    sw.onchange = () => send('ext', 'toggle:' + x.id); const rm = el('button', '', svg(I.trash, 14)); rm.title = 'Remove'; rm.setAttribute('aria-label', 'Remove ' + x.name); rm.onclick = () => send('ext', 'remove:' + x.id);
    return el('div', 'ex' + (x.on ? '' : ' off'), ic, el('span', 'nm', x.name), sw, rm);
  }) : [el('div', 'dlempty', 'None yet. Open the Chrome Web Store and press Add to Flanker on an extension.')]));
  if (S.store) render(S);
}
function extnote(n) {
  const box = $('note'); clearTimeout(noteTimer); box.className = '';
  box.textContent = n.state === 'getting' ? 'Adding the extension…' : n.state === 'added' ? `Added ${n.name || 'the extension'}. Its button is next to the address bar.` : `Could not add this extension. ${n.why || ''}`;
  box.classList.toggle('bad', n.state === 'failed'); const f = $('form').getBoundingClientRect(); box.style.left = f.left + 'px';
  const was = box.hidden; box.hidden = false; hole(); if (was) play(box, [{ opacity: 0, transform: 'translateY(-6px)' }, { opacity: 1, transform: 'none' }], { duration: 260 });
  if (n.state !== 'getting') noteTimer = setTimeout(() => { box.hidden = true; hole(); }, n.state === 'failed' ? 8000 : 4000);
}
// ---- Settings ----
const SETTINGS = 'flanker://settings'; let pv = null, perms = [], cleared = false;
$('toset').append(svg(I.gear_six, 18), el('span', '', 'Settings')); $('toset').onclick = () => send('page', SETTINGS);
const KINDS = { 1: 'Microphone', 2: 'Camera', 3: 'Location', 4: 'Notifications', 5: 'Motion sensors', 6: 'Clipboard', 7: 'Several downloads', 8: 'Edit files', 9: 'Autoplay', 10: 'Fonts', 11: 'Music devices', 12: 'Window management' };
const opt = (label, note, ...ctl) => el('div', 'opt', el('span', '', label, ...(note ? [el('small', '', note)] : [])), el('span', '', ...ctl));
const swc = (on, f) => { const i = el('input', 'swc'); i.type = 'checkbox'; i.checked = on; i.setAttribute('role', 'switch'); i.onchange = () => f(i.checked); return i; };
const btn = (t, f, cls = '') => { const b = el('button', 'btn2 ' + cls, t); b.type = 'button'; b.onclick = f; return b; };
const put = o => send('settings', 'set:' + JSON.stringify(o));
const since = t => { if (!t) return 'never'; const d = Math.round((Date.now() / 1000 - t) / 86400); return d <= 0 ? 'today' : d === 1 ? 'yesterday' : `${d} days ago`; };
function drawPrefs() {
  if (!pv) return; const v = pv.values;
  const theme = el('div', 'seg2', ...[['system', 'Match Windows'], ['light', 'Light'], ['dark', 'Dark']].map(([k, t]) => { const b = el('button', '', t); b.type = 'button'; b.setAttribute('aria-pressed', (v.theme || 'system') === k); b.onclick = e => spread(e, () => put({ theme: k })); return b; }));
  const eng = el('select'); for (const e of pv.engines) { const o = el('option', '', e.name); o.value = e.id; o.selected = e.id === v.search; eng.append(o); } eng.onchange = () => put({ search: eng.value });
  const L = pv.lists || {};
  const offList = pv.blockingOff.length ? el('div', 'plist', ...pv.blockingOff.map(s => el('div', 'pitem', el('span', '', s), btn('Block ads again', () => send('settings', 'unblockoff:' + s))))) : el('div', 'muted2', 'Blocking is on for every site.');
  const permList = perms.length ? el('div', 'plist', ...perms.map(p => el('div', 'pitem', el('span', '', p.origin.replace(/^https?:\/\//, '').replace(/\/$/, ''), el('small', '', `${KINDS[p.kind] || 'Permission'}: ${p.allowed ? 'allowed' : 'blocked'}`)), btn('Reset', () => send('settings', `resetperm:${p.kind}|${p.origin}`))))) : el('div', 'muted2', 'No site has asked for anything yet.');
  const what = [['history', 'History', true], ['cookies', 'Cookies and site data', false], ['cache', 'Cached pictures and files', true], ['downloads', 'Download list', false], ['passwords', 'Saved passwords', false], ['autofill', 'Form fill-in data', false]].map(([k, t, on]) => { const c = el('input'); c.type = 'checkbox'; c.value = k; c.checked = on; return el('label', '', c, t); });
  const span = el('select'); for (const [s, t] of [[3600, 'The last hour'], [86400, 'The last day'], [604800, 'The last 7 days'], [0, 'All time']]) { const o = el('option', '', t); o.value = s; span.append(o); }
  const checks = el('div', 'checks', ...what);
  // press and hold: the button fills, and letting go early cancels, so nothing is cleared by a stray click
  const clear = btn('Hold to clear', () => {}, 'main bad hold');
  holdToConfirm(clear, () => { const w = what.map(l => l.firstChild).filter(c => c.checked).map(c => c.value); if (!w.length) return; cleared = false; send('settings', 'clear:' + JSON.stringify({ what: w, span: +span.value })); clear.disabled = true; clear.textContent = 'Clearing…'; });
  $('pl').replaceChildren(
    el('div', 'sec', 'Appearance'), el('div', 'card', opt('Light or dark', 'For Flanker and for websites that offer both.', theme)),
    el('div', 'sec', 'Search'), el('div', 'card', opt('Search engine', 'Used when what you type is not an address.', eng)),
    el('div', 'sec', 'Downloads'), el('div', 'card', opt('Save files to', pv.downloadDir, btn('Change', () => send('settings', 'pickdir'))), opt('Fast downloads', 'Big files come down over several connections when the server allows it.', el('span', 'done-note', 'On'))),
    el('div', 'sec', 'Ad blocking'), el('div', 'card', opt('Block ads and trackers', 'Turning this off shows ads on every site.', swc(v.blocking !== false, x => put({ blocking: x }))),
      opt('Filter lists', L.updating ? 'Downloading new lists…' : L.error ? L.error : `Updated ${since(L.updated)}. They update by themselves every few days.`, btn(L.updating ? 'Updating…' : 'Update now', () => send('settings', 'update'))),
      el('div', 'opt', el('span', '', 'Sites where blocking is off', el('small', '', 'You turned it off with the shield next to the address.'))), offList),
    el('div', 'sec', 'Memory'), el('div', 'card', opt('Sleep unused tabs', 'After 5 minutes they pause, after 20 they leave memory. Never while playing sound, on a call or holding unsent text.', swc(rules.on, x => { rules.on = x; send('sleep', JSON.stringify(rules)); })),
      opt('Archive unused tabs', 'Tabs you have not opened for this long move to the Archive, one click from coming back.', (() => { const s = el('select'); for (const [d, t] of [[0, 'Never'], [1, 'After a day'], [3, 'After 3 days'], [7, 'After a week'], [14, 'After 2 weeks']]) { const o = el('option', '', t); o.value = d; o.selected = d === (v.archiveDays ?? 3); s.append(o); } s.onchange = () => put({ archiveDays: +s.value }); return s; })()),
      opt('Memory limit', 'Over the limit, the tabs you have not used for longest sleep first.', (() => { const s = el('select'); for (const m of [600, 800, 1000, 1500, 2000, 3000, 4000]) { const o = el('option', '', (m / 1000).toFixed(1) + ' GB'); o.value = m; o.selected = m === rules.limit; s.append(o); } s.onchange = () => { rules.limit = +s.value; send('sleep', JSON.stringify(rules)); }; return s; })())),
    el('div', 'sec', 'Clear browsing data'), el('div', 'card', checks, opt('From', '', span, ' ', clear), ...(cleared ? [el('div', 'muted2 done-note', 'Cleared.')] : [])),
    el('div', 'sec', 'Site permissions'), el('div', 'card', el('div', 'opt', el('span', '', 'Your answers to sites', el('small', '', 'Reset one to be asked again next time.'))), permList),
    el('div', 'sec', 'About'), el('div', 'card', opt(`Flanker ${upd.version || ''}`, 'Open source, GPL-3.0. Everything you do stays on this PC.', btn('Source code', () => send('newtab', 'https://github.com/VishwakVemuru/flanker'))), updateRow()));
}
let upd = {};
function updateRow() {
  if (upd.store) return opt('Updates', 'The Microsoft Store keeps Flanker up to date.', el('span', 'done-note', 'Automatic'));
  if (upd.downloading) return opt('Updates', 'Downloading the new version. Flanker restarts by itself when it is ready.', el('span', 'done-note', '…'));
  if (upd.available) { const b = btn(`Update to ${upd.latest.replace(/^v/, '')}`, () => send('update', 'install:' + JSON.stringify({ url: upd.url, size: upd.size, sha: upd.sha })), 'main'); return opt('A new version is ready', 'Your tabs come back after the restart.', b); }
  return opt('Updates', upd.error ? upd.error : upd.latest ? 'You have the newest version.' : 'Flanker looks for a new version once a day.', btn('Check now', () => send('update', 'check')));
}
function prefsShown(t) {
  const on = t?.url === SETTINGS; $('prefs').hidden = !on;
  if (on && !prefsShown.on) { send('settings', 'get'); send('settings', 'perms'); send('update', ''); } prefsShown.on = on;
}
// ---- the shield's menu: how much was blocked here, on/off for this site, and "this site is broken" ----
let brokeNote = false;
function drawShield() {
  const p = $('shieldp'), t = here(); if (p.hidden || !t) return;
  const sw = el('input', 'swc'); sw.type = 'checkbox'; sw.checked = !S.off; sw.setAttribute('role', 'switch'); sw.setAttribute('aria-label', 'Block ads on this site'); sw.onchange = () => { brokeNote = false; send('shield'); };
  const broke = el('button', 'broke', 'This site is broken'); broke.type = 'button'; broke.onclick = () => { brokeNote = true; send('broken'); };
  p.replaceChildren(el('div', 'site', nice(t.url)), el('div', 'big2' + (S.off ? ' off' : ''), el('b', '', S.off ? 'Off' : String(S.blocked || 0)), el('span', '', S.off ? 'Ads are shown on this site' : 'ads and trackers blocked on this page')),
    el('div', 'row3', el('span', '', 'Block ads on this site'), sw),
    ...(brokeNote && S.off ? [el('small', '', 'Blocking is off here and the page reloaded. Turn it back on any time with the switch above.')] : S.off ? [] : [broke, el('small', '', 'If something on this page does not work, this turns blocking off for this site only.')]));
}
function openShield() { const p = $('shieldp'), b = $('shield').getBoundingClientRect(); p.style.left = Math.max(8, b.left - 8) + 'px'; brokeNote = false; p.hidden = false; drawShield(); hole(); play(p, [{ opacity: 0, transform: 'translateY(-6px) scale(.97)' }, { opacity: 1, transform: 'none' }], { duration: 240 }); }
function closeShield() { const p = $('shieldp'); if (!p.hidden) { p.hidden = true; hole(); } }
addEventListener('pointerdown', e => { if (!e.target.closest('#shieldp, #shield')) closeShield(); }, true);
addEventListener('keydown', e => { if (e.key === 'Escape') closeShield(); });
addEventListener('blur', closeShield); // a click on the website itself
// ---- a tab's right-click menu ----
function tabMenu(id, x, y) {
  const m = $('tabmenu'), t = S.tabs.find(t => t.id === id); if (!t) return;
  const idx = S.tabs.indexOf(t), item = (icon, label, act, ok = true) => { const b = el('button', '', svg(I[icon] || I.globe, 16), label); b.type = 'button'; b.setAttribute('role', 'menuitem'); b.disabled = !ok; b.onclick = () => { closeTabMenu(); if (act === 'close') shut(id); else send('tab', act + ':' + id); }; return b; };
  m.replaceChildren(item('plus', 'New tab below', 'new'), item('reload', 'Reload', 'reload', !!t.url), item('plus', 'Duplicate', 'dup', !!t.url && !t.url.startsWith('flanker:')),
    item('split', S.split?.includes(id) ? 'In split view' : 'Open in split view', 'split', id !== S.active && /^(https?|file):/.test(t.url) && !S.split?.includes(id)),
    item('sound', t.muted ? 'Unmute site' : 'Mute site', 'mute', !t.sleep && /^https?:/.test(t.url)), item('moon', 'Put to sleep', 'sleep', id !== S.active && !t.sleep && !t.why), el('hr'),
    item('x', 'Close', 'close'), item('x', 'Close other tabs', 'others', S.tabs.length > 1), item('x', 'Close tabs below', 'below', idx < S.tabs.length - 1), el('hr'), item('reload', 'Reopen closed tab', 'reopen'));
  m.hidden = false; const w = m.offsetWidth, h = m.offsetHeight; m.style.left = Math.min(x, innerWidth - w - 8) + 'px'; m.style.top = Math.min(y, innerHeight - h - 8) + 'px';
  // it grows out of the point you clicked
  m.style.transformOrigin = `${x - parseFloat(m.style.left)}px ${y - parseFloat(m.style.top)}px`;
  hole(); play(m, [{ transform: 'scale(.12)', opacity: 0 }, { transform: 'scale(1.02)', opacity: 1, offset: .7 }, { transform: 'scale(1)', opacity: 1 }], { duration: 300, easing: 'cubic-bezier(.2,.8,.3,1)' }); m.querySelector('button:not(:disabled)')?.focus();
}
function closeTabMenu() { const m = $('tabmenu'); if (!m.hidden) { m.hidden = true; hole(); if (!side.matches(':hover')) leave(); } }
addEventListener('pointerdown', e => { if (!e.target.closest('#tabmenu')) closeTabMenu(); }, true);
addEventListener('keydown', e => { if (e.key === 'Escape') closeTabMenu(); });
addEventListener('blur', closeTabMenu);
// ---- Notes: kept in this PC's Flanker profile ----
const NOTES = 'flanker://notes', NKEY = 'flanker.notes';
let notes = []; try { notes = JSON.parse(localStorage.getItem(NKEY) || '[]'); } catch {} let nsel = notes[0]?.id || null, nsaveT = 0;
const nsave = () => localStorage.setItem(NKEY, JSON.stringify(notes));
$('tonotes').append(svg(I.note, 18), el('span', '', 'Notes')); $('tonotes').onclick = () => send('page', NOTES);
const ntitle = n => (n.text.trim().split('\n')[0] || 'New note').slice(0, 80);
function drawNotes() {
  const q = $('nq').value.trim().toLowerCase(), list = notes.filter(n => !q || n.text.toLowerCase().includes(q)).sort((a, b) => b.at - a.at);
  $('nl').replaceChildren(...list.map(n => { const r = el('div', 'nitem', el('b', '', ntitle(n)), el('small', '', new Date(n.at).toLocaleString([], { day: 'numeric', month: 'short', hour: 'numeric', minute: '2-digit' }))); r.setAttribute('aria-current', n.id === nsel); r.onclick = () => { nsel = n.id; drawNotes(); $('ntext').focus(); }; return r; }), ...(list.length ? [] : [el('div', 'none', q ? 'No note matches that.' : 'No notes yet.')]));
  const n = notes.find(n => n.id === nsel); $('ned').hidden = !n; if (n && document.activeElement !== $('ntext')) $('ntext').value = n.text;
  const del = el('button', '', 'Delete note'); del.type = 'button'; del.onclick = () => { if (!n || !confirm('Delete this note?')) return; notes = notes.filter(x => x !== n); nsel = notes[0]?.id || null; nsave(); drawNotes(); };
  $('nfoot').replaceChildren(el('span', '', n ? `${n.text.trim().split(/\s+/).filter(Boolean).length} words, saved` : ''), ...(n ? [del] : []));
}
$('nnew').onclick = () => { const n = { id: Date.now().toString(36), text: '', at: Date.now() }; notes.unshift(n); nsel = n.id; nsave(); drawNotes(); $('ntext').value = ''; $('ntext').focus(); };
$('ntext').oninput = () => { const n = notes.find(n => n.id === nsel); if (!n) return; n.text = $('ntext').value; n.at = Date.now(); clearTimeout(nsaveT); nsaveT = setTimeout(() => { nsave(); drawNotes(); }, 250); };
$('nq').oninput = drawNotes;
function notesShown(t) { const on = t?.url === NOTES; $('notes').hidden = !on; if (on && !notesShown.on) { if (!notes.length) $('nnew').click(); else drawNotes(); } notesShown.on = on; }
// ---- Archive ----
const ARCH = 'flanker://archive'; let arch = { items: [], days: 3 };
$('toarch').append(svg(I.archive, 18), el('span', '', 'Archive')); $('toarch').onclick = () => send('page', ARCH);
function drawArchive() {
  const q = $('aq').value.trim().toLowerCase(), out = []; let day = '';
  $('anote').textContent = arch.days ? `Tabs you have not opened for ${arch.days === 1 ? 'a day' : arch.days === 7 ? 'a week' : arch.days === 14 ? '2 weeks' : arch.days + ' days'} move here. Change this in Settings, under Memory.` : 'Archiving is off. Turn it on in Settings, under Memory.';
  arch.items.forEach((x, i) => {
    if (q && !(x.title + ' ' + x.url).toLowerCase().includes(q)) return;
    const d = dayOf(x.when); if (d !== day) { day = d; out.push(el('div', 'day', d)); }
    const n = item({ ...x, site: nice(x.url) }, { label: 'Remove from the archive', do: () => send('archive', 'remove:' + i) }); n.onclick = () => send('archive', 'open:' + i); out.push(n);
  });
  $('al').replaceChildren(...out, ...(out.length ? [] : [el('div', 'none', q ? 'Nothing in the archive matches that.' : 'Nothing archived yet.')]));
}
$('aq').oninput = drawArchive; $('aclear').onclick = () => { if (confirm('Clear the whole archive?')) send('archive', 'clear'); };
function archShown(t) { const on = t?.url === ARCH; $('arch').hidden = !on; if (on && !archShown.on) send('archive', 'list'); archShown.on = on; }
// ---- Spaces: each with its own tabs and sign-ins ----
function drawSpaces(s) {
  const box = $('spaces'), list = s.spaces || [], key = JSON.stringify([list, s.space]); if (box.dataset.k === key) return; box.dataset.k = key;
  box.replaceChildren(...list.map(sp => {
    const b = el('button', 'sp', el('i'), el('span', '', sp.name)); b.style.setProperty('--c', sp.color); b.setAttribute('role', 'tab'); b.setAttribute('aria-selected', (sp.id || '') === (s.space || '')); b.title = sp.name + ' (own sign-ins)';
    b.onclick = () => send('space', 'switch:' + sp.id);
    b.oncontextmenu = e => { e.preventDefault(); const n = prompt(`Rename "${sp.name}" (leave empty to keep it)` + (sp.id ? ', or type DELETE to delete it and close its tabs' : ''), sp.name); if (n === null) return; if (n === 'DELETE' && sp.id) send('space', 'delete:' + sp.id); else if (n.trim()) send('space', `rename:${sp.id}:${n.trim()}`); };
    return b;
  }), (() => { const a = el('button', 'spadd', svg(I.plus, 14)); a.title = 'New Space, with its own sign-ins'; a.setAttribute('aria-label', a.title); a.onclick = () => { const n = prompt('Name the new Space (for example Work or School)'); if (n?.trim()) send('space', 'new:' + n.trim()); }; return a; })());
}
// ---- small motions ----
// the new look spreads out in a circle from the button you pressed
function spread(e, change) {
  if (still || !document.startViewTransition) { change(); return; }
  const x = e.clientX, y = e.clientY, r = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
  const vt = document.startViewTransition(() => new Promise(res => { change(); setTimeout(res, 260); }));
  vt.ready.then(() => document.documentElement.animate({ clipPath: [`circle(0px at ${x}px ${y}px)`, `circle(${r}px at ${x}px ${y}px)`] }, { duration: 560, easing: 'cubic-bezier(.4,0,.2,1)', pseudoElement: '::view-transition-new(root)' })).catch(() => {});
}
function holdToConfirm(b, done) {
  let t = 0, a = null;
  const go = e => { if (b.disabled || e.button > 0) return; b.style.setProperty('--fill', '0%'); a = still ? null : b.animate([{ '--fill': '0%' }, { '--fill': '100%' }], { duration: 900, easing: 'linear', fill: 'forwards' }); t = setTimeout(() => { a?.cancel(); b.style.setProperty('--fill', '100%'); done(); }, 900); };
  const stop = () => { clearTimeout(t); if (a) { a.cancel(); a = null; } if (!b.disabled) b.style.setProperty('--fill', '0%'); };
  b.addEventListener('pointerdown', go); b.addEventListener('pointerup', stop); b.addEventListener('pointerleave', stop);
  b.addEventListener('keydown', e => { if ((e.key === 'Enter' || e.key === ' ') && !e.repeat) go(e); }); b.addEventListener('keyup', e => { if (e.key === 'Enter' || e.key === ' ') stop(); });
}
// bar buttons lean a little toward the pointer, their icons a little further
for (const b of document.querySelectorAll('#bar .group button')) {
  b.addEventListener('pointermove', e => { if (still) return; const q = b.getBoundingClientRect(), c = v => Math.max(-1, Math.min(1, v)), x = c((e.clientX - q.left) / q.width * 2 - 1), y = c((e.clientY - q.top) / q.height * 2 - 1); b.style.transform = `translate(${x * 3}px,${y * 2}px)`; if (b.firstChild) b.firstChild.style.transform = `translate(${x * 2.5}px,${y * 2}px)`; });
  b.addEventListener('pointerleave', () => { b.style.transform = ''; if (b.firstChild) b.firstChild.style.transform = ''; });
}
// a screenshot: the card with the picture drops in under the address bar
function shotTaken(s) {
  const box = $('note'); clearTimeout(noteTimer);
  const img = el('img'); img.src = s.img; img.alt = ''; const show = el('button', 'btn2', 'Show in folder'); show.type = 'button'; show.onclick = () => send('reveal', s.path);
  box.className = 'shot'; box.replaceChildren(img, el('span', '', 'Saved to Pictures › Flanker'), show);
  const f = $('form').getBoundingClientRect(); box.style.left = f.left + 'px'; box.hidden = false; hole();
  play(box, [{ opacity: 0, transform: 'translateY(40px) scale(1.4)' }, { opacity: 1, transform: 'translateY(-4px) scale(.98)', offset: .7 }, { opacity: 1, transform: 'none' }], { duration: 520, easing: 'cubic-bezier(.2,.8,.3,1)' });
  noteTimer = setTimeout(() => { box.hidden = true; box.className = ''; hole(); }, 5000);
}
// ---- a sleeping tab wakes up: its last picture, softly, until the live page has drawn itself ----
function wake(w) { const i = $('wakeimg'); if (w.preview) i.src = 'data:image/jpeg;base64,' + w.preview; else i.removeAttribute('src'); root.classList.add('waking'); }
function woke() { root.classList.remove('waking'); $('wakeimg').removeAttribute('src'); }
side.addEventListener('mouseleave', () => { memo.hidden = true; });

chrome.webview.addEventListener('message', ({ data: m }) => {
  if (m.mem) memory(m.mem);
  if (m.downloads) downloads(m.downloads);
  if (m.history) history(m.history);
  if (m.bookmarks) bookmarks(m.bookmarks);
  if (m.suggest) suggestions(m.suggest);
  if (m.ask) { asks.push(m.ask); showAsk(); }
  if (m.extensions) extensions(m.extensions);
  if (m.settings) { pv = m.settings; drawPrefs(); }
  if (m.perms) { perms = m.perms; drawPrefs(); }
  if (m.cleared) { cleared = true; drawPrefs(); }
  if (m.archive) { arch = m.archive; drawArchive(); }
  if (m.update) { upd = { ...upd, ...m.update }; if (!m.update.downloading) delete upd.downloading; drawPrefs(); $('toset').classList.toggle('dot', !!upd.available); }
  if (m.extnote) extnote(m.extnote);
  if (m.shot) shotTaken(m.shot);
  if ('unask' in m) { asks = asks.filter(a => a.id !== m.unask); showAsk(); }
  if (m.wake) wake(m.wake);
  if (m.woke) woke();
  if (m.state) { const was = S.active; render(m.state); showAsk(); if (m.state.active !== was) closeShield(); else drawShield(); }
  if (m.icon) { icons[m.icon.id] = m.icon.data; paintIcon(m.icon.id); }
  if (m.sites) { window.siteList = m.sites; sites(m.sites); }
  if ('peek' in m && waiting) { const r = waiting; waiting = null; r(m.peek ?? ''); }
  if (m.focus) url.focus();
  // Flanker saw the pointer leave over the website: close the sidebar now
  if (m.unpeek && open && $('tabmenu').hidden) hide();
  if ('full' in m) { full = m.full; clearTimeout(timer); if (m.full && open) { open = false; loop++; root.classList.remove('open', 'showing', 'move'); } }
});
send('ready');
