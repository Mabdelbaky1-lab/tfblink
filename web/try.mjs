// Is the module fit for the page?     node web/try.mjs FOLDER...        (after web/build.sh)
// It imports nothing; it gives the same answers as the command line, byte for byte; size, times and memory.
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { gzipSync } from 'node:zlib';
const here = new URL('..', import.meta.url).pathname, read = (p) => new Uint8Array(readFileSync(p));
let bad = 0;
const check = (ok, text) => { console.log(ok ? 'ok  ' : 'BAD ', text); if (!ok) bad++; };
const wasm = read(here + 'target/web/engine.wasm'), module = new WebAssembly.Module(wasm);
check(WebAssembly.Module.imports(module).length === 0, 'the module asks for nothing from outside');
function start() {
  const e = new WebAssembly.Instance(module, {}).exports;
  const write = (...parts) => { let at = Number(e.room(parts.reduce((n, p) => n + p.length, 0))); for (const p of parts) { new Uint8Array(e.memory.buffer).set(p, at); at += p.length; } };
  write(read(here + 'data/lists.bin.gz')); if (!e.take_lists()) throw Error('lists');
  for (const f of ['replacements', 'hints']) { write(read(here + `data/${f}.json`)); if (!e.take_facts()) throw Error(f); }
  return { e, file(path, bytes) { const p = new TextEncoder().encode(path); write(p, bytes); return e.take_file(p.length); },
    zip(bytes) { write(bytes); return e.take_zip(); },
    ask(q) { write(new TextEncoder().encode(JSON.stringify(q))); const n = e.ask(); return new TextDecoder().decode(new Uint8Array(e.memory.buffer, Number(e.answer()), n)); } };
}
console.log('     ' + (typeof start().e.room(1) === 'bigint' ? 'trial module, not for the public' : 'real module'), '|', wasm.length, 'bytes,', gzipSync(wasm, { level: 9 }).length, 'packed | lists', statSync(here + 'data/lists.bin.gz').size);
const files = [], walk = (d) => { for (const n of readdirSync(d)) { const p = d + '/' + n; if (statSync(p).isDirectory()) walk(p); else if (/\.(tf|tofu)(\.json)?$|\.terraform\.lock\.hcl$/.test(n)) files.push(p); } };
const folders = process.argv.slice(2); folders.forEach(walk);
const t0 = performance.now(), s = start(); const t1 = performance.now();
for (const f of files) s.file(f, read(f));
const t2 = performance.now(); s.ask({ do: 'files' }); const t3 = performance.now();
console.log(`     start with lists ${(t1 - t0).toFixed(1)} ms, ${files.length} files in ${(t2 - t1).toFixed(1)} ms, read ${(t3 - t2).toFixed(1)} ms`);
const ask = (list) => execFileSync(here + 'target/release/tfblink', [...list, ...folders, '--format', 'json'], { maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'ignore'] }).toString();
const tidy = (t) => t.trimEnd().replace(/,"written":(true|false)}$/, '}'); // only the program can write files
const run = (list) => { try { return tidy(ask(list)); } catch (e) { return tidy(e.stdout.toString()); } };
for (const [name, q, list] of [
  ['check', { do: 'check', version: '6.75.0', from: '', strict: false, all: false, form: 'json' }, ['check', '--version', '6.75.0']],
  ['upgrade', { do: 'upgrade', from: '5.100.0', to: '6' }, ['upgrade', '6', '--from', '5.100.0']],
  ['range', { do: 'range' }, ['range']],
  ['patch', { do: 'patch', from: '5.100.0', to: '6' }, ['patch', '6', '--from', '5.100.0']],
  ['patch with the update', { do: 'patch', from: '5.100.0', to: '6', with_update: true }, ['patch', '6', '--from', '5.100.0', '--with-update']],
]) {
  const a = performance.now(), page = s.ask(q), ms = performance.now() - a, program = run(list);
  check(page === program, `${name}: the same ${page.length} letters in program and page, ${ms.toFixed(1)} ms`);
}
console.log(`     memory ${(s.e.memory.buffer.byteLength / 1e6).toFixed(0)} MB`);
process.exit(bad ? 1 : 0);
