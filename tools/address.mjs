// The page from an address (http), as visitors get it: Chrome reads a dropped folder in another way there than in a page opened by double click.
// Drops harbour-map as a folder and as a .zip and compares with the command.  Needs dist/, made by build.sh.   node tools/address.mjs
import { start, sleep, here, work, PAGE } from './chrome.mjs'; import { createServer } from 'node:http'; import { execFileSync } from 'node:child_process'; import fs from 'node:fs'
let bad = 0; const check = (ok, what, more = '') => { console.log(ok ? 'ok  ' : 'BAD ', what, ok ? '' : more); if (!ok) bad++ }
const cli = (...a) => { try { return JSON.parse(execFileSync(here + 'dist/tfblink', [...a, '--format', 'json'])) } catch (e) { return JSON.parse(e.stdout) } }, want = cli('upgrade', '6.75.0', here + 'harbour-map')
const srv = createServer((q, r) => { r.statusCode = q.url === '/' ? 200 : 404; r.setHeader('content-type', 'text/html'); r.end(q.url === '/' ? fs.readFileSync(here + PAGE) : '') }); await new Promise(r => srv.listen(0, '127.0.0.1', r)); const url = `http://127.0.0.1:${srv.address().port}/`
await start(async ({ js, cdp, open, net }) => { try {
  const zip = work + 'address.zip'; fs.rmSync(zip, { force: true }); execFileSync('/usr/bin/zip', ['-qr', zip, 'harbour-map'], { cwd: here })
  for (const path of [here + 'harbour-map', zip]) {
    await open(); await cdp('Page.navigate', { url }); for (let i = 0; i < 100 && !(await js("location.protocol === 'http:' && !!document.querySelector('.box .big')").catch(() => false)); i++) await sleep(50)
    net.length = 0; for (const type of ['dragEnter', 'dragOver', 'drop']) { await cdp('Input.dispatchDragEvent', { type, x: 900, y: 200, data: { items: [], files: [path], dragOperationsMask: 1 } }); await sleep(80) }
    for (let i = 0; i < 200 && !(await js("!!document.querySelector('.result.mine, .say[role=alert]')")); i++) await sleep(50)
    const text = await js("document.querySelector('main').innerText"), n = await js("+document.querySelector('.tally .g-break bdi, .tally a bdi')?.innerText"), what = path.endsWith('.zip') ? 'a dropped .zip' : 'a dropped folder'
    check(text.includes(want.verdict.checked) && n === want.counts.breaks, `from an address, ${what}: the numbers of the command line`, [n, text.slice(0, 300)].join(' | ')); check(!net.filter(u => /^http/.test(u) && !u.endsWith('favicon.ico')).length, 'nothing went to the network', net.join())
  }
} catch (e) { check(false, String(e)) } }); srv.close(); process.exit(bad ? 1 : 0)
