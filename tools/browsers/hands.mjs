// The same hands for every browser: BROWSER=firefox, webkit, chromium or msedge through Playwright (only on GitHub), without BROWSER the Chrome of this computer.
import fs from 'node:fs'
import path from 'node:path'
import { createRequire } from 'node:module'
import { here, sleep, start, work } from '../chrome.mjs'

const kind = process.env.BROWSER
/** run gets: goto(url, {w, h, dark, lang}), js(expression), click(selector), type(selector, text), choose(selector of the button, path), paste(selector, text), download(selector) -> path, shot(file), log, net */
// GitHub itself is not asked: the project "invented/harbour-map" is the folder harbour-map, every other one is not there.
const walk = d => fs.readdirSync(here + d, { withFileTypes: true }).flatMap(e => e.isDirectory() ? walk(`${d}/${e.name}`) : [`${d}/${e.name}`]), HEAD = { 'access-control-allow-origin': '*' }
function github(url) {
  const u = new URL(url), l = u.pathname.split('/').map(decodeURIComponent)
  if (!u.pathname.includes('/invented/harbour-map/')) return [404, '{}']
  if (u.host === 'api.github.com') return [200, JSON.stringify({ truncated: false, tree: walk('harbour-map').map(p => ({ path: p.slice(12), type: 'blob', mode: '100644' })) })]
  return [200, fs.readFileSync(here + 'harbour-map/' + l.slice(4).join('/'), 'utf8')]
}
export const browser = run => kind ? playwright(run) : chrome(run)

async function playwright(run) {
  const pw = createRequire(here + 'tools/browsers/package.json')('playwright')
  const b = await (kind === 'msedge' ? pw.chromium : pw[kind]).launch({ channel: kind === 'msedge' ? 'msedge' : undefined })
  try {
    const log = [], net = [], c = await b.newContext({ acceptDownloads: true, reducedMotion: 'reduce', locale: 'en-US' }), page = await c.newPage()
    page.on('console', m => { if (m.type() === 'error') log.push(m.text()) }); page.on('pageerror', e => log.push(String(e.stack || e))); page.on('request', r => { if (/^https?:/.test(r.url())) net.push(r.url()) })
    await c.route(/^https:\/\/(api\.github|raw\.githubusercontent)\.com\//, r => { const [status, body] = github(r.request().url()); return r.fulfill({ status, body, headers: HEAD }) })
    return await run({
      version: b.version(), log, net, js: e => page.evaluate(e), click: s => page.click(s), type: (s, t) => page.fill(s, t), shot: file => page.screenshot({ path: file, fullPage: true }),
      async goto(url, { w, h, dark }) { await page.setViewportSize({ width: w, height: h }); await page.emulateMedia({ colorScheme: dark ? 'dark' : 'light', reducedMotion: 'reduce' }); await page.goto(url) },
      async choose(s, file) { const [f] = await Promise.all([page.waitForEvent('filechooser', { timeout: 15000 }), page.click(s)]); await f.setFiles(file) },
      async paste(s, text) { // a real copy and a real paste with the keys
        await page.evaluate(t => { const a = document.createElement('textarea'); a.id = 'copyfrom'; a.value = t; a.style.cssText = 'position:fixed;top:0;left:0'; document.body.append(a); a.focus(); a.select() }, text)
        await page.keyboard.press('ControlOrMeta+c'); await page.evaluate(() => document.getElementById('copyfrom').remove()); await page.focus(s); await page.keyboard.press('ControlOrMeta+v')
      },
      async download(s) { const [d] = await Promise.all([page.waitForEvent('download', { timeout: 15000 }), page.click(s)]), to = path.join(work, kind + '-' + d.suggestedFilename()); await d.saveAs(to); return to },
    })
  } finally { await b.close() }
}
const chrome = run => start(async ({ on, js, cdp, log, net, down }) => {
  const click = async s => { const [x, y] = await js(`(() => { const e = document.querySelector(${JSON.stringify(s)}); e.scrollIntoView({ block: 'center' }); const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2] })()`); for (const type of ['mousePressed', 'mouseReleased']) await cdp('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 }); await sleep(120) }
  await cdp('Fetch.enable', { patterns: [{ urlPattern: 'https://api.github.com/*' }, { urlPattern: 'https://raw.githubusercontent.com/*' }] })
  on('Fetch.requestPaused', ({ requestId, request }) => { const [responseCode, body] = github(request.url); cdp('Fetch.fulfillRequest', { requestId, responseCode, responseHeaders: Object.entries(HEAD).map(([name, value]) => ({ name, value })), body: Buffer.from(body).toString('base64') }) })
  return run({
    version: (await cdp('Browser.getVersion').catch(() => ({}))).product ?? 'Chrome', log, net, js, click,
    async goto(url, { w, h, dark }) {
      await cdp('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false }); await cdp('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-reduced-motion', value: 'reduce' }, { name: 'prefers-color-scheme', value: dark ? 'dark' : 'light' }] })
      await cdp('Page.navigate', { url: 'about:blank' }); await cdp('Page.navigate', { url }); for (let i = 0; i < 200; i++) { await sleep(40); if (await js('location.href !== "about:blank" && document.readyState === "complete"').catch(() => false)) return }
    },
    async type(s, text) { await click(s); await js(`document.querySelector(${JSON.stringify(s)}).select()`); await cdp('Input.insertText', { text }) },
    async choose(s, file) {
      await cdp('Page.setInterceptFileChooserDialog', { enabled: true }); const asked = await new Promise(async done => { on('Page.fileChooserOpened', done); await click(s) })
      await cdp('DOM.setFileInputFiles', { backendNodeId: asked.backendNodeId, files: [file] }); await cdp('Page.setInterceptFileChooserDialog', { enabled: false })
    },
    // The clipboard of this computer belongs to its owner, so here the text is put in and only the event is made.
    async paste(s, text) { await click(s); await cdp('Input.insertText', { text }); await js(`document.querySelector(${JSON.stringify(s)}).dispatchEvent(new Event('paste', { bubbles: false }))`) },
    async download(s) { const old = new Set(fs.readdirSync(down)); await click(s); for (let i = 0; i < 200; i++) { const f = fs.readdirSync(down).find(f => !old.has(f) && !f.endsWith('.crdownload')); if (f) { await sleep(60); fs.renameSync(path.join(down, f), path.join(work, f)); return path.join(work, f) } await sleep(50) } throw new Error('no download') },
    async shot(file) { const { data } = await cdp('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true }); fs.writeFileSync(file, Buffer.from(data, 'base64')) },
  })
})
