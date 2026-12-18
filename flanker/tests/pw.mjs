import http from 'node:http'; import { launch, sleep } from './cdp2.mjs'
http.createServer((q, r) => { r.setHeader('content-type', 'text/html'); r.end(q.url === '/welcome' ? '<title>Welcome</title><h1>Signed in</h1>' : `<title>Sign in</title><h1>Sign in</h1><form action="/welcome" method="post"><input name="user" autocomplete="username"><input name="pass" type="password" autocomplete="current-password"><button>Sign in</button></form>`) }).listen(9576, '127.0.0.1')
const f = await launch(['--url', 'http://localhost:9576/login'], 9421, true, 'profile-test3'); await sleep(3000)
const y = await f.page('9576'); const b = await y.at('input[name=user]'); await y.click(b.x, b.y)
await y.send('Input.insertText', { text: 'tester' }); const p = await y.at('input[name=pass]'); await y.click(p.x, p.y); await y.send('Input.insertText', { text: 'not-a-real-password-1' })
const s = await y.at('button'); await y.click(s.x, s.y); await sleep(3000); f.screen('logs/pw1.png')
console.log('page now', (await f.list()).map(t => t.url).join(' ')); await f.close(); process.exit(0)
