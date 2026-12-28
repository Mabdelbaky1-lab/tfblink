// The page's side of the engine: takes files, asks the questions, gives back a state for page.js. One project at a time.
'use strict'
const Check = (() => {
  let engine, runs = false, there = false, line = Promise.resolve(), have = null, newest = VERSIONS[0]
  const say = (key, w = {}) => ({ view: 'say', key, with: w }); let notes
  const start = () => { if (engine) return engine; const e = startEngine({ module: Load.part(PARTS.module), worker: PARTS.worker, lists: Load.part(PARTS.lists), facts: PARTS.facts.map(Load.part) }); there = false; e.ready.then(() => { there = true }, () => { }); return engine = e }
  const records = async () => notes ??= JSON.parse(new TextDecoder().decode(await Load.part(PARTS.facts[0]))).replacements
  const next = f => { const p = line.then(f).catch(e => { have = null; if (e?.part) { engine = null; return say('parts') } console.error(e); return say(runs ? 'crash' : 'browser') }); line = p; return p } // one after the other, so that two answers never mix
  const wrong = e => e && (have = null, e.code === 'memory' ? say('memory') : e.code === 'zip' ? say('zip') : say('crash'))
  async function load(p) { if (have === p) return null; await start().ready; runs = true; await engine.forget(); have = p; const a = await engine.add(p.files); return wrong(a.error) }
  async function ask(p, { from = '', to = newest } = {}) {
    const bad = await load(p); if (bad) return bad
    const files = await engine.ask({ do: 'files' }); if (files.error) return wrong(files.error); if (!files.paths.length) return files.not_read.length ? say('unread', { list: files.not_read.slice(0, 6).join(', ') }) : say('none', { n: p.seen })
    const q = { do: 'upgrade', to, from }, en = await engine.ask({ ...q, lang: 'en' }), ms = engine.last.ms; if (en.error) return wrong(en.error)
    if (p.piece && !en.counts.names_checked && !Paste.isCode(p.piece)) return say('text', { code: 'resource "aws_eip" "nat" {' })
    const late = !from && en.roots.map(r => r.version).filter(v => v && Answer.less(v, newest) > 0); if (late && late.length === en.roots.length) return { ...say('new', { version: late[0], newest }), project: p }
    const other = en.not_checked.filter(r => r.code === 'skip_other_provider'); if (!en.counts.names_checked && other.length && other.length === en.not_checked.length) return say('other', { list: other.flatMap(r => r.items).join(', ') })
    const ar = await engine.ask({ ...q, lang: 'ar' }), patch = await engine.ask({ ...q, do: 'patch', with_update: true }), some = patch.changed_now && (patch.changed_now < patch.changed || patch.changed_rules), today = some ? await engine.ask({ ...q, do: 'patch' }) : null, range = await engine.ask({ do: 'range', version: from }); for (const x of [ar, patch, today, range]) if (x?.error) return wrong(x.error)
    return { ...Answer.result({ en, ar, patch, today, range, files, ms: p.sample ? null : ms, project: p.name, sample: p.sample }), source: p, typed: p.typed, link: p.link, folder: p.folder, hides: p.folder && p.hides, piece: p.piece, repaired: patch.files?.find(f => f.file.startsWith('piece.tf'))?.text }
  }
  // A message of Terraform or OpenTofu: what happened to the names in it? Each name gets a small piece of code of its own (paste.js), and only the
  // line that the message speaks of is taken from the answer, because everything around it is left out in such a piece.
  async function why(errors) {
    await start().ready; runs = true; const groups = new Map(), changes = [], rest = [], last = n => n.split('.').pop(); let life = null
    const lost = async (name, not) => { const l = (await records()).filter(r => r.path && last(r.path) === name && r.in !== 'provider' && r.where !== not).sort((a, b) => !a.gone_since - !b.gone_since || (a.type < b.type ? -1 : 1)); return [...new Set(l.map(r => (r.in === 'resource' ? '' : r.in + '.') + r.type))] } // those that dropped it first
    for (let e of errors.slice(0, 50)) {
      if (!e.type) { const types = await lost(e.name, e.kind === 'read' ? 'set' : 'read'); if (types.length !== 1) { rest.push({ what: types.length ? 'where' : 'unknown', name: e.name, types, error: e }); continue } const [t, i] = types[0].split('.').reverse(); e = { ...e, type: t, in: i || 'resource', guess: true } }
      const id = JSON.stringify([e.in, e.type, e.name, e.kind === 'required']); groups.set(id, [...(groups.get(id) || []), e])
    }
    for (const group of groups.values()) {
      const [e] = group, full = (e.in === 'resource' ? '' : e.in + '.') + e.type, put = (what, w) => rest.push(e.guess && what !== 'only' ? { what: 'unknown', name: e.name } : { what, name: e.name, type: full, ...w })
      if (!e.type.startsWith('aws_')) { put('other'); continue }
      const q = { do: 'history', name: e.type, in: e.in }, en = await engine.ask({ ...q, lang: 'en' }); if (en.error) { put('type', { near: Answer.near(en) }); continue }
      life ??= { ...Answer.life(en, await engine.ask({ ...q, lang: 'ar' }), await records()), mark: e.name }
      const whole = en.versions.filter(v => v.known === 'whole').map(v => v.version), about = en.events.filter(x => e.name ? x.path === e.name : !x.path && x.what !== 'first'), inside = e.name ? en.events.filter(x => last(x.path) === e.name) : []
      if (!whole.length && e.name) { put('empty'); continue }
      const paths = [...new Set((about.length ? about : inside).map(x => x.path))], path = paths[0] ?? e.name, event = (about.length ? about : inside).filter(x => x.path === path).pop()
      if (e.kind === 'required') { const r = inside.filter(x => /required$/.test(x.what)).pop(); put(r ? 'required' : 'needed', { version: r?.version }); continue }
      if (paths.length > 1) { put('many', { list: paths.join(', ') }); continue }
      if (event?.what.startsWith('came')) { put('newer', { version: event.version }); continue }
      const before = event ? VERSIONS.filter(v => Answer.less(v, event.version) < 0)[0] : '', p = Paste.piece(group, path), known = en.versions.find(v => v.version === before)?.known, up = { do: 'upgrade', to: newest, from: before && known !== 'no' ? before : '' }
      have = null; await engine.forget(); await engine.add([{ path: 'piece.tf', text: p.text }])
      const [a, b, c] = [await engine.ask({ ...up, lang: 'en' }), await engine.ask({ ...up, lang: 'ar' }), await engine.ask({ ...up, do: 'patch', with_update: true })]; for (const x of [a, b, c]) if (x.error) return wrong(x.error)
      const found = Answer.about({ en: a, ar: b, patch: c }, (line, name) => p.lines.has(line) && (!e.name || last(name) === e.name), line => group[p.lines.get(line)])
      const never = !event && e.name && [...a.places, ...a.wrong_before].find(x => p.lines.has(x.line) && last(x.name) === e.name && /^no_(argument|block|attribute)$/.test(x.code)) // no version has it: a slip, or invented
      if (never) put('never', { oldest: whole[0], newest: whole[whole.length - 1], near: never.more.join(' ').match(/Did you mean `([^`]+)`/)?.[1] })
      else if (found.length) { changes.push(...found); if (e.guess) put('only') } else put('same', { oldest: whole[0], newest: whole[whole.length - 1] })
    }
    return { view: 'why', changes: changes.map((c, i) => ({ ...c, id: 'w-' + i })), rest, life, to: newest }
  }
  const sample = { name: PARTS.sample?.name, files: PARTS.sample?.files, seen: PARTS.sample?.files.length, sample: true }
  return {
    start, there: () => there, run: (p, o) => next(() => ask(p, o)), again: (r, o) => next(() => ask(r.sample ? sample : r.source, o)),
    why: errors => next(() => why(errors)),
    life: name => next(async () => { await start().ready; runs = true; const m = name.match(/^(?:(data|resource|ephemeral)\.)?(.*)$/), q = { do: 'history', name: m[2], in: m[1] || '' }, en = await engine.ask({ ...q, lang: 'en' }); if (en.error) return { view: 'nolife', name, near: Answer.near(en) }; return Answer.life(en, await engine.ask({ ...q, lang: 'ar' }), await records()) }),
  }
})()
