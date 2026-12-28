// The film of film/FILM.md, taken from the real page and the real command:   node film/film.mjs [en|ar]      after build.sh
//   film/film-LANG.gif for the first pages; on a Mac also dist/film-LANG.mp4 for posts
// Every picture is the finished page after a real drop and a real click. Only the words, the hand, the clock and the last card are laid over it.
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import { here, sleep, start, work } from '../tools/chrome.mjs'
import { LOOK, lines } from '../tools/terminal.mjs'
import { gif } from './gif.mjs'

const W = 1280, H = 720, [NAME, NAME_AR, OWNER] = fs.readFileSync(here + 'NAME', 'utf8').split('\n'), exe = here + 'dist/' + NAME, SIGN = fs.readFileSync(here + 'sign/sign.svg', 'utf8')
const SAY = {
  en: { ask: 'Before you update: drop your project', hang: 'A line that hangs down breaks', write: 'And what to write instead', patch: 'Take the patch', left: 'One is left. It says what to write', end: 'See what breaks before you update', up: 'Nothing is uploaded' },
  ar: { ask: 'قبل التحديث: اسحب مجلد مشروعك إلى هنا', hang: 'الخط المتدلّي سيتعطّل', write: 'ومعه ما تكتبه بدلًا منه', patch: 'نزّل ملف التعديلات', left: 'بقي موضع واحد، ومعه ما تكتبه', end: 'اعرف ما سيتعطّل قبل أن تحدّث', up: 'لا يُرفع أي ملف' },
}
const STYLE = `#film{position:fixed;inset:0;z-index:99;pointer-events:none;font-family:Aly}#film p{position:absolute;bottom:26px;left:0;right:0;margin:0 auto;width:max-content;padding:9px 28px 12px;background:#0E2B29;color:#fff;font:700 34px/1.35 Aly;border-radius:4px;box-shadow:0 0 0 3px #fff}#film p:empty,#film time:empty{display:none}#film time{position:absolute;top:84px;right:40px;font:700 46px/1.2 Aly;color:#0E2B29;background:#fff;padding:2px 14px;border-radius:4px;box-shadow:0 0 0 2px #0E2B29}[dir=rtl] #film time{right:auto;left:40px}#film .hand{position:absolute;left:0;top:0;transform:translate(1330px,640px)}#film .hand b{position:absolute;left:18px;top:20px;padding:5px 14px 5px 38px;background:#fff;border:2px solid #0E2B29;border-radius:4px;color:#0E2B29;font:500 17px/1.4 Fira;white-space:nowrap}#film .hand b::before{content:'';position:absolute;left:10px;top:10px;width:19px;height:13px;background:#22857A;border-radius:2px;box-shadow:-5px -4px 0 -4px #22857A}#film section{position:absolute;inset:0;display:grid;place-content:center;justify-items:center;gap:4px;background:#0F4A45;color:#fff;text-align:center}#film section svg{width:104px;height:104px}#film section b{font:780 80px/1.35 Aly}#film section span{font:500 36px/1.5 Aly;color:#C3DDD8}#film section i{font:500 25px/2 Fira;color:#8FCFC4;font-style:normal}[dir=rtl] #film section svg{transform:scaleX(-1)}`
const HAND = '<svg width="26" height="34" viewBox="0 0 26 34"><path d="M2 2v25l6.5-6 4.5 10.500 5-2-4.500-10.500h9z" fill="#fff" stroke="#0E2B29" stroke-width="2.500" stroke-linejoin="round"/></svg>'

const command = (words, cwd) => { const long = process.platform === 'darwin' ? ['-q', '/dev/null', exe, ...words] : ['-qec', [exe, ...words].join(' '), '/dev/null']; try { return execFileSync('/usr/bin/script', long, { cwd, env: { ...process.env, TERM: 'xterm-256color', COLUMNS: '100' }, stdio: ['ignore', 'pipe', 'ignore'] }).toString() } catch (e) { return e.stdout.toString() } }

async function film(lang) {
  const dir = `${work}film-${lang}/`, T = [], say = SAY[lang]; fs.rmSync(dir, { recursive: true, force: true }); fs.mkdirSync(dir, { recursive: true })
  await start(async ({ js, open, shot, cdp, log, down }) => {
    const over = () => js(`(() => { const b = document.createElement('div'); b.id = 'film'; b.innerHTML = ${JSON.stringify(`<p></p><time dir="ltr"></time><div class="hand">${HAND}</div>`)}; document.body.append(b); const s = document.createElement('style'); s.textContent = ${JSON.stringify(STYLE)}; document.head.append(s) })()`)
    const take = async ms => { const f = `${dir}${String(T.length).padStart(3, '0')}.png`; await shot(f); T.push([f, ms]) }, words = key => js(`document.querySelector('#film p').textContent = ${JSON.stringify(key ? say[key] : '')}`)
    const drag = (type, x, y) => cdp('Input.dispatchDragEvent', { type, x, y, data: { items: [], files: [here + 'harbour-map'], dragOperationsMask: 1 } })
    let at = [1330, 640]
    const hand = async (to, step) => { const from = at; for (let i = 1; i <= 9; i++) { const k = i / 9, e = k * k * (3 - 2 * k), [x, y] = [0, 1].map(j => from[j] + (to[j] - from[j]) * e); await js(`document.querySelector('#film .hand').style.transform = 'translate(${x}px,${y}px)'`); await step?.(x, y, i); await take(45) } at = to }

    // 1. The folder comes
    await open(`lang=${lang}&look=light`, W, H, 1.5, true); await over(); await js("document.head.lastChild.textContent += '.result:not(.mine){visibility:hidden}'"); await sleep(1000); await words('ask'); await take(2000)
    await js(`document.querySelector('#film .hand').insertAdjacentHTML('beforeend', '<b dir="ltr">harbour-map</b>')`)
    await hand(lang === 'ar' ? [420, 330] : [830, 330], async (x, y, i) => { if (i === 3) await drag('dragEnter', x, y); if (i >= 3) { await drag('dragOver', x, y); await sleep(40) } }); await take(700)
    // 2. Let go. The clock is the real time between letting go and the answer, measured in the page
    await js(`{ window.clock = null; let from; addEventListener('drop', () => { from = performance.now() }, { capture: true, once: true }); new MutationObserver((l, me) => { if (from && document.querySelector('.result.mine')) { clock = performance.now() - from; document.getAnimations().forEach(a => a.pause()); me.disconnect() } }).observe(document.body, { childList: true, subtree: true }) }`)
    await words(); await js(`document.querySelector('#film .hand b').remove()`); await drag('drop', at[0], at[1])
    for (let i = 0; i < 200 && !(await js('clock')); i++) await sleep(20)
    const ms = await js('clock'); if (!ms) throw new Error('no answer')
    await js(`document.querySelector('.result.mine').scrollIntoView(); document.querySelector('#film time').textContent = '${(ms / 1000).toFixed(2)} s'; document.querySelector('#film .hand').style.opacity = 0`)
    const frames = 16; await js("window.runs = document.getAnimations().filter(a => /run|show/.test(a.animationName)); runs.forEach(a => a.pause()); runs.length")
    for (let i = 0; i <= frames; i++) { await js(`runs.forEach(a => { a.currentTime = ${(i / frames) * 1100} }); new Promise(r => requestAnimationFrame(() => r(1)))`); await take(55) }
    await js('runs.forEach(a => a.finish())'); await words('hang'); await take(2600); await js("document.querySelector('#film time').textContent = ''")
    // 3. What to write instead
    const goal = await js("(() => { const e = [...document.querySelectorAll('.change')].find(e => /domain/.test(e.innerText)); return Math.max(0, e.getBoundingClientRect().top + scrollY - 150) })()"), top = await js('scrollY')
    await words(); for (let i = 1; i <= 10; i++) { const k = i / 10; await js(`scrollTo({ top: ${top + (goal - top) * k * k * (3 - 2 * k)}, behavior: 'instant' })`); await take(45) }
    await words('write'); await take(2600)
    // 4. The patch
    await js(`scrollTo({ top: ${top}, behavior: 'instant' })`); await js("document.querySelector('#film .hand').style.opacity = 1"); await words('patch'); await take(250)
    const [x, y] = await js("(() => { const r = document.querySelector('.act.first').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2 + 4] })()"); await hand([x, y]); await take(350)
    for (const type of ['mousePressed', 'mouseReleased']) await cdp('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 })
    for (let i = 0; i < 100 && !fs.readdirSync(down).some(f => f.endsWith('.patch')); i++) await sleep(50)
    await take(500); const patch = fs.readdirSync(down).find(f => f.endsWith('.patch')); if (log.length) throw new Error(log.join(' | '))
    // 5. The same project after the patch, in the terminal: what the command really says
    const copy = work + 'film-map'; fs.rmSync(copy, { recursive: true, force: true }); fs.cpSync(here + 'harbour-map', copy, { recursive: true }); execFileSync('/usr/bin/patch', ['-p1', '-s', '-i', `${down}/${patch}`], { cwd: copy })
    const out = lines(command(['upgrade', '6'], copy)), typed = [`git apply ${patch}`, `${NAME} upgrade 6`]
    fs.writeFileSync(work + 'film.html', `<!DOCTYPE html><html dir="${lang === 'ar' ? 'rtl' : 'ltr'}"><meta charset="utf-8"><style>@font-face{font-family:Aly;src:url(../../page/fonts/alyamama-latin.woff2);font-weight:100 900}@font-face{font-family:Aly;src:url(../../page/fonts/alyamama-arabic.woff2);font-weight:100 900;unicode-range:U+600-6FF,U+FB50-FEFF}${LOOK}main{width:${W}px;height:${H}px;display:flex;flex-direction:column;justify-content:flex-start;overflow:hidden;font-size:19.5px;padding:28px 44px}pre{width:101ch}pre.end{position:absolute;bottom:112px}</style><main dir="ltr"><pre></pre></main>`)
    await open('', W, H, 1.5, false, 'target/work/film.html'); await over(); await js("document.querySelector('#film .hand').remove()")
    const put = html => js(`document.querySelector('pre').innerHTML = ${JSON.stringify(html)}`), dollar = '<b>$ </b>'; let before = dollar
    for (const t of typed) { for (let i = 4; i < t.length + 4; i += 4) { await put(before + '<b>' + t.slice(0, i) + '</b>'); await take(40) } await take(250); before += '<b>' + t + '</b>\n' + (t === typed[1] ? '' : dollar) }
    await put(before + '\n' + out.join('\n')); await js(`(() => { const p = document.querySelector('pre'); if (p.offsetHeight > ${H - 150}) p.className = 'end' })()`); await words('left'); await take(3600)
    // 6. The name
    await js(`document.getElementById('film').innerHTML = ${JSON.stringify(`<section>${SIGN}<b>${lang === 'ar' ? NAME_AR : NAME}</b><span>${say.end}</span><span>${say.up}</span><i dir="ltr">${OWNER.toLowerCase()}.github.io/${NAME}</i></section>`)}`); await take(2600)
    console.log(`     from letting go to the answer: ${Math.round(ms)} ms`)
  })
  const to = `${here}film/film-${lang}.gif`; fs.writeFileSync(to, gif(T)); console.log(`film/film-${lang}.gif`, (fs.statSync(to).size / 1e6).toFixed(2), 'MB,', T.length, 'pictures,', T.reduce((s, t) => s + t[1], 0) / 1000, 's')
  if (process.platform === 'darwin') { fs.writeFileSync(dir + 'list.txt', T.map(t => t[1] + ' ' + t[0]).join('\n')); execFileSync('swiftc', ['-O', '-suppress-warnings', here + 'film/mp4.swift', '-o', work + 'mp4']); console.log(execFileSync(work + 'mp4', [dir + 'list.txt', `${here}dist/film-${lang}.mp4`], { encoding: 'utf8' }).trim()) }
  if (!process.env.KEEP) fs.rmSync(dir, { recursive: true, force: true })
}
for (const l of process.argv[2] ? [process.argv[2]] : ['en', 'ar']) await film(l)
