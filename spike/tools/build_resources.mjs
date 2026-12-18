// Merge uBlock Origin's scriptlets with Brave's, the way brave-core-crx-packager does.
import fs from 'node:fs'
import path from 'node:path'
import { pathToFileURL } from 'node:url'
const root = path.resolve(import.meta.dirname, '..')
const ubo = path.join(root, 'third_party/uBlock/src/js')
const imp = f => import(pathToFileURL(path.join(ubo, f)).href)
const { builtinScriptlets } = await imp('resources/scriptlets.js')
const b64 = s => Buffer.from(s).toString('base64')
const scriptlets = builtinScriptlets.map(s => ({ name: s.name, aliases: s.aliases ?? [], kind: { mime: 'application/javascript' }, content: b64(s.fn.toString()), dependencies: s.dependencies ?? [] }))
// Redirect stand-ins (noop.js, 1x1.gif, ...)
const mimes = { '.js': 'application/javascript', '.gif': 'image/gif', '.png': 'image/png', '.html': 'text/html', '.css': 'text/css', '.txt': 'text/plain', '.mp3': 'audio/mp3', '.mp4': 'video/mp4', '.xml': 'text/xml', '.json': 'application/json' }
const { default: redirects } = await imp('redirect-resources.js')
const war = path.join(root, 'third_party/uBlock/src/web_accessible_resources')
const redirectRes = []
for (const [name, d] of redirects) {
  const f = path.join(war, name), mime = mimes[path.extname(name)]
  if (!mime || !fs.existsSync(f) || name === 'google-ima-dai.js') continue
  redirectRes.push({ name, aliases: [d.alias ?? []].flat(), kind: { mime }, content: fs.readFileSync(f).toString('base64') })
}
const brave = JSON.parse(fs.readFileSync(path.join(root, 'lists/resources.json')))
fs.writeFileSync(path.join(root, 'lists/resources-full.json'), JSON.stringify([...redirectRes, ...brave, ...scriptlets]))
console.log({ redirects: redirectRes.length, brave: brave.length, ubo: scriptlets.length })
