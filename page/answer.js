// Turns the answers of the engine into what the page draws. No sentence is made here and nothing is judged: only sorted, grouped and cut.
// The engine is asked in both languages at once, so that changing the language needs no new check. Also used by tools/build.mjs for the sample.
'use strict'
const Answer = (() => {
  const signs = t => [...t] // the engine counts signs, not halves of them
  const GUIDE = n => `https://github.com/hashicorp/terraform-provider-aws/blob/main/website/docs/guides/version-${n}-upgrade.html.markdown`
  const major = v => +v.split('.')[0], less = (a, b) => { const [x, y] = [a, b].map(v => v.split('.').map(Number)); return x[0] - y[0] || x[1] - y[1] || x[2] - y[2] }

  // From the text of a patch: which new lines stand in place of which old ones. { file: Map(old line -> [new lines]) }
  function newLines(diff) {
    const out = new Map(); let file, at = 0, minus = [], plus = []
    const alike = (m, p) => m && p !== undefined && m[1].replace(/\s/g, '') === p.replace(/\s/g, '') // moved only to keep the columns
    const flush = () => { const one = (m, p) => file.set(m[0], [p]); while (alike(minus[0], plus[0])) one(minus.shift(), plus.shift()); while (alike(minus[minus.length - 1], plus[plus.length - 1])) one(minus.pop(), plus.pop()); minus.forEach((m, i) => file.set(m[0], minus.length === plus.length ? [plus[i]] : i ? [] : plus)); minus = []; plus = [] }
    for (const line of diff.split('\n')) {
      if (line.startsWith('--- a/')) { flush(); out.set(line.slice(6).replace(/[\t\r]+$/, ''), file = new Map()); at = 0; continue }
      if (line.startsWith('+++ b/') && !at) continue
      const h = line.match(/^@@ -(\d+)/); if (h) { flush(); at = +h[1]; continue }
      if (!at) continue
      if (line[0] === '-') { if (plus.length) flush(); minus.push([at++, line.slice(1).replace(/\r$/, '')]) } else if (line[0] === '+') plus.push(line.slice(1).replace(/\r$/, '')); else { flush(); at++ }
    }
    flush(); return out
  }
  // Text with the marked part in the middle: [before, marked, after]
  const cut = (line, from, to) => { const s = signs(line), lead = s.findIndex(c => c.trim()); return [s.slice(Math.max(lead, 0), from).join(''), s.slice(from, to).join(''), s.slice(to).join('')] }
  function changed(old, now) { // marks the words that are different
    const a = signs(old), b = signs(now), word = c => c !== undefined && /[\w-]/.test(c); let i = 0, k = 0
    while (i < a.length && i < b.length && a[i] === b[i]) i++
    while (k < a.length - i && k < b.length - i && a[a.length - 1 - k] === b[b.length - 1 - k]) k++
    while (i > 0 && word(b[i - 1]) && word(b[i])) i--
    let end = b.length - k; while (end < b.length && word(b[end]) && word(b[end - 1])) end++
    return cut(now, i, end)
  }

  const MARKED = new Set(['gone_since', 'gone_in', 'required_since']), GONE = ['gone_since', 'gone_by', 'gone_in'], ADVICE = new Set(['instead', 'write_instead', 'read_instead', 'take_out', 'did_you_mean', 'provider_says', 'no_replacement', 'can_stop'])
  function changes(places, other, lines, group) {
    const out = new Map()
    places.forEach((p, i) => {
      const q = other[i], both = pick => ({ en: pick(p), ar: pick(q) }), codes = p.more_codes
      const some = set => { const l = codes.map((c, k) => set(c) ? k : -1).filter(k => k >= 0); return l.length ? both(x => l.map(k => x.more[k]).join(' ')) : null }
      const dot = p.name ? p.name.indexOf('.') : -1, type = p.name && (dot < 0 ? p.name : p.name.slice(0, dot)), old = dot < 0 ? '' : p.name.slice(dot + 1), last = old.split('.').pop(), full = type && (p.in === 'resource' ? '' : p.in + '.') + type
      const hint = p.code.startsWith('hint'), gone = codes.some(c => GONE.includes(c)), name = old || type
      let key = null, to = null
      if (hint) key = 'hint'
      else if (!old && gone) key = 'type'
      else if ((p.do === 'rename' || p.do === 'value' || p.do === 'into') && (gone || p.level === 'old')) { key = 'rename'; to = p.to }
      else if (p.do === 'move' && (gone || p.level === 'old')) { key = 'moved'; to = p.to }
      else if (gone) key = 'gone'
      else if (p.level === 'old' && type) key = 'old'
      let now = p.patch && lines.get(p.file)?.get(p.line); const joined = now && !now.length && p.do === 'into'; if (joined) now = null // it goes into a block that is written at another line: the words say which
      // When the new code stands beside it, the advice in words says the same once more.
      const advice = now ? null : hint ? both(x => [x.text, ...x.more].join(' ')) : some(c => ADVICE.has(c))
      const tip = hint ? null : some(c => !(MARKED.has(c) && p.since) && !ADVICE.has(c) && c !== 'works_now')
      const id = JSON.stringify([group, key ? [full, old, key] : p.text, p.patch_when, advice?.en ?? '', tip?.en ?? ''])
      if (!out.has(id)) out.set(id, { id: 'c-' + (out.size + 1) + '-' + group, group, key, type: key === 'type' ? '' : full && key ? full : '', name: key === 'type' ? full : old || name || '', short: last || name || '', to, say: key ? null : both(x => x.text), advice, tip, since: p.since || null, planned: p.planned || null, patch: now || joined ? p.patch_when : '', link: p.read_more || null, places: [] })
      out.get(id).places.push({ file: p.file, line: p.line, address: p.block || '', before: cut(p.source_line, p.column - 1, p.end_line === p.line ? p.end_column - 1 : signs(p.source_line).length), after: now ? now.length > 1 ? now.map(l => ['', l.slice(Math.min(...now.filter(x => x.trim()).map(x => x.search(/\S/)))), '']) : now.map(l => changed(p.source_line, l)) : null })
    })
    return [...out.values()].sort((a, b) => b.places.length - a.places.length)
  }

  // en, ar: the answers to "upgrade"; patch, range, files: the other questions about the same project.
  function result({ en, ar, patch, today, range, files, ms, project, sample }) {
    const counted = new Map(); for (const r of en.roots) counted.set(r.version, (counted.get(r.version) || 0) + 1)
    const first = en.roots.reduce((a, r) => !a || counted.get(r.version) > counted.get(a.version) ? r : a, null), at = en.roots.indexOf(first), from = first.version, to = first.to
    const lines = newLines(patch?.diff || ''), of = l => [en.places, ar.places].map(p => p.filter(x => x.level === l)), n = en.counts
    const all = [...changes(...of('breaks'), lines, 'break'), ...changes(en.wrong_before, ar.wrong_before, new Map(), 'before'), ...changes(...of('rule'), lines, 'rule'), ...changes(...of('old'), lines, 'old'), ...changes(...of('look'), new Map(), 'look')]
    const skip = en.not_checked.map((r, i) => ({ code: r.code, say: { en: r.text, ar: ar.not_checked[i].text }, names: r.names, places: r.places.map(p => ({ file: p.file, line: p.line })) }))
    const arrived = first.how_code === 'arrived', steps = arrived ? [major(to)] : from ? [5, 6, 7].filter(m => major(from) < m && m <= major(to)) : [major(to)]
    return { view: 'result', sample: !!sample, project, from, to, arrived, folders: en.roots.map(r => ({ name: r.folder || '.', version: r.version, ...r.counts })), how: { en: first.how, ar: ar.roots[at].how }, others: en.roots.filter(r => r.version !== from).length, code: en.verdict.code,
      checked: { en: en.verdict.checked, ar: ar.verdict.checked }, never: { en: en.verdict.never, ar: ar.verdict.never }, names: n.names_checked, unchecked: skip.reduce((a, r) => a + Math.max(r.names, 1), 0), ms,
      guides: steps.filter(m => m < 7).map(m => [m, GUIDE(m)]), upto: range && !range.error && from && range.sure && less(range.highest, from) > 0 && less(range.highest, to) < 0 ? range.highest : null,
      files: files.paths, changes: all, general: en.general.map((g, i) => ({ say: { en: g.text, ar: ar.general[i].text }, since: g.since, link: g.read_more })), skip, patch: { does: patch?.changed || 0, now: patch?.changed_now || 0, rules: patch?.changed_rules || 0, of: n.breaks + n.old, text: patch?.diff || '', today: today?.diff || '' } }
  }

  // Only the places that a message speaks of, with file, line and code as they stand in the message.
  function about({ en, ar, patch }, fits, origin) {
    const lines = newLines(patch.diff || ''), pick = (list, level) => { const l = en[list].map((p, i) => [p, ar[list][i]]).filter(([p]) => (!level || p.level === level) && p.name && fits(p.line, p.name)); return [l.map(x => x[0]), l.map(x => x[1])] }
    const all = [...changes(...pick('places', 'breaks'), lines, 'break'), ...changes(...pick('wrong_before'), lines, 'break'), ...changes(...pick('places', 'old'), lines, 'old'), ...changes(...pick('places', 'look'), new Map(), 'look')]
    for (const c of all) { c.quiet = true; for (const p of c.places) { const e = origin(p.line), own = e.code.trim(), i = own.indexOf(e.name); if (!own || p.before.join('').trim() !== own) { p.before = !e.name ? [own, '', ''] : i < 0 ? ['', e.name, ''] : [own.slice(0, i), e.name, own.slice(i + e.name.length)]; if (p.after?.length && c.to) p.after = [['', c.to, '']] } p.file = e.file; p.line = e.line; if (!e.file && e.label === 'x') p.address = '' } }
    return all
  }
  const near = a => a.error?.text.match(/Did you mean (\S+)\?/)?.[1]

  // Some types hold the same block in hundreds of places (aws_wafv2_web_acl). The same change of the same name is one line, with the shortest path or with the name that was asked for.
  function together(changed, mark) {
    const by = new Map(), out = []; for (const c of changed) { const k = JSON.stringify([c.name.split('.').pop(), c.group, c.start, c.end, c.version, c.say.en]); by.has(k) ? by.get(k).push(c) : by.set(k, [c]) }
    for (const l of by.values()) if (l.length < 4) out.push(...l); else out.push({ ...(l.find(c => c.name === mark) || l.reduce((a, b) => b.name.length < a.name.length ? b : a)), same: l.length - 1 })
    const at = new Map(changed.map((c, i) => [c.name, i])); return out.sort((a, b) => at.get(a.name) - at.get(b.name))
  }
  // The life of one type: for each name inside the versions in which it is there. Only versions whose content the lists know.
  function life(en, ar, records = []) {
    const whole = en.versions.filter(v => v.known === 'whole').map(v => v.version), gaps = en.versions.filter(v => v.known === 'name' || v.known === 'unsure').map(v => v.version), last = en.versions[en.versions.length - 1]
    const by = new Map(); en.events.forEach((e, i) => { if (!e.path) return; if (!by.has(e.path)) by.set(e.path, []); by.get(e.path).push({ ...e, say: { en: e.text, ar: ar.events[i].text } }) })
    let shown = whole; if (whole.length > 9) { const hit = new Set(en.events.map(e => e.version)); shown = whole.filter((v, i) => hit.has(v) || !i || i === whole.length - 1) }
    const changed = [...by].map(([name, l]) => { const came = l[0].what.startsWith('came'), e = l[l.length - 1], gone = e.what === 'gone'; return { name, start: came ? shown.indexOf(l[0].version) : -1, end: gone ? shown.indexOf(e.version) : -1, group: gone ? 'break' : l.some(x => x.what === 'old') && !l.some(x => x.what === 'not_old') ? 'old' : 'pass', say: e.say, fresh: came && l.length === 1, version: e.version } })
    const rank = { break: 0, old: 1, pass: 2 }; changed.sort((a, b) => rank[a.group] - rank[b.group] || less(b.version, a.version) || (a.name < b.name ? -1 : 1)) // the newest change first
    const whole_ = en.events.filter(e => !e.path && /^(came|gone|old|not_old)/.test(e.what)).map(e => ({ version: e.version, say: { en: e.text, ar: ar.events[en.events.indexOf(e)].text } }))
    const notes = changed.filter(c => c.group !== 'pass').map(c => [c.name, records.find(r => r.in === en.in && r.type === en.name && r.path === c.name)]).filter(x => x[1]).map(([name, r]) => ({ name, say: { en: r.text, ar: r.text_ar } }))
    return { view: 'life', notes, name: (en.in === 'resource' ? '' : en.in + '.') + en.name, versions: shown, changed, itself: whole_, steady: Math.max(0, en.names - changed.filter(c => c.group !== 'break').length), gaps, here: last.known !== 'no' }
  }
  return { result, life, together, about, near, newLines, less }
})()
if (typeof module !== 'undefined') module.exports = Answer
