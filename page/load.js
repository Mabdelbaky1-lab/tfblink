// Gets the files of a project. drop() and files() never ask the network for anything. link() asks only the two addresses of GitHub below, and this
// is the only file with a call to the network. The rule at the top of the page (connect-src) allows nothing else.
'use strict'
const Load = (() => {
  const MAX = 800, API = 'https://api.github.com/repos/', RAW = 'https://raw.githubusercontent.com/'
  let stop = null, turn = 0
  const say = (key, w) => ({ view: 'say', key, with: w }), wanted = p => mayBeCode(p) && !/\.zip$/i.test(p) && !p.split('/').some((_, i, l) => i && isSkipped(l.slice(0, i).join('/')))
  // One folder around everything is no part of the project: the paths begin inside of it, so that a patch fits there.
  function inside(list) { const top = list[0]?.path.split('/')[0]; return list.length && list.every(f => f.path.startsWith(top + '/')) ? { name: top, files: list.map(f => ({ ...f, path: f.path.slice(top.length + 1) })) } : { name: list.length === 1 ? top.replace(/\.zip$/i, '') : '', files: list } }
  async function local(list, seen, tell) { const p = inside(list), mine = turn; if (!list.length) return tell(say('none', { n: seen })); const r = await Check.run({ ...p, name: p.name || TEXTS[lang]['res.files'], seen, folder: !list.some(f => /\.zip$/i.test(f.path)) }); if (mine === turn) tell(r) }
  function begin(tell) { const mine = ++turn; stop?.abort(); let done = false; return { ok: () => mine === turn, end: () => { done = true }, count: n => { if (!done && mine === turn) tell({ view: 'busy', key: 'read', with: { n } }) } } }
  async function drop(data, tell) { const b = begin(tell); let last = performance.now(); const list = await readDrop(data, n => { if (performance.now() - last > 200) { last = performance.now(); b.count(n) } }); b.end(); if (b.ok()) await local(list, list.seen, tell) }
  async function files(chosen, tell) { begin(tell).end(); await local(readInput(chosen), chosen.length, tell) }

  async function link(typed, tell, ask = (u, o) => fetch(u, { ...o, credentials: 'omit', referrerPolicy: 'no-referrer' })) {
    begin(tell).end(); const mine = turn, back = r => { if (mine === turn) tell({ ...r, typed }) }
    const m = typed.trim().match(/^(?:https?:\/\/)?(?:www\.)?github\.com\/([\w.-]+)\/([\w.-]+?)(?:\.git)?(?:\/(?:tree|blob)\/([^?#]+?))?\/?(?:[?#].*)?$/); if (!m) return back(say('site'))
    const own = stop = new AbortController(), [, who, what, rest = ''] = m, parts = rest ? decodeURIComponent(rest).split('/') : [], ways = parts.length ? parts.slice(0, 3).map((_, i) => [parts.slice(0, i + 1).join('/'), parts.slice(i + 1).join('/')]) : [['HEAD', '']]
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
      const r = await Check.run({ name: what + (folder ? '/' + folder : ''), typed, seen: all.size, files: out.sort((a, b) => a.path < b.path ? -1 : 1) }); back(r)
    } catch (e) { own.abort(); if (e.view) back(e); else if (e.name === 'AbortError') { if (mine === turn) tell(STATES.start) } else back(say('offline')) } finally { if (stop === own) stop = null }
  }
  return { drop, files, link, stop: () => stop?.abort() }
})()
