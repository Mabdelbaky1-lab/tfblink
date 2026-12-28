// The finished page in one browser, from an address and as the file that opens with a double click.
//   node tools/browsers/try.mjs [PICTURES_FOLDER]          BROWSER=firefox|webkit|chromium|msedge   see hands.mjs
// The numbers must be those of the command. Needs dist/, made by build.sh.
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import { createServer } from 'node:http'
import path from 'node:path'
import { pathToFileURL } from 'node:url'
import { here, sleep, work } from '../chrome.mjs'
import { browser } from './hands.mjs'

const pictures = process.argv[2], name = fs.readFileSync(here + 'NAME', 'utf8').split('\n')[0], site = here + 'dist/site/', exe = here + 'dist/' + name + (process.platform === 'win32' ? '.exe' : '')
let bad = 0
const check = (ok, what, more = '') => { console.log(ok ? 'ok  ' : 'BAD ', what, ok ? '' : String(more).slice(0, 700)); if (!ok) bad++ }
const cli = (words, text) => { try { return JSON.parse(execFileSync(exe, [...words, '--format', 'json'], { cwd: here, input: text })) } catch (e) { return JSON.parse(e.stdout) } }
fs.mkdirSync(work, { recursive: true })

// The same folder as on GitHub Pages: below the name of the project, with the types that Pages sends.
const TYPES = { html: 'text/html; charset=utf-8', js: 'text/javascript; charset=utf-8', mjs: 'text/javascript; charset=utf-8', css: 'text/css; charset=utf-8', json: 'application/json', wasm: 'application/wasm', gz: 'application/gzip', woff2: 'font/woff2', svg: 'image/svg+xml', png: 'image/png', txt: 'text/plain' }
const server = createServer((q, r) => {
  const p = decodeURIComponent(new URL(q.url, 'http://x').pathname), f = path.join(site, p.slice(name.length + 1).replace(/\/$/, '/index.html'))
  if (!p.startsWith(`/${name}/`) || !f.startsWith(path.normalize(site)) || !fs.existsSync(f)) { r.statusCode = 404; return r.end('nothing here') }
  r.setHeader('content-type', TYPES[path.extname(f).slice(1)] ?? 'application/octet-stream'); r.end(fs.readFileSync(f))
})
await new Promise(r => server.listen(0, '127.0.0.1', r))
const address = `http://127.0.0.1:${server.address().port}/${name}/`, file = pathToFileURL(here + `dist/${name}-offline.html`).href

await browser(async b => {
  console.log('    ', process.env.BROWSER ?? 'the Chrome of this computer', b.version)
  const until = async (test, what, ms = 20000) => { for (let i = 0; i < ms / 50; i++) { if (await b.js(test).catch(() => false)) return true; await sleep(50) } check(false, 'waited too long for ' + what, await b.js("document.querySelector('main')?.innerText.slice(0, 500) ?? document.body.innerText.slice(0, 500)") + ' | ' + b.log.join(' | ')); return false }
  const numbers = async () => JSON.parse(await b.js("JSON.stringify(Object.fromEntries([...document.querySelectorAll('.tally a')].map(a => [a.className.slice(2), +a.querySelector('bdi').textContent.replace(/,/g, '')])))"))
  const same = async (want, what) => { const n = await numbers(), k = want.counts, text = await b.js("document.querySelector('main').innerText"); check((n.break || 0) === k.breaks && (n.old || 0) === k.old && (n.rule || 0) === k.rule && (n.look || 0) === k.look + want.general.length && text.includes(want.verdict.checked.replace(/`/g, '')), what + ': the numbers of the command', JSON.stringify([n, k]) + text) }
  const MINE = "!!document.querySelector('.result.mine')", start = "!!document.querySelector('.wires path') && !!document.querySelector('.box .big')", newest = cli(['versions']).lists.newest, map = cli(['upgrade', newest, 'harbour-map'])

  for (const [url, how] of [[address, 'address'], [file, 'double click']]) {
    if (how === 'address' && !fs.existsSync(site + 'index.html')) { check(false, 'dist/site is missing'); continue }
    // three sizes, two languages, light and dark
    for (const [w, h] of [[1440, 900], [820, 1000], [375, 800]]) for (const lang of ['en', 'ar']) for (const dark of [false, true]) {
      if (how !== 'address' && (w === 820 || dark)) continue
      const what = `${how}, ${w} px, ${lang}, ${dark ? 'dark' : 'light'}`; await b.goto(`${url}?lang=${lang}`, { w, h, dark }); if (!await until(start, what)) continue
      await b.js('document.fonts.ready.then(() => 1)')
      const s = JSON.parse(await b.js("JSON.stringify({ dir: document.documentElement.dir, h1: document.querySelector('h1').innerText, wide: document.documentElement.scrollWidth - innerWidth, over: [...document.querySelectorAll('body *')].filter(e => e.getBoundingClientRect().right > innerWidth + .01 || e.getBoundingClientRect().left < -.01).slice(0, 6).map(e => e.tagName + '.' + (e.getAttribute('class') || e.id) + ' ' + e.getBoundingClientRect().left.toFixed(2) + '..' + e.getBoundingClientRect().right.toFixed(2)), font: [...document.fonts].filter(f => f.status === 'loaded').length, ground: getComputedStyle(document.body).backgroundColor, bar: getComputedStyle(document.documentElement).backgroundColor })")), light = (s.ground.match(/\d+/g) ?? [0]).slice(0, 3).reduce((a, x) => a + +x, 0) > 380
      check(s.dir === (lang === 'ar' ? 'rtl' : 'ltr') && s.h1.length > 5 && s.wide <= 0 && s.font >= 2 && light === !dark, what, JSON.stringify(s))
      if (pictures) await b.shot(`${pictures}/${process.env.BROWSER ?? 'chrome'}-${how === 'address' ? 'site' : 'file'}-${w}-${lang}-${dark ? 'dark' : 'light'}.png`)
    }
    // a chosen folder, a .zip, a pasted piece, the patch
    await b.goto(url + '?lang=en', { w: 1440, h: 900 }); await until(start, how); await same(map, how + ', the invented project at the start')
    b.net.length = 0
    let t = Date.now(); await b.choose('.box .big', here + 'harbour-map'); if (await until(MINE, how + ', a chosen folder')) { console.log(`     ${Date.now() - t} ms until the answer stood there`); await same(map, how + ', a chosen folder') }
    const patch = await b.download('.act.first'), left = work + 'browsers'; fs.rmSync(left, { recursive: true, force: true }); fs.cpSync(here + 'harbour-map', left, { recursive: true }); execFileSync('git', ['apply', '-p1', '--unsafe-paths', '--directory=' + path.relative(here, left).split(path.sep).join('/'), patch], { cwd: here })
    const after = cli(['upgrade', newest, left]).counts; check(after.breaks < map.counts.breaks && after.breaks + after.old + after.rule === map.counts.breaks + map.counts.old + map.counts.rule - map.counts.patch - map.counts.patch_rules, how + ', the patch comes down, fits, and leaves only what a person has to do', JSON.stringify([after, map.counts]))
    check(b.net.every(u => u.startsWith(address)), how + ': nothing went to the network', b.net.join())
    const PIECE = 'resource "aws_eip" "a" {\n  vpc = true\n}'; await b.goto(url + '?lang=en', { w: 375, h: 800 }); await until(start, how); await b.type('#link', PIECE); await b.js("document.querySelector('.box form .big')?.isConnected && !document.querySelector('.result.mine') && document.querySelector('.box form .big').click()"); if (await until(MINE, how + ', a pasted piece')) check((await numbers()).break === 1, how + ', a pasted piece on a phone: 1 place breaks', JSON.stringify(await numbers()))
    await b.goto(url + '?lang=en', { w: 1440, h: 900 }); await until(start, how); await b.paste('#link', PIECE); if (await until(MINE, how + ', pasted with the keyboard')) check((await numbers()).break === 1, how + ', pasted with the keyboard: the answer comes without the button', JSON.stringify(await numbers()))
    await b.goto(url + '?lang=en&project=github.com/invented/harbour-map', { w: 1440, h: 900 }); if (await until(MINE, how + ', a link that opens with a result')) await same(map, how + ', a link that opens with a result')
    // Text out of a chat, and code that Safari's engine puts into some fields, has no-break spaces.
    await b.goto(url + '?lang=en', { w: 1440, h: 900 }); await until(start, how); await b.paste('#link', PIECE.replaceAll('  ', ' \u00a0')); if (await until(MINE, how + ', pasted with no-break spaces')) check((await numbers()).break === 1, how + ', pasted with no-break spaces: 1 place breaks', JSON.stringify(await numbers()))
    check(await b.js("fetch('https://example.org/').then(() => 'sent', () => 'blocked')") === 'blocked', how + ': the page can reach no other address')
  }
  const wrong = b.log.filter(l => !/example\.org|Content.Security.Policy|connect-src|favicon/i.test(l)); check(!wrong.length, 'no errors in the console', wrong.join(' | '))
}).catch(e => check(false, String(e.stack)))
server.close(); process.exit(bad ? 1 : 0)
