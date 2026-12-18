import { launch, sleep } from './cdp2.mjs'
const f = await launch(['--url', 'https://www.google.com/'], 9482, false, 'profile-test3'); await sleep(6000)
const g = await f.page('google.com')
console.log(await g.run(`(()=>{ const all=[...document.querySelectorAll('body *')].filter(e=>/Choose Chrome/.test(e.textContent) && e.children.length); let e = all.at(-1); const out=[]; for (let i=0;i<8&&e&&e!==document.body;i++){ out.push(e.tagName+(e.id?'#'+e.id:'')+' ['+[...e.attributes].map(a=>a.name+'='+a.value.slice(0,40)).join(' | ')+']'); e=e.parentElement } return out.join('\\n') })()`))
await f.close(); process.exit(0)
