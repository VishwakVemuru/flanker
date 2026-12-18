// Hides ad boxes. Runs in Flanker's isolated world in every frame; the rules come from the engine outside the page.
(() => {
  if (window.__flankerHide || !/^https?:$/.test(location.protocol)) return;
  const send = (cmd, value) => { try { window.flankerNative(cmd + '|' + value); } catch (e) {} };
  const sheet = new CSSStyleSheet(), seen = new Set();
  let classes = [], ids = [], timer = 0, watching = false;
  const attach = () => { if (!document.adoptedStyleSheets.includes(sheet)) document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet]; };
  const flush = () => { timer = 0; if (classes.length || ids.length) send('ids', JSON.stringify([classes.splice(0, 4000), ids.splice(0, 2000)])); };
  const note = (list, kind, name) => { const k = kind + name; if (name && name.length < 200 && !seen.has(k) && seen.size < 50000) { seen.add(k); list.push(name); } };
  const look = n => { if (n.id) note(ids, '#', n.id); for (const c of n.classList ?? []) note(classes, '.', c); };
  const scan = root => { if (root.nodeType !== 1) return; look(root); for (const n of root.querySelectorAll('[class],[id]')) look(n); if (!timer) timer = setTimeout(flush, 40); };
  // One rule each, so a single selector Chromium does not understand cannot cancel the others.
  window.__flankerHide = (selectors, generic) => {
    for (const s of selectors) try { sheet.insertRule(s + '{display:none!important}', sheet.cssRules.length); } catch (e) {}
    attach();
    if (generic && !watching) {
      watching = true; const start = () => { scan(document.documentElement);
        new MutationObserver(l => { for (const m of l) m.type === 'attributes' ? (look(m.target), timer ||= setTimeout(flush, 40)) : m.addedNodes.forEach(scan); }).observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'id'] }); };
      document.documentElement ? start() : document.addEventListener('DOMContentLoaded', start, { once: true });
    }
  };
  window.__flankerHidden = () => ({ rules: sheet.cssRules.length, hidden: [...sheet.cssRules].reduce((n, r) => { try { return n + document.querySelectorAll(r.selectorText).length; } catch (e) { return n; } }, 0) });
  // Text you typed and have not sent keeps the tab from sleeping. Only real typing counts; search boxes and passwords do not.
  const dirty = new Set(); let had = false;
  const report = () => { const now = [...dirty].some(e => e.isConnected && ((e.isContentEditable ? e.textContent : e.value) || '').trim().length > 0); if (now !== had) { had = now; send('typed', now ? 1 : 0); } };
  addEventListener('input', e => { if (!e.isTrusted) return; const t = e.composedPath()[0]; if (t?.matches?.('textarea, [contenteditable=""], [contenteditable=true], input:not([type=search],[type=password],[type=checkbox],[type=radio],[type=range],[type=file])')) { dirty.add(t); report(); } }, true);
  addEventListener('submit', e => { for (const x of [...dirty]) if (e.target.contains(x)) dirty.delete(x); report(); }, true);
  send('hide', location.href);
})();
