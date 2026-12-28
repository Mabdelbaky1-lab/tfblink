// What did somebody paste: a link, the name of a resource, a message of Terraform or OpenTofu, or code? Pure text work, asks nobody anything.
// A message holds the line of code that it is about. From it a small piece of code is made, so that the engine can say what happened to that name.
'use strict'
const Paste = (() => {
  const SAYS = [ // the sentences in which the two programs name what they do not accept
    [/An argument named "([\w-]+)" is not expected here/, 'argument'], [/Blocks of type "([\w-]+)" are not expected here/, 'block'],
    [/(?:no argument, nested block, or exported attribute|no attribute) named "([\w-]+)"/, 'read'], [/does not support (resource type|data source|ephemeral resource type) "(\w+)"/, 'type'],
    [/The argument "([\w-]+)" is required, but no definition was found/, 'required'], [/At least \d+ "([\w-]+)" blocks are required/, 'required'],
    [/The attribute "([\w.-]+)" is deprecated/, 'read'], [/Can't configure a value for "([\w.-]+)"/, 'argument'], [/Argument is deprecated/, 'old'], [/Deprecated (?:Resource|Data Source)/i, 'oldtype'],
  ]
  const straight = t => t.replace(/[“”„]/g, '"')
  // Colours, the frame at the left side and the clock of a build log are no part of the text.
  const clean = t => straight(t).replace(/\x1b\[[0-9;]*m/g, '').replace(/\r\n?/g, '\n').replace(/\u00a0/g, ' ').split('\n').map(l => l.replace(/^\s*\d{4}-\d\d-\d\dT[\d:.]+Z ?/, '').replace(/^\s*[│╷╵|] ?/, '')).join('\n')
  const isCode = t => /^[ \t]*(resource|data|module|locals|variable|output|provider|terraform)\b[^\n]*\{/m.test(t.replace(/^\s*\d+:.*$/gm, ''))
  const isMessage = t => SAYS.some(([r]) => r.test(t.replace(/\s+/g, ' '))) && !isCode(t)

  function message(text) {
    const out = [], once = new Set(), flat = clean(text)
    const parts = flat.split(/^(?=\s*(?:Error|Warning): )/m).filter(p => SAYS.some(([r]) => r.test(p.replace(/\s+/g, ' '))))
    for (const part of parts) {
      const at = part.match(/\bon (\S.*?) line (\d+)(?:, in ([^\n]*?):?\s*$)?/m), code = part.match(/^\s*(\d+):\s?(.*)$/m), head = (at?.[3] || '').match(/^(resource|data|ephemeral) "(\w+)" "([\w-]+)"/) || (code?.[2] || '').match(/^\s*(resource|data|ephemeral)\s+"(\w+)"\s+"([\w-]+)"/)
      const whole = part.replace(/\s+/g, ' ')
      for (const [test, kind] of SAYS) {
        const m = whole.match(test); if (!m) continue
        const e = { kind, file: at?.[1] || '', line: at ? +at[2] : 0, code: code?.[2] ?? '', in: head?.[1] || '', type: head?.[2] || '', label: head?.[3] || 'x', name: m[1] || '' }
        if (kind === 'type') Object.assign(e, { in: m[1].startsWith('data') ? 'data' : m[1].startsWith('eph') ? 'ephemeral' : 'resource', type: m[2], name: '' })
        if (kind === 'oldtype') e.name = ''
        if (kind === 'old') { e.kind = 'argument'; e.name = e.code.match(/^\s*"?([\w-]+)"?\s*(?:=|\{)/)?.[1] || ''; if (!e.name) continue }
        if (kind === 'read') { // the name behind the last dot belongs to the resource that is read there, not to the block around it
          e.name = e.name.split('.').pop(); const hit = [...e.code.matchAll(/((?:data|ephemeral)\.)?\b([a-z]+_\w+)\.([\w-]+)(\[[^\]]*\])?((?:\.[\w*-]+|\[[^\]]*\])*)/g)].find(x => x[5].split(/[.[\]]/).includes(e.name))
          Object.assign(e, hit ? { in: (hit[1] || 'resource').replace('.', ''), type: hit[2], label: hit[3], index: hit[4] || '', ref: hit[0], tail: hit[5] } : { in: '', type: '' })
        }
        const id = [e.kind, e.file, e.line, e.type, e.name].join('|'); if (!once.has(id)) { once.add(id); out.push(e) }
        break
      }
    }
    return out
  }
  const even = l => { let n = 0, q = false; for (let i = 0; i < l.length; i++) { const c = l[i]; if (c === '\\' && q) i++; else if (c === '"') q = !q; else if (!q && '([{'.includes(c)) n++; else if (!q && ')]}'.includes(c)) n-- } return !n && !q && !/<<-?\w+\s*$/.test(l) }
  // One piece of code for messages about the same name. `path`: where the name stands inside the resource. lines: the line of the piece -> which message.
  function piece(errors, path) {
    const text = [], lines = new Map(), put = l => text.push(l)
    errors.forEach((e, i) => {
      const own = e.code.trim(), up = path.split('.').slice(0, -1), begin = `${e.in} "${e.type}" "${e.label}" {`
      if (e.kind === 'type' || e.kind === 'oldtype' || !e.name) { lines.set(text.length + 1, i); return put(begin + '}') }
      if (e.kind === 'read') {
        put(begin); if (e.index) put(/^\[\d+\]$|^\[\*\]$|count/.test(e.index) ? '  count = 1' : '  for_each = toset([])'); put('}'); put('locals {')
        const fits = /^[\w-]+\s*=[^=]/.test(own) && even(own); lines.set(text.length + 1, i); put(fits ? '  ' + own : `  value = ${e.ref}`); return put('}')
      }
      put(begin); up.forEach(b => put(b + ' {')); lines.set(text.length + 1, i)
      put(own.startsWith(e.name) && even(own) ? '  ' + own : e.kind === 'block' || /^[\w-]+(\s+"[^"]*")?\s*\{/.test(own) ? `  ${e.name} {}` : `  ${e.name} = null`); up.forEach(() => put('}')); put('}')
    })
    return { text: text.join('\n') + '\n', lines }
  }

  // Marks around code that a chat or a page has put there.
  // Round quotes are only made straight when the names of a block have them: inside a value they may be meant.
  const bare = t => (/^[ \t]*(resource|data|ephemeral|module|variable|output|provider)[ \t]+[“”„]/m.test(t) ? straight(t) : t).replace(/\r\n?/g, '\n').replace(/\u00a0/g, ' ').replace(/[\u200b\u2060]/g, '').replace(/^\ufeff/, '').replace(/^\s*```[\w-]*\n([\s\S]*?)\n?```\s*$/, '$1')
  function read(typed) {
    const t = typed.trim(), one = !/\s/.test(t); if (!t) return { kind: 'empty' }
    if (one && /^(resource\.|data\.|ephemeral\.)?aws_\w+(\.[\w-]+)*$/.test(t)) return { kind: 'name', name: t.match(/^(?:data\.|ephemeral\.)?(?:resource\.)?aws_\w+/)[0].replace('resource.', '') }
    if (one && /^[\w.-]+\/[\w.-]+$/.test(t) && !/^[\w-]+(\.[\w-]+)*\.(com|org|net|io|dev)\//.test(t)) return { kind: 'link', link: 'github.com/' + t }
    if (one && (/^\w+:\/\//.test(t) || /^[\w-]+(\.[\w-]+)+\/\S+$/.test(t))) return { kind: 'link', link: t }
    if (isMessage(clean(t))) { const errors = message(t); if (errors.length) return { kind: 'message', errors } }
    if (!isCode(clean(t)) && /^\s*(Error|Warning): \S/m.test(clean(t))) return { kind: 'strange' } // a message, but not about a name in the code
    const lone = t.match(/^([a-z][\w-]*)\s*=\s*\S.*$/); if (lone) return { kind: 'message', errors: [{ kind: 'argument', file: '', line: 0, code: t, in: '', type: '', label: 'x', name: lone[1] }] } // one line without the block around it
    const text = bare(typed); if (/^\s*\{/.test(text)) try { JSON.parse(text); return { kind: 'code', json: true, text } } catch { }
    return /[={]/.test(text) ? { kind: 'code', text } : { kind: 'other' }
  }
  return { read, message, piece, isCode }
})()
if (typeof module !== 'undefined') module.exports = Paste
