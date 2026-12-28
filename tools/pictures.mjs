// All still pictures, from the real page and the real command:   node tools/pictures.mjs [result] [link] [terminal]      after build.sh
//   github/result-LANG-LOOK.png     the invented project harbour-map: two languages, light and dark
//   github/link-LANG.png            1200 x 630: what others see when somebody sends the address
//   github/terminal.png             the command on the same project, as it is on the screen
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import { here, sleep, start, work } from './chrome.mjs'
import { screen } from './terminal.mjs'

const name = fs.readFileSync(here + 'NAME', 'utf8').split('\n')[0], out = here + 'github/', want = process.argv.slice(2), on = what => !want.length || want.includes(what)
const save = (file, data) => { fs.writeFileSync(out + file, Buffer.from(data, 'base64')); console.log(file, fs.statSync(out + file).size, 'bytes') }
await start(async ({ open, js, cdp }) => {
  const photo = async (clip, scale = 1) => (await cdp('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true, clip: { scale, ...clip } })).data
  if (on('result')) for (const lang of ['en', 'ar']) for (const look of ['light', 'dark']) {
    await open(`lang=${lang}&look=${look}`, 1300, 900, 1.5); await sleep(300)
    save(`result-${lang}-${look}.png`, await photo(await js("(() => { const a = document.querySelector('.result').getBoundingClientRect(), b = document.querySelector('.wires').getBoundingClientRect(); return { x: 0, y: Math.max(0, a.top + scrollY - 14), width: innerWidth, height: b.bottom - a.top + 16 } })()")))
  }
  if (on('link')) for (const lang of ['en', 'ar']) {
    await open(`lang=${lang}&look=light`, 1200, 900); await js('document.fonts.ready.then(() => 1)')
    save(`link-${lang}.png`, await js("(() => { const c = document.createElement('canvas'); c.width = 1200; c.height = 630; const d = cardData(STATES.start, false); d.head = word('ask.h1'); d.who = ''; d.way = plain('link.line'); d.foot = ''; Card.draw(c, d); return c.toDataURL('image/png').split(',')[1] })()"))
  }
  if (on('terminal')) {
    fs.writeFileSync(work + 'terminal.html', screen([{ typed: `${name} upgrade 6`, ...run(['upgrade', '6']) }])); await open('', 1100, 800, 1.5, false, 'target/work/terminal.html')
    save('terminal.png', await photo(await js("(() => { const r = document.querySelector('main').getBoundingClientRect(); return { x: 0, y: 0, width: r.width, height: r.height } })()")))
  }
})
/** The command as if a person had typed it: with a real terminal behind it, so with its colours. */
function run(words) {
  const exe = here + 'dist/' + name, long = process.platform === 'darwin' ? ['-q', '/dev/null', exe, ...words] : ['-qec', [exe, ...words].join(' '), '/dev/null'], env = { ...process.env, TERM: 'xterm-256color', COLUMNS: '100' }; delete env.NO_COLOR
  try { return { text: execFileSync('/usr/bin/script', long, { cwd: here + 'harbour-map', env, stdio: ['ignore', 'pipe', 'ignore'] }).toString() } } catch (e) { return { text: e.stdout.toString() } }
}
