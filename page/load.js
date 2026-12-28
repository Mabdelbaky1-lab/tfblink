// Gets the files of a project. drop(), files() and paste() of code never ask the network for anything. link() asks only the two addresses of GitHub
// below, part() only for files that belong to this page. This is the only file with a call to the network, and the rule at the top of the page
// (connect-src) allows nothing else.
'use strict'
const Load = (() => {
  const MAX = 800, API = 'https://api.github.com/repos/', RAW = 'https://raw.githubusercontent.com/'
  let stop = null, turn = 0
  const say = (key, w) => ({ view: 'say', key, with: w }), wanted = p => mayBeCode(p) && !/\.zip$/i.test(p) && !p.split('/').some((_, i, l) => i && isSkipped(l.slice(0, i).join('/')))
  const plainPath = p => { try { return decodeURIComponent(p) } catch { return p } }
  // One folder around everything is no part of the project: the paths begin inside of it, so that a patch fits there.
  function inside(list) { const top = list[0]?.path.split('/')[0]; return list.length && list.every(f => f.path.startsWith(top + '/')) ? { name: top, files: list.map(f => ({ ...f, path: f.path.slice(top.length + 1) })) } : { name: list.length === 1 ? top.replace(/\.zip$/i, '') : '', files: list } }
  async function local(list, seen, tell, hides) { const p = inside(list), mine = turn; if (!list.length) return tell(say('none', { n: seen })); const r = await patient(Check.run({ ...p, name: p.name || TEXTS[lang]['res.files'], seen, folder: !list.some(f => /\.zip$/i.test(f.path)), hides }), tell, seen); if (mine === turn) tell(r) }
  function begin(tell) { const mine = ++turn; stop?.abort(); let done = false; return { ok: () => mine === turn, end: () => { done = true }, count: n => { if (!done && mine === turn) tell({ view: 'busy', key: 'read', with: { n } }) } } }
  // On a slow line the first question waits for the lists, and a large folder takes a moment on a phone: after a quarter of a second the page says so.
  const patient = async (answer, tell, n) => { const mine = turn, clock = setTimeout(() => mine === turn && (n || !Check.there()) && tell({ view: 'busy', key: Check.there() ? 'read' : 'lists', with: { n } }), 250); try { return await answer } finally { clearTimeout(clock) } }
  async function drop(data, tell) { const b = begin(tell); let last = performance.now(); const list = await readDrop(data, n => { if (performance.now() - last > 200) { last = performance.now(); b.count(n) } }); b.end(); if (b.ok()) await local(list, list.seen, tell, list.hides) }
  async function files(chosen, tell) { begin(tell).end(); await local(readInput(chosen), chosen.length, tell) }

  // Text from the one field. It says at once what it was; code and messages are answered here, a link only when somebody asked for it.
  async function paste(typed, tell) {
    const p = Paste.read(typed), back = r => tell({ ...r, typed })
    if (p.kind === 'link') return link(typed, tell)
    if (p.kind === 'empty' || p.kind === 'name') return
    begin(tell).end(); const mine = turn, only = r => { if (mine === turn) back(r) }
    if (p.kind === 'strange') return only(say('message')); if (p.kind === 'other') return only(say('text', { code: 'resource "aws_eip" "nat" {' })); if (typed.length > LARGEST) return only(say('unread', { list: TEXTS[lang]['paste.name'] }))
    if (p.kind === 'message') return only(await patient(Check.why(p.errors), back))
    only(await patient(Check.run({ name: '', piece: p.text, typed, seen: 1, files: p.json ? [{ path: 'piece.tf.json', text: p.text }, { path: 'piece.tf', text: '' }] : [{ path: 'piece.tf', text: p.text }] }), back)) // the empty one says to the engine: only a piece
  }
  // The engine, the lists and the hints: inside the page (one file for working offline), or beside it (on the web).
  const parts = new Map(), part = p => { if (!parts.has(p)) { const l = p.at ? fetch(p.at).then(r => { if (!r.ok) throw Error(r.status); return r.arrayBuffer() }).catch(e => { parts.delete(p); throw Object.assign(Error('part ' + p.at + ': ' + e.message), { part: true }) }) : Promise.resolve(p.text !== undefined ? new TextEncoder().encode(p.text).buffer : Uint8Array.from(atob(p.inside), c => c.charCodeAt(0)).buffer); l.catch(() => { }); parts.set(p, l) } return parts.get(p) }

  async function link(typed, tell, asked = {}) {
    const ask = (u, o) => fetch(u, { ...o, credentials: 'omit', referrerPolicy: 'no-referrer' })
    begin(tell).end(); const mine = turn, back = r => { if (mine === turn) tell({ ...r, typed }) }
    const m = Paste.read(typed).link?.match(/^(?:https?:\/\/)?(?:www\.)?github\.com\/([\w.-]+)\/([\w.-]+?)(?:\.git)?(?:\/([^?#]*?))?\/?(?:[?#].*)?$/); if (!m) return back(say('site'))
    // A branch or folder, a pull request, one change; every other page of a project (issues, releases, ...) means the project itself.
    const [, at, pull, sha] = (m[3] || '').match(/^(?:(?:tree|blob)\/(.+)|pull\/(\d+)(?:\/.*)?|commit\/([0-9a-f]{7,40}))$/) || []
    const own = stop = new AbortController(), address = `github.com/${m[1]}/${m[2]}${at ? '/tree/' + at : pull ? '/pull/' + pull : sha ? '/commit/' + sha : ''}`, [, who, what] = m, parts = at ? plainPath(at).split('/') : [], ways = pull ? [[`pull/${pull}/head`, '']] : sha ? [[sha, '']] : parts.length ? parts.slice(0, 3).map((_, i) => [parts.slice(0, i + 1).join('/'), parts.slice(i + 1).join('/')]) : [['HEAD', '']]
    const get = async u => { const r = await ask(u, { signal: own.signal }); if (r.status === 403 || r.status === 429) { const s = +r.headers.get('x-ratelimit-reset'); throw s && r.headers.get('x-ratelimit-remaining') === '0' ? say('limit', { time: new Date(s * 1000).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' }) }) : say('wait') } if (!r.ok && r.status !== 404) throw say('wait'); return r }
    try {
      back({ view: 'busy', key: 'list', with: {}, part: 0 }); let tree, ref, folder
      for ([ref, folder] of ways) { const r = await get(`${API}${who}/${what}/git/trees/${encodeURIComponent(ref)}?recursive=1`); if (r.ok) { tree = await r.json(); break } } // a name of a branch can hold a slash
      if (!tree) return back(say('link')); if (tree.truncated) return back(say('huge'))
      const all = new Map(tree.tree.filter(f => f.type === 'blob').map(f => [f.path, f])); if (all.has(folder)) folder = folder.split('/').slice(0, -1).join('/') // a link to one file means its folder
      const dirOf = p => p.split('/').slice(0, -1).join('/'), isLink = p => all.get(p).mode === '120000', within = (p, d) => !d || p.startsWith(d + '/'), skipped = p => dirOf(p).split('/').some((_, i, l) => isSkipped(l.slice(0, i + 1).join('/')))
      const from = (dir, way) => { const l = dir ? dir.split('/') : []; for (const x of way.split('/')) if (x === '..') { if (!l.length) return null; l.pop() } else if (x && x !== '.') l.push(x); return l.join('/') } // null: it leads out of the project
      const list = new Set(), todo = [], out = [], put = (path, src = path) => { if (!list.has(path)) { list.add(path); todo.push({ path, src }) } }, left = path => { if (!list.has(path)) { list.add(path); out.push({ path, left: 'link' }) } }
      const read = async p => { const r = await get(`${RAW}${who}/${what}/${ref.split('/').map(encodeURIComponent).join('/')}/${p.split('/').map(encodeURIComponent).join('/')}`); if (!r.ok) throw say('wait'); return r.text() }
      // Links inside the project are followed, as Terraform does it: to a file or to a folder. Every other one is named in the answer.
      async function follow(p) {
        const to = await read(p).then(t => t.trim().startsWith('/') ? null : from(dirOf(p), t.trim())), files = to === null ? [] : [...all.keys()].filter(q => within(q, to) && q !== to)
        if (to && all.has(to)) { if (!isLink(to)) { if (wanted(p)) put(p, to) } else left(p) }
        else if (!files.length || within(p, to)) left(p) // to nothing, out of the project, or in a circle
        else for (const q of files) { const path = p + q.slice(to.length); if (isLink(q)) { if (!/\.\w+$/.test(q) || wanted(q)) left(path) } else if (wanted(q)) put(path, q) }
      }
      const take = async test => { const links = []; for (const p of all.keys()) if (test(p) && !skipped(p)) isLink(p) ? links.push(p) : wanted(p) && put(p); links.slice(200).forEach(left); links.length = Math.min(links.length, 200); while (links.length) await Promise.all(links.splice(0, 8).map(follow)) }
      await take(p => within(p, folder))
      const one = async () => { for (let f; (f = todo.shift());) { const text = await read(f.src); out.push({ path: f.path, text })
        if (folder) for (const s of text.matchAll(/\bsource\s*=\s*"(\.{1,2}\/[^"]*)"/g)) { const d = from(dirOf(f.path), s[1]); if (d !== null) await take(q => dirOf(q) === d) } // folders that this one calls
        if (list.size > MAX) throw say('big', { n: list.size, max: MAX }); if (own.signal.aborted) return; const n = list.size - todo.length; back({ view: 'busy', key: 'load', with: { n, all: list.size }, part: n / list.size }) } }
      if (list.size > MAX) return back(say('big', { n: list.size, max: MAX })); if (!list.size) return back(say('none', { n: all.size }))
      while (todo.length) await Promise.all(Array.from({ length: 8 }, one))
      const r = await Check.run({ name: what + (folder ? '/' + folder : pull ? '/pull/' + pull : ''), typed, link: address, seen: all.size, files: out.sort((a, b) => a.path < b.path ? -1 : 1) }, asked); back({ ...r, asked })
    } catch (e) { own.abort(); if (e.view) back(e); else if (e.name === 'AbortError') { if (mine === turn) tell({ ...STATES.start, typed }) } else back(say('offline')) } finally { if (stop === own) stop = null }
  }
  return { drop, files, link, paste, part, patient, stop: () => stop?.abort() }
})()
