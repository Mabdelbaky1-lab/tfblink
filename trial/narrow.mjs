// ONLY FOR TRYING, until Rust's part for the web is installed:   node trial/narrow.mjs IN.wasm OUT.wasm
// The trial module uses 64-bit memory, which Safari does not know. This makes a module with ordinary 32-bit memory of it:
// every address is cut to 32 bits just before it is used. The memory is then at most 4 GB, so no address loses anything.
import { readFileSync, writeFileSync } from 'node:fs';
const IN = new Uint8Array(readFileSync(process.argv[2]));
const I32 = 0x7f, I64 = 0x7e, F32 = 0x7d, F64 = 0x7c, WRAP = 0xa7;
let at = 8;
const byte = () => IN[at++];
function big(signed) { let r = 0n, s = 0n, b; do { b = IN[at++]; r |= BigInt(b & 127) << s; s += 7n; } while (b & 128); return signed && b & 64 ? r - (1n << s) : r; }
const u = () => Number(big(false));
const leb = (n) => { const o = []; n = BigInt(n); do { let b = Number(n & 127n); n >>= 7n; if (n) b |= 128; o.push(b); } while (n); return o; };
const sleb = (n) => { const o = []; n = BigInt(n); for (;;) { const b = Number(n & 127n); n >>= 7n; if (n === 0n && !(b & 64) || n === -1n && b & 64) { o.push(b); return o; } o.push(b | 128); } };
const copy = (from, out) => { for (let i = from; i < at; i++) out.push(IN[i]); };
const stop = (t) => { throw Error(t + ' at byte ' + at); };
const params = [], typeOf = []; let table64 = false, imported = 0;
const limits = (out) => { const f = byte(), min = u(); out.push(f & ~4); out.push(...leb(min)); if (f & 1) { const m = u(); out.push(...leb(Math.min(m, 65536))); } return !!(f & 4); };
// An offset: i64.const N end -> i32.const N end
const offset = (out, narrow) => { const op = byte(); if (op === 0x42 && narrow) { const n = big(true); if (n < 0n || n >= 1n << 31n) stop('a far address'); out.push(0x41, ...sleb(n)); } else if (op === 0x41) out.push(0x41, ...sleb(big(true))); else stop('an unknown offset ' + op); if (byte() !== 0x0b) stop('no end'); out.push(0x0b); };
function code(fn) {
  const size = u(), end = at + size, groups = []; let locals = params[typeOf[fn]];
  for (let n = u(); n--;) { const c = u(), t = byte(); groups.push([c, t]); locals += c; }
  const spare = {}, extra = (t, k = 0) => (spare[t + '.' + k] ??= (groups.push([1, t]), locals++)), out = [];
  const set = (l) => out.push(0x21, ...leb(l)), get = (l) => out.push(0x20, ...leb(l));
  while (at < end) {
    const from = at, op = byte();
    if (op >= 0x28 && op <= 0x3e) { // loads and stores
      const arg = at; if (u() & 64) stop('several memories'); if (big(false) >= 1n << 32n) stop('a far offset');
      if (op <= 0x35) out.push(WRAP);
      else { const t = op === 0x37 || op >= 0x3c ? I64 : op === 0x38 ? F32 : op === 0x39 ? F64 : I32, l = extra(t); set(l); out.push(WRAP); get(l); }
      out.push(op); copy(arg, out); continue;
    }
    if (op === 0x3f) { byte(); out.push(0x3f, 0, 0xad); continue; } // the size, as a 64-bit number
    if (op === 0x40) { byte(); out.push(WRAP, 0x40, 0, 0xac); continue; } // -1 stays -1
    if (op === 0x11) { u(); u(); if (table64) out.push(WRAP); copy(from, out); continue; }
    if (op === 0xfc) {
      const k = u();
      if (k <= 7) { copy(from, out); continue; }
      const n = extra(I64, 0);
      if (k === 10) { byte(); byte(); const s = extra(I64, 1); set(n); set(s); out.push(WRAP); get(s); out.push(WRAP); get(n); out.push(WRAP); copy(from, out); continue; }
      if (k === 11) { byte(); const v = extra(I32, 0); set(n); set(v); out.push(WRAP); get(v); get(n); out.push(WRAP); copy(from, out); continue; }
      stop('an unknown command fc ' + k);
    }
    if (op === 0x02 || op === 0x03 || op === 0x04) big(true);
    else if (op === 0x0c || op === 0x0d || op === 0x10 || op >= 0x20 && op <= 0x24) u();
    else if (op === 0x0e) { for (let n = u() + 1; n--;) u(); }
    else if (op === 0x1c) { for (let n = u(); n--;) byte(); }
    else if (op === 0x41 || op === 0x42) big(true);
    else if (op === 0x43) at += 4; else if (op === 0x44) at += 8;
    else if (!(op <= 0x01 || op === 0x05 || op === 0x0b || op === 0x0f || op === 0x1a || op === 0x1b || op >= 0x45 && op <= 0xc4)) stop('an unknown command ' + op.toString(16));
    copy(from, out);
  }
  if (at !== end) stop('a function with a wrong length');
  const head = [...leb(groups.length), ...groups.flatMap(([c, t]) => [...leb(c), t])];
  return [head, out];
}
const parts = [IN.slice(0, 8)], section = (id, body) => { parts.push(Uint8Array.from([id, ...leb(body.length)]), body instanceof Uint8Array ? body : Uint8Array.from(body)); };
const vector = (each) => { const n = u(), out = leb(n); for (let i = 0; i < n; i++) each(out, i); return out; };
while (at < IN.length) {
  const id = byte(), size = u(), start = at, end = at + size;
  if (id === 1) { for (let n = u(); n--;) { if (byte() !== 0x60) stop('a type'); const p = u(); params.push(p); at += p; const r = u(); at += r; } at = end; section(1, IN.slice(start, end)); }
  else if (id === 2) stop('the module must import nothing');
  else if (id === 3) { for (let n = u(); n--;) typeOf.push(u()); section(3, IN.slice(start, end)); }
  else if (id === 4) section(4, vector((o) => { o.push(byte()); table64 = limits(o); }));
  else if (id === 5) section(5, vector((o) => { if (!limits(o)) stop('this memory is narrow already'); }));
  else if (id === 9) section(9, vector((o) => { const f = u(); if (f !== 0) stop('an element of kind ' + f); o.push(0); offset(o, table64); const from = at; for (let n = u(); n--;) u(); copy(from, o); }));
  else if (id === 10) { const chunks = [], n = u(); let sum = leb(n).length; for (let i = 0; i < n; i++) { const [h, b] = code(i), l = leb(h.length + b.length); chunks.push(Uint8Array.from(l), Uint8Array.from(h), Uint8Array.from(b)); sum += l.length + h.length + b.length; } const all = new Uint8Array(sum); let to = 0; for (const c of [Uint8Array.from(leb(n)), ...chunks]) { all.set(c, to); to += c.length; } section(10, all); }
  else if (id === 11) section(11, vector((o) => { const f = u(); o.push(f); if (f === 0) offset(o, true); else if (f !== 1) stop('data of kind ' + f); const from = at, n = u(); at += n; copy(from, o); }));
  else { at = end; if (id !== 0) section(id, IN.slice(start, end)); }
  if (at !== end) stop('section ' + id + ' has a wrong length');
}
const out = Buffer.concat(parts); new WebAssembly.Module(out); writeFileSync(process.argv[3], out);
console.log('32-bit memory:', out.length, 'bytes, before', IN.length);
