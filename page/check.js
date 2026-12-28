// The page's side of the engine: takes files, asks the questions, gives back a state for page.js. One project at a time.
'use strict'
const Check = (() => {
  let engine, runs = false, line = Promise.resolve(), have = null, newest = VERSIONS[0]
  const say = (key, w = {}) => ({ view: 'say', key, with: w }), unzip = b64 => Uint8Array.from(atob(b64), c => c.charCodeAt(0))
  const start = () => engine ??= startEngine({ module: unzip(PARTS.module), worker: PARTS.worker, lists: unzip(PARTS.lists).buffer, facts: PARTS.facts.map(f => new TextEncoder().encode(f).buffer) })
  const next = f => { const p = line.then(f).catch(e => { console.error(e); have = null; return say(runs ? 'crash' : 'browser') }); line = p; return p } // one after the other, so that two answers never mix
  const wrong = e => e && (have = null, e.code === 'memory' ? say('memory') : e.code === 'zip' ? say('zip') : say('crash'))
  async function load(p) { if (have === p) return null; await start().ready; runs = true; await engine.forget(); have = p; const a = await engine.add(p.files); return wrong(a.error) }
  async function ask(p, { from = '', to = newest } = {}) {
    const bad = await load(p); if (bad) return bad
    const files = await engine.ask({ do: 'files' }); if (files.error) return wrong(files.error); if (!files.paths.length) return files.not_read.length ? say('unread', { list: files.not_read.slice(0, 6).join(', ') }) : say('none', { n: p.seen })
    const q = { do: 'upgrade', to, from }, en = await engine.ask({ ...q, lang: 'en' }), ms = engine.last.ms; if (en.error) return wrong(en.error)
    const late = !from && en.roots.map(r => r.version).filter(v => v && Answer.less(v, newest) > 0); if (late && late.length === en.roots.length) return { ...say('new', { version: late[0], newest }), project: p }
    const other = en.not_checked.filter(r => r.code === 'skip_other_provider'); if (!en.counts.names_checked && other.length && other.length === en.not_checked.length) return say('other', { list: other.flatMap(r => r.items).join(', ') })
    const ar = await engine.ask({ ...q, lang: 'ar' }), patch = await engine.ask({ ...q, do: 'patch', with_update: true }), some = patch.changed_now && patch.changed_now < patch.changed, today = some ? await engine.ask({ ...q, do: 'patch' }) : null, range = await engine.ask({ do: 'range', version: from }); for (const x of [ar, patch, today, range]) if (x?.error) return wrong(x.error)
    return { ...Answer.result({ en, ar, patch, today, range, files, ms: p.sample ? null : ms, project: p.name, sample: p.sample }), source: p, typed: p.typed, folder: p.folder }
  }
  const sample = { name: PARTS.sample?.name, files: PARTS.sample?.files, seen: PARTS.sample?.files.length, sample: true }
  return {
    start, run: (p, o) => next(() => ask(p, o)), again: (r, o) => next(() => ask(r.sample ? sample : r.source, o)),
    life: name => next(async () => { await start().ready; runs = true; const m = name.match(/^(?:(data|resource|ephemeral)\.)?(.*)$/), q = { do: 'history', name: m[2], in: m[1] || '' }, en = await engine.ask({ ...q, lang: 'en' }); if (en.error) return { view: 'nolife', name, near: en.error.text.match(/Did you mean (\S+)\?/)?.[1] }; return Answer.life(en, await engine.ask({ ...q, lang: 'ar' })) }),
  }
})()
