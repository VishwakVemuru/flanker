// Reader mode: the article alone, set for reading. Runs in its own isolated world after Readability.js.
(() => {
  // each press runs in a fresh private world, so the open reader is found through the page itself
  const old = document.querySelector('flanker-reader'); if (old) { old.remove(); document.documentElement.style.overflow = ''; return 'off'; }
  const art = new Readability(document.cloneNode(true), { charThreshold: 400 }).parse();
  const toast = text => {
    const t = document.createElement('flanker-toast'), r = t.attachShadow({ mode: 'closed' });
    r.innerHTML = `<style>div{position:fixed;left:50%;bottom:90px;transform:translateX(-50%);z-index:2147483647;padding:12px 18px;border-radius:14px;background:#1d1d1f;color:#f5f5f7;font:500 14px system-ui,sans-serif;box-shadow:0 10px 30px rgba(0,0,0,.35)}</style><div></div>`;
    r.querySelector('div').textContent = text; document.documentElement.append(t); setTimeout(() => t.remove(), 2600);
  };
  if (!art || !art.content || (art.length || 0) < 500) { toast('This page has no article to read'); return 'none'; }
  const KEY = 'flanker.reader', pref = Object.assign({ size: 20, theme: matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light' }, JSON.parse(sessionStorage.getItem(KEY) || '{}'));
  const host = document.createElement('flanker-reader'), root = host.attachShadow({ mode: 'closed' });
  const words = (art.textContent || '').trim().split(/\s+/).length, mins = Math.max(1, Math.round(words / 230));
  root.innerHTML = `<style>
    :host { all: initial } .wrap { position: fixed; inset: 0; z-index: 2147483646; overflow: auto; background: var(--bg); color: var(--ink); transition: background .3s, color .3s }
    .light { --bg: #fbfaf7; --ink: #1d1d1f; --dim: #6e6e73; --line: #e6e3dc; --link: #0a66e0 } .sepia { --bg: #f4ecd8; --ink: #3b2f1e; --dim: #7a6a52; --line: #e2d6bb; --link: #8a4b0f } .dark { --bg: #121214; --ink: #e9e9ec; --dim: #9a9aa2; --line: #2a2a2e; --link: #6fb0ff }
    .bar { position: sticky; top: 0; display: flex; justify-content: flex-end; gap: 6px; padding: 14px 18px; background: linear-gradient(var(--bg) 60%, transparent) } button { font: 600 13px system-ui, sans-serif; color: var(--ink); background: transparent; border: 1px solid var(--line); border-radius: 10px; height: 34px; min-width: 34px; padding: 0 10px; cursor: pointer } button:hover { background: var(--line) } button[aria-pressed=true] { border-color: var(--ink) }
    article { max-width: 680px; margin: 0 auto; padding: 10px 28px 120px; font: 400 calc(var(--size) * 1px)/1.7 Georgia, "Iowan Old Style", "Palatino Linotype", serif }
    h1 { font: 700 calc(var(--size) * 1.9px)/1.2 system-ui, "Segoe UI", sans-serif; letter-spacing: -.02em; margin: 10px 0 12px } .meta { color: var(--dim); font: 500 14px system-ui, sans-serif; margin-bottom: 34px; padding-bottom: 22px; border-bottom: 1px solid var(--line) }
    a { color: var(--link) } img, video, figure { max-width: 100%; height: auto; border-radius: 10px } figure { margin: 26px 0 } figcaption { color: var(--dim); font: 400 14px system-ui, sans-serif; margin-top: 6px } pre, code { font-family: Consolas, monospace; font-size: .85em; background: var(--line); border-radius: 6px } pre { padding: 14px; overflow: auto } blockquote { margin: 20px 0; padding-left: 18px; border-left: 3px solid var(--line); color: var(--dim) } table { border-collapse: collapse; max-width: 100%; display: block; overflow: auto } td, th { border: 1px solid var(--line); padding: 6px 8px }
  </style><div class="wrap ${pref.theme}" style="--size:${pref.size}"><div class="bar"><button data-a="smaller" title="Smaller text">A−</button><button data-a="bigger" title="Bigger text">A+</button><button data-t="light">Light</button><button data-t="sepia">Sepia</button><button data-t="dark">Dark</button><button data-a="close" title="Leave reader (Esc)">✕</button></div><article><h1></h1><div class="meta"></div><div class="body"></div></article></div>`;
  const wrap = root.querySelector('.wrap');
  root.querySelector('h1').textContent = art.title || document.title;
  root.querySelector('.meta').textContent = [art.byline, art.siteName, `${mins} min read`].filter(Boolean).join('  ·  ');
  // the page's own article, as Readability cleaned it, parsed inert and stripped of anything that could run
  const clean = new DOMParser().parseFromString(art.content, 'text/html');
  clean.querySelectorAll('script, iframe, frame, object, embed, form, input, button, textarea, select, style, link, meta, base').forEach(n => n.remove());
  clean.querySelectorAll('*').forEach(n => { for (const at of [...n.attributes]) { const v = at.value.trim().toLowerCase(); if (at.name.startsWith('on') || ((at.name === 'href' || at.name === 'src' || at.name === 'xlink:href' || at.name === 'action') && (v.startsWith('javascript:') || v.startsWith('data:text/html')))) n.removeAttribute(at.name); } });
  root.querySelector('.body').append(...[...clean.body.childNodes].map(x => document.importNode(x, true)));
  const save = () => sessionStorage.setItem(KEY, JSON.stringify(pref));
  const theme = t => { wrap.className = 'wrap ' + t; pref.theme = t; save(); root.querySelectorAll('[data-t]').forEach(b => b.setAttribute('aria-pressed', b.dataset.t === t)); };
  theme(pref.theme);
  root.addEventListener('click', e => {
    const b = e.target.closest('button'); if (!b) return;
    if (b.dataset.t) theme(b.dataset.t);
    if (b.dataset.a === 'bigger' || b.dataset.a === 'smaller') { pref.size = Math.min(30, Math.max(14, pref.size + (b.dataset.a === 'bigger' ? 2 : -2))); wrap.style.setProperty('--size', pref.size); save(); }
    if (b.dataset.a === 'close') api.toggle();
  });
  const esc = e => { if (e.key === 'Escape' && host.isConnected) api.toggle(); };
  const lock = document.documentElement.style.overflow;
  const api = window.__flankerReader = {
    toggle() {
      if (host.isConnected) { host.remove(); document.documentElement.style.overflow = lock; removeEventListener('keydown', esc, true); return 'off'; }
      document.documentElement.append(host); document.documentElement.style.overflow = 'hidden'; addEventListener('keydown', esc, true);
      wrap.animate([{ opacity: 0, transform: 'translateY(12px)' }, { opacity: 1, transform: 'none' }], { duration: 260, easing: 'ease-out' });
      return 'on';
    },
  };
  return api.toggle();
})();
