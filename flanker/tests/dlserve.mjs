// A local file server that misbehaves on purpose. One 64 MB file, served in several ways.
import http from 'node:http'; import crypto from 'node:crypto'
export const SIZE = 64 << 20
export const data = (() => { const u = new Uint32Array(SIZE / 4); let x = 2463534242; for (let i = 0; i < u.length; i++) { x ^= x << 13; x ^= x >>> 17; x ^= x << 5; u[i] = x >>> 0 } return Buffer.from(u.buffer) })()
export const hash = b => crypto.createHash('sha256').update(b).digest('hex')
export const stats = { requests: 0, ranged: 0, open: 0, peak: 0, dropped: 0, busy: 0 }
const ETAG = '"v1-' + hash(data).slice(0, 12) + '"'
// write `buf` no faster than `rate` bytes a second on this one connection; `cut` closes it early
function send(res, buf, rate, cut) {
  let i = 0; const step = 64 << 10, every = rate ? step / rate * 1000 : 0
  const go = () => {
    while (i < buf.length) {
      if (cut && i >= cut) { stats.dropped++; res.socket.destroy(); return }
      const ok = res.write(buf.subarray(i, i + step)); i += step
      if (every) return setTimeout(go, every)
      if (!ok) return res.once('drain', go)
    }
    res.end()
  }
  go()
}
export function serve(port = 9560) {
  return http.createServer((q, res) => {
    const u = new URL(q.url, 'http://x'), mode = u.searchParams.get('mode') || 'plain', rate = +(u.searchParams.get('rate') || 0)
    if (u.pathname === '/') { res.setHeader('content-type', 'text/html'); res.setHeader('set-cookie', 'auth=ok; path=/; HttpOnly'); return res.end('<title>downloads</title><p>test page') }
    if (!u.pathname.startsWith('/file/')) { res.statusCode = 404; return res.end() }
    stats.requests++; stats.open++; stats.peak = Math.max(stats.peak, stats.open); res.on('close', () => stats.open--)
    if (mode === 'cookie' && !(q.headers.cookie || '').includes('auth=ok')) { res.statusCode = 403; return res.end('no') }
    if (mode === 'busy' && q.headers.range && q.headers.range !== 'bytes=0-0' && Math.random() < 0.25) { stats.busy++; res.statusCode = 503; return res.end() }
    res.setHeader('content-type', 'application/octet-stream'); res.setHeader('content-disposition', `attachment; filename="${u.pathname.slice(6)}"`)
    const m = /^bytes=(\d+)-(\d*)$/.exec(q.headers.range || '')
    const ranges = mode !== 'norange' && mode !== 'ignore'
    if (ranges) { res.setHeader('accept-ranges', 'bytes'); res.setHeader('etag', ETAG) }
    if (m && ranges && (!q.headers['if-range'] || q.headers['if-range'] === ETAG)) {
      stats.ranged++
      const a = +m[1], b = Math.min(m[2] ? +m[2] : SIZE - 1, SIZE - 1)
      res.statusCode = 206; res.setHeader('content-range', `bytes ${a}-${b}/${SIZE}`); res.setHeader('content-length', b - a + 1)
      const cut = mode === 'drop' && b > a && Math.random() < 0.3 ? Math.floor((b - a) / 2) : 0
      return send(res, data.subarray(a, b + 1), rate, cut)
    }
    res.setHeader('content-length', SIZE); send(res, data, rate, 0)
  }).listen(port, '127.0.0.1')
}
