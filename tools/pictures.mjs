// Pictures of the real page for the first pages on GitHub: node tools/pictures.mjs [FOLDER]      (after build.sh)
// The result of the invented project harbour-map: two languages, light and dark.
import { start, sleep, here } from './chrome.mjs'; import fs from 'node:fs'
const out = process.argv[2] ?? here + 'github'; fs.mkdirSync(out, { recursive: true })
await start(async ({ open, js, cdp }) => {
  for (const lang of ['en', 'ar']) for (const look of ['light', 'dark']) {
    await open(`lang=${lang}&look=${look}`, 1300, 900, 1.5); await sleep(300)
    const clip = await js("(() => { const a = document.querySelector('.result').getBoundingClientRect(), b = document.querySelector('.wires').getBoundingClientRect(); return { x: 0, y: Math.max(0, a.top + scrollY - 14), width: innerWidth, height: b.bottom - a.top + 16, scale: 1 } })()")
    const { data } = await cdp('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true, clip }); fs.writeFileSync(`${out}/result-${lang}-${look}.png`, Buffer.from(data, 'base64')); console.log(`result-${lang}-${look}.png`, Math.round(clip.width), 'x', Math.round(clip.height))
  }
})
