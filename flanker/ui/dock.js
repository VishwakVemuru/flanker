// The glass toolbar. Runs in Flanker's own isolated script world inside the top page, so the site's scripts
// cannot read or call it. It is still page-adjacent: only harmless page tools belong here.
(() => {
  const CFG = __CFG__;
  if (window.top !== window || window.__flankerDock) return;
  window.__flankerDock = true;
  const NS = 'http://www.w3.org/2000/svg', W = 240, H = 60, R = 30, BEZEL = 24;
  const send = (cmd, value = '') => { try { window.flankerNative(cmd + '|' + value); } catch (e) {} };
  const el = (tag, props = {}, kids = []) => { const n = document.createElement(tag); for (const k in props) k === 'css' ? (n.style.cssText = props[k]) : k.startsWith('on') ? n.addEventListener(k.slice(2), props[k]) : n.setAttribute(k, props[k]); n.append(...kids); return n; };
  const sv = (tag, attrs = {}, kids = []) => { const n = document.createElementNS(NS, tag); for (const k in attrs) n.setAttribute(k, attrs[k]); n.append(...kids); return n; };
  const icon = (d, size = 22) => sv('svg', { width: size, height: size, viewBox: '0 0 256 256', 'aria-hidden': 'true' }, [sv('path', { d, fill: 'currentColor' })]);

  // Light bent by a slab of glass with a rounded rim (Snell, n = 1.5). Red = sideways shift, green = vertical.
  const table = (() => {
    const deep = BEZEL * 1.15, N = 1.5;
    return Array.from({ length: 256 }, (_, i) => { const u = 1 - i / 255, y = Math.pow(1 - u ** 4, .25), s = Math.min(6, u ** 3 / Math.pow(Math.max(1e-4, 1 - u ** 4), .75)), a = Math.atan(s * deep / BEZEL); return (y * deep + 6) * Math.tan(a - Math.asin(Math.sin(a) / N)); });
  })();
  const peak = Math.max(...table);
  function lensMap() {
    const k = 2, c = document.createElement('canvas'); c.width = W * k; c.height = H * k;
    const g = c.getContext('2d'), im = g.createImageData(c.width, c.height), p = im.data;
    for (let j = 0; j < c.height; j++) for (let i = 0; i < c.width; i++) {
      const x = (i + .5) / k - W / 2, y = (j + .5) / k - H / 2, qx = Math.abs(x) - (W / 2 - R), qy = Math.abs(y) - (H / 2 - R), ox = Math.max(qx, 0), oy = Math.max(qy, 0), l = Math.hypot(ox, oy);
      const d = R - l - Math.min(Math.max(qx, qy), 0); let nx = 0, ny = 0; if (l > 0) { nx = ox / l; ny = oy / l; } else if (qx > qy) nx = 1; else ny = 1;
      const m = d <= 0 ? table[0] / peak : d >= BEZEL ? 0 : table[Math.round(d / BEZEL * 255)] / peak, o = (j * c.width + i) * 4;
      p[o] = 128 - Math.sign(x) * nx * m * 127; p[o + 1] = 128 - Math.sign(y) * ny * m * 127; p[o + 2] = 128; p[o + 3] = 255;
    }
    g.putImageData(im, 0, 0); return c.toDataURL();
  }
  function lensFilter(map) {
    const f = sv('filter', { id: 'lens', x: 0, y: 0, width: 1, height: 1, 'color-interpolation-filters': 'sRGB' }, [
      sv('feGaussianBlur', { in: 'SourceGraphic', stdDeviation: 2.4, edgeMode: 'duplicate', result: 'b' }),
      sv('feImage', { href: map, x: 0, y: 0, width: W, height: H, preserveAspectRatio: 'none', result: 'm' })]);
    [['r', 1, '1 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 1 0'], ['g', .95, '0 0 0 0 0  0 1 0 0 0  0 0 0 0 0  0 0 0 1 0'], ['u', .9, '0 0 0 0 0  0 0 0 0 0  0 0 1 0 0  0 0 0 1 0']].forEach(([c, s, m]) => f.append(
      sv('feDisplacementMap', { in: 'b', in2: 'm', scale: (2 * peak * s).toFixed(1), xChannelSelector: 'R', yChannelSelector: 'G', result: 'd' + c }), sv('feColorMatrix', { in: 'd' + c, type: 'matrix', values: m, result: c })));
    f.append(sv('feBlend', { in: 'r', in2: 'g', mode: 'screen', result: 'rg' }), sv('feBlend', { in: 'rg', in2: 'u', mode: 'screen', result: 'rgb' }), sv('feColorMatrix', { in: 'rgb', type: 'saturate', values: 1.25 }));
    return f;
  }

  const host = el('div', { 'aria-label': 'Flanker page tools' }), root = host.attachShadow({ mode: 'closed' });
  const sheet = new CSSStyleSheet(); sheet.replaceSync(`
    :host{all:initial!important;position:fixed!important;inset:auto auto 26px 50%!important;width:${W}px!important;height:${H}px!important;margin:0 0 0 -${W / 2}px!important;padding:0!important;border:0!important;background:none!important;overflow:visible!important;display:block!important;visibility:visible!important;opacity:1!important;z-index:2147483647!important;color-scheme:normal!important}
    :host([hidden]){display:none!important}
    *{box-sizing:border-box}
    .dock{position:absolute;inset:0;padding:6px 8px;border-radius:${R}px;display:flex;color:var(--ink);background:var(--tint);box-shadow:inset 0 0 16px rgba(255,255,255,.2),inset 0 -10px 18px -12px rgba(255,255,255,.55),0 0 0 .5px rgba(0,0,0,.16),0 2px 6px rgba(0,0,0,.14),0 14px 40px rgba(0,0,0,.26);transition:color .25s,background .25s,transform .38s cubic-bezier(.3,.9,.3,1),opacity .25s;font:500 16px Inter,"Segoe UI",system-ui,sans-serif}
    .away{transform:translateY(96px);opacity:0;pointer-events:none}
    .rim{position:absolute;inset:0;border-radius:inherit;padding:1.5px;pointer-events:none;background:linear-gradient(135deg,rgba(255,255,255,.95),rgba(255,255,255,.22) 28%,rgba(255,255,255,.1) 64%,rgba(255,255,255,.8));mask:linear-gradient(#000 0 0) content-box exclude,linear-gradient(#000 0 0)}
    button{all:unset;box-sizing:border-box;position:relative;flex:0 1 56px;min-width:0;height:48px;border-radius:24px;display:grid;place-items:center;overflow:hidden;cursor:pointer;transition:flex-basis .42s cubic-bezier(.3,.9,.3,1),opacity .2s,transform .35s cubic-bezier(.3,1.5,.5,1),background .2s}
    button:hover{background:color-mix(in srgb,currentColor 12%,transparent)} button:focus-visible{outline:2px solid currentColor;outline-offset:-4px}
    button svg{transition:transform .35s cubic-bezier(.3,1.5,.5,1)}
    .field{display:flex;align-items:center;flex:0 1 0px;min-width:0;overflow:hidden;opacity:0;transition:flex-basis .42s cubic-bezier(.3,.9,.3,1),opacity .2s}
    input{all:unset;flex:1;min-width:0;font:inherit;color:inherit} input::placeholder{color:inherit;opacity:.75}
    .finding .tool{flex-basis:0;opacity:0;pointer-events:none} .finding .field{flex-basis:168px;opacity:1} .field button{flex:0 0 40px;height:40px}
    @media (prefers-reduced-motion:reduce){*{transition:none!important}}`);
  root.adoptedStyleSheets = [sheet];

  const rim = el('span', { class: 'rim' }), input = el('input', { placeholder: 'Find on page', 'aria-label': 'Find on page', spellcheck: 'false' });
  const guard = f => e => { if (e.isTrusted) f(e); }; // ignore clicks faked by the page
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const tool = (name, d, f, cls = 'tool') => {
    const b = el('button', { type: 'button', title: name, 'aria-label': name, class: cls }, [icon(d, cls === 'mini' ? 16 : 22)]);
    b.addEventListener('click', guard(f));
    if (!still) { b.addEventListener('pointermove', e => { const q = b.getBoundingClientRect(), x = (e.clientX - q.left) / q.width * 2 - 1, y = (e.clientY - q.top) / q.height * 2 - 1; b.style.transform = `translate(${x * 4}px,${y * 3}px)`; b.firstChild.style.transform = `translate(${x * 3.5}px,${y * 3}px)`; });
      b.addEventListener('pointerleave', () => { b.style.transform = ''; b.firstChild.style.transform = ''; }); }
    return b;
  };
  const search = back => input.value && window.find(input.value, false, back, true, false, false, false);
  const finding = on => { dock.classList.toggle('finding', on); on ? setTimeout(() => input.focus({ preventScroll: true }), 60) : (input.blur(), input.value = '', getSelection()?.removeAllRanges()); };
  const MODES = ['lens', 'blur', 'none'], LABEL = { lens: 'Liquid Glass', blur: 'Frosted glass', none: 'No glass' };
  let mode = CFG.mode, lensOk = false;
  const glassButton = tool('', CFG.icons.glass, () => { setMode(MODES[(MODES.indexOf(mode) + 1) % 3]); send('mode', mode); });
  const dock = el('div', { class: 'dock', role: 'toolbar', 'aria-label': 'Page tools' }, [rim,
    tool('Find on page', CFG.icons.find, () => finding(!dock.classList.contains('finding')), 'lead'),
    el('div', { class: 'field' }, [input, tool('Close find', CFG.icons.x, () => finding(false), 'mini')]),
    tool('Screenshot', CFG.icons.shot, () => { host.hidden = true; requestAnimationFrame(() => requestAnimationFrame(() => { send('shot'); const fl = document.createElement('flanker-flash'); fl.style.cssText = 'position:fixed;inset:0;z-index:2147483647;background:#fff;pointer-events:none;opacity:.75;transition:opacity .45s ease-out'; document.documentElement.append(fl); requestAnimationFrame(() => requestAnimationFrame(() => { fl.style.opacity = '0'; setTimeout(() => fl.remove(), 500); })); setTimeout(() => { host.hidden = false; show(); }, 500); })); }),
    tool('Reader', CFG.icons.reader, () => send('reader')), tool('Only the page', CFG.icons.full, () => send('full')), glassButton]);
  // keep what is typed here away from the page's own keyboard shortcuts
  for (const t of ['keydown', 'keyup', 'keypress', 'input', 'beforeinput', 'paste', 'copy', 'pointerdown', 'mousedown', 'click']) host.addEventListener(t, e => e.stopPropagation());
  input.addEventListener('keydown', guard(e => { if (e.key === 'Enter') { search(e.shiftKey); input.focus({ preventScroll: true }); } if (e.key === 'Escape') finding(false); }));

  const defs = sv('svg', { width: 0, height: 0, 'aria-hidden': 'true' }); defs.style.position = 'absolute';
  root.append(defs, dock);
  function setMode(m) {
    mode = m; glassButton.title = LABEL[m] + '. Click to change'; glassButton.setAttribute('aria-label', glassButton.title);
    dock.style.backdropFilter = m === 'lens' && lensOk ? 'url(#lens)' : m === 'none' ? 'none' : 'blur(16px) saturate(170%)'; ink();
  }
  // White icons over dark or photographic content, dark icons over pale pages.
  function ink() {
    const q = host.getBoundingClientRect(); let dark = 0, photo = 0, n = 0;
    for (const x of [q.left + 24, q.left + q.width / 2, q.right - 24]) {
      let c = null; for (const e of document.elementsFromPoint(x, q.top + 30)) { if (e === host) continue; if (/^(IMG|VIDEO|CANVAS|PICTURE|EMBED|OBJECT|IFRAME)$/.test(e.tagName)) { photo++; c = [60, 60, 60]; break; } const m = getComputedStyle(e).backgroundColor.match(/[\d.]+/g); if (m && (m[3] === undefined || +m[3] > .5)) { c = m; break; } }
      n++; if (c && (.299 * c[0] + .587 * c[1] + .114 * c[2]) < 130) dark++;
    }
    const d = dark > n / 2; host.style.setProperty('--ink', d ? '#fff' : '#1D1D1F');
    host.style.setProperty('--tint', mode === 'none' ? (d ? '#2C2C2E' : '#F7F8FA') : d ? (photo ? 'rgba(18,22,32,.34)' : 'rgba(70,70,76,.36)') : 'rgba(250,251,253,.5)');
  }
  // Reading down the page: step aside. Scrolling up, stopping at the end, or moving the mouse near the bottom brings it back.
  let last = scrollY; const away = on => dock.classList.toggle('away', on && !CFG.test && !dock.classList.contains('finding'));
  // out of the way unless wanted: it shows when the pointer nears the bottom or you scroll up, and leaves again after a moment
  let idle; const wake = () => { away(false); clearTimeout(idle); idle = setTimeout(() => away(true), 2200); };
  addEventListener('scroll', () => { const y = scrollY, d = y - last; if (Math.abs(d) > 24) { if (d > 0) away(true); else wake(); last = y; } }, { passive: true });
  addEventListener('mousemove', e => { if (e.clientY > innerHeight - 110) wake(); }, { passive: true });
  idle = setTimeout(() => away(true), 2500);
  addEventListener('pointermove', e => { if (innerHeight - e.clientY < 120) away(false); }, { passive: true });
  let t; addEventListener('scroll', () => { clearTimeout(t); t = setTimeout(ink, 140); }, { passive: true, capture: true }); addEventListener('resize', () => ink());
  document.addEventListener('fullscreenchange', () => { host.hidden = !!document.fullscreenElement; if (!host.hidden) show(); });
  function show() { try { host.setAttribute('popover', 'manual'); if (!host.matches(':popover-open')) host.showPopover(); } catch (e) { /* z-index still keeps it on top */ } }
  function mount() {
    if (!document.documentElement) return false; if (!host.isConnected) document.documentElement.append(host); show(); ink(); return true;
  }
  function start() {
    mount(); new MutationObserver(() => { if (!host.isConnected) mount(); }).observe(document.documentElement, { childList: true });
    const map = lensMap(), probe = new Image();
    probe.onload = () => { lensOk = true; defs.append(lensFilter(map)); setMode(mode); };
    probe.onerror = () => { lensOk = false; send('nolens'); setMode(mode); }; // the site's rules block it: frosted glass stays
    setMode(mode); probe.src = map;
  }
  document.readyState === 'loading' ? document.addEventListener('DOMContentLoaded', start, { once: true }) : start();
  if (CFG.test) window.flankerTest = { setMode, get state() { const q = host.getBoundingClientRect(); return { mode, lensOk, filter: getComputedStyle(dock).backdropFilter, x: q.x, y: q.y, w: q.width, h: q.height, open: host.matches(':popover-open'), ink: host.style.getPropertyValue('--ink') }; } };
})();
