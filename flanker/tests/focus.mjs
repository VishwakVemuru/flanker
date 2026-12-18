import { launch, sleep } from './cdp2.mjs'
const f = await launch([], 9462, true, 'profile-test4'); await sleep(3500)
await f.ui.run(`const i=document.querySelector('#askname input'); i.value='Vish'; $('askname').requestSubmit()`); await sleep(400)
console.log('form there:', await f.ui.run(`!!document.querySelector('.focusq')`), 'focus hidden:', await f.ui.run(`$('focus').hidden`))
console.log(await f.ui.run(`try { const i=document.querySelector('.focusq input'); i.value='Ship it'; document.querySelector('.focusq').requestSubmit(); 'sent' } catch (e) { String(e) }`)); await sleep(500)
console.log('after:', await f.ui.run(`$('focus').innerText`), JSON.stringify(f.ui.errors)); await f.close(); process.exit(0)
