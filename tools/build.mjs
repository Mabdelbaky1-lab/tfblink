// Makes the page as one file: node tools/build.mjs OUT.html [--release]      after web/build.sh; build.sh at the top does both
// Stops when a text is missing, twice, unused, or has other holes in the other language.
import { readFileSync, writeFileSync, readdirSync, statSync } from 'node:fs'; import { createHash } from 'node:crypto'; import { createRequire } from 'node:module'; import { execFileSync } from 'node:child_process'
const here = new URL('..', import.meta.url).pathname, read = p => readFileSync(here + p, 'utf8'), b64 = p => readFileSync(here + p).toString('base64'), TRIAL = !process.argv.includes('--release'), require = createRequire(import.meta.url)
// texts
const parse = s => { const rows = []; let r = [''], q = false; for (let i = 0; i < s.length; i++) { const c = s[i]; if (q) { if (c === '"') { if (s[i + 1] === '"') { r[r.length - 1] += '"'; i++ } else q = false } else r[r.length - 1] += c } else if (c === '"') q = true; else if (c === ',') r.push(''); else if (c === '\n') { rows.push(r); r = [''] } else r[r.length - 1] += c } return rows }
const code = ['page.js', 'load.js', 'check.js', 'answer.js'].map(f => read('page/' + f)).join('\n'), made = [/^g\./, /^row\./, /^busy\./, /^err\./, /^chg\./, /^trial\.(in|not)$/, /^setup\.(ci|agent|cli)\./, /^item\.patch\./, /^link\.line$/]
const en = {}, ar = {}, bad = [], holes = s => [...new Set(s.match(/\{\w+\}/g) ?? [])].sort().join()
for (const [k, e, a, w] of parse(read('page/texts.csv')).slice(1)) { if (k in ar) bad.push('twice: ' + k); if (!e && !/\.(two|few|many)$/.test(k)) bad.push('no English: ' + k); if (!a || !w) bad.push('empty: ' + k); if (!/\.(one|two|few|many|other)$/.test(k) && holes(e) !== holes(a)) bad.push('other holes: ' + k); if (/[\u0660-\u0669]/.test(a)) bad.push('other digits: ' + k); if (!code.includes(`'${k}'`) && !code.includes(`'${k.replace(/\.(one|two|few|many|other)$/, '')}'`) && !made.some(m => m.test(k))) bad.push('unused: ' + k); if (e) en[k] = e; ar[k] = a }
for (const m of code.matchAll(/\b(?:t|plain|word)\('([\w.]+)'/g)) if (!(m[1] in en) && !(m[1] + '.other' in en) && !m[1].endsWith('.')) bad.push('no text: ' + m[1])
for (const m of code.matchAll(/say\('(\w+)'/g)) for (const x of ['h', 'p']) if (!(`err.${m[1]}.${x}` in en)) bad.push(`no text: err.${m[1]}.${x}`)
if (!TRIAL && read('target/web/kind').trim() !== 'real') bad.push('the module is only a trial (web/build.sh), no release can be made of it')
if (bad.length) { console.error(bad.join('\n')); process.exit(1) }
// the engine, asked once for the sample, the versions and the types
const { instance } = await WebAssembly.instantiate(readFileSync(here + 'target/web/engine.wasm'), {}), x = instance.exports, put = (...l) => { const at = Number(x.room(l.reduce((n, p) => n + p.length, 0))); let to = at; for (const p of l) { new Uint8Array(x.memory.buffer).set(p, to); to += p.length } }, enc = s => new TextEncoder().encode(s)
const q = o => { put(enc(JSON.stringify(o))); const n = x.ask(); return JSON.parse(new TextDecoder().decode(new Uint8Array(x.memory.buffer, Number(x.answer()), n))) }
put(readFileSync(here + 'data/lists.bin.gz')); if (!x.take_lists()) throw Error('lists'); const facts = ['replacements', 'hints'].map(f => JSON.stringify(JSON.parse(read(`data/${f}.json`)))); for (const f of facts) { put(enc(f)); if (!x.take_facts()) throw Error('facts') }
const root = here + 'harbour-map/', files = [], walk = d => { for (const n of readdirSync(root + d).sort()) statSync(root + d + n).isDirectory() ? walk(d + n + '/') : /\.tf$|\.lock\.hcl$/.test(n) && files.push({ path: d + n, text: readFileSync(root + d + n, 'utf8') }) }; walk('')
for (const f of files) { const p = enc(f.path); put(p, enc(f.text)); if (!x.take_file(p.length)) throw Error(f.path) }
const Answer = require(here + 'page/answer.js'), versions = q({ do: 'versions' }), up = { do: 'upgrade', to: versions.lists.newest, from: '' }
const start = Answer.result({ en: q({ ...up, lang: 'en' }), ar: q({ ...up, lang: 'ar' }), patch: q({ ...up, do: 'patch', with_update: true }), today: q({ ...up, do: 'patch' }), range: q({ do: 'range' }), files: q({ do: 'files' }), ms: null, project: 'harbour-map', sample: true })
const life = Answer.life(q({ do: 'history', name: 'aws_instance', lang: 'en' }), q({ do: 'history', name: 'aws_instance', lang: 'ar' })), types = q({ do: 'types' })
const PARTS = { trial: TRIAL, module: b64('target/web/engine.wasm'), worker: read('web/worker.js'), lists: b64('data/lists.bin.gz'), facts, versions: versions.versions, types, sample: { name: 'harbour-map', files } }
const js = o => JSON.stringify(o).replaceAll('<', '\\u003c').replaceAll('\u2028', '\\u2028').replaceAll('\u2029', '\\u2029')
const scripts = [`const TEXTS = ${js({ en, ar })}, PARTS = ${js(PARTS)}, VERSIONS = ${js(versions.versions.map(v => v.version).reverse())}, STATES = ${js({ start, life })};\nSTATES.start.sample = true`, ...['web/engine.js', 'page/answer.js', 'page/check.js', 'page/load.js', 'page/card.js', 'page/page.js'].map(read)].map(s => s.replace(/<\/(?=script)/gi, '<\\/'))
const css = read('page/look.css').replace(/url\((fonts\/[\w.-]+)\)/g, (_, f) => `url(data:font/woff2;base64,${b64('page/' + f)})`), hash = s => `'sha256-${createHash('sha256').update(s).digest('base64')}'`
let html = read('page/index.html'); const set = (a, b) => { if (!html.includes(a)) throw Error('not in the page: ' + a); html = html.replace(a, () => b) }
set('CSP', `default-src 'none'; script-src ${scripts.map(hash).join(' ')} 'wasm-unsafe-eval'; worker-src blob:; style-src 'unsafe-inline'; font-src data:; img-src data: blob:; connect-src https://api.github.com https://raw.githubusercontent.com; form-action 'none'; base-uri 'none'`)
set('ICON', 'data:image/svg+xml;base64,' + b64('page/sign.svg')); set('/*CSS*/', css); set('<!--SCRIPTS-->', scripts.map(s => `<script>${s}</script>`).join('\n'))
writeFileSync(process.argv[2], html); console.log(Object.keys(ar).length, 'texts;', process.argv[2], Buffer.byteLength(html), 'bytes')
