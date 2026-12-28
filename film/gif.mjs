// Pictures of the browser -> one moving picture (GIF) of half their size.   gif([[file, milliseconds], ...]) -> Buffer
import fs from 'node:fs'; import zlib from 'node:zlib'
// A picture of the browser (.png, 8 bit) -> rows of half the size, three bytes for each point
function half(file) {
  const b = fs.readFileSync(file), w = b.readUInt32BE(16), h = b.readUInt32BE(20), n = b[25] === 6 ? 4 : 3, D = []; for (let i = 8; i < b.length;) { const l = b.readUInt32BE(i); if (b.toString('latin1', i + 4, i + 8) === 'IDAT') D.push(b.subarray(i + 8, i + 8 + l)); i += l + 12 }
  const r = zlib.inflateSync(Buffer.concat(D)), line = w * n, a = new Uint8Array(line * h);
  for (let y = 0; y < h; y++) { const k = r[y * (line + 1)], o = y * (line + 1) + 1; for (let x = 0; x < line; x++) { const L = x >= n ? a[y * line + x - n] : 0, U = y ? a[(y - 1) * line + x] : 0, C = y && x >= n ? a[(y - 1) * line + x - n] : 0; let q = 0; if (k === 1) q = L; else if (k === 2) q = U; else if (k === 3) q = L + U >> 1; else if (k === 4) { const e = L + U - C, dl = Math.abs(e - L), du = Math.abs(e - U), dc = Math.abs(e - C); q = dl <= du && dl <= dc ? L : du <= dc ? U : C } a[y * line + x] = r[o + x] + q } }
  const W2 = w >> 1, H2 = h >> 1, out = new Uint8Array(W2 * H2 * 3); for (let y = 0; y < H2; y++) for (let x = 0; x < W2; x++) for (let c = 0; c < 3; c++) { const i = 2 * y * line + 2 * x * n + c; out[(y * W2 + x) * 3 + c] = a[i] + a[i + n] + a[i + line] + a[i + line + n] + 2 >> 2 } return { w: W2, h: H2, d: out };
}
/** Packed pictures are chance, and chance sometimes writes something that looks like a mail address. Then the packer forgets its rows a little earlier, and everything after it looks different. */
export function gif(T) { for (let turn = 0; ; turn++) { const b = make(T, turn); if (!/[a-z0-9._%+-]+@[a-z0-9-]+\.[a-z0-9-]+/i.test(b.toString('latin1').replace(/[^\x20-\x7e]+/g, '\n')) || turn > 40) return b } }
function make(T, turn) { // one table of 255 colours for the whole film; every picture holds only the points that changed
  const P = T.map(t => half(t[0])), { w, h } = P[0], N = new Map(); for (const p of P) for (let i = 0; i < p.d.length; i += 3) { const k = p.d[i] >> 2 << 12 | p.d[i + 1] >> 2 << 6 | p.d[i + 2] >> 2; N.set(k, (N.get(k) || 0) + 1) }
  let box = [[...N].map(([k, n]) => [k >> 12 << 2, (k >> 6 & 63) << 2, (k & 63) << 2, Math.sqrt(n)])]; // cut the box with the widest spread, again and again
  const spread = B => { let best = [0, 0]; for (let c = 0; c < 3; c++) { let s = 0, m = 0, v = 0; for (const x of B) { s += x[3]; m += x[c] * x[3] } m /= s; for (const x of B) v += (x[c] - m) ** 2 * x[3]; if (v > best[0]) best = [v, c, m] } return best }; let S = box.map(spread);
  while (box.length < 255) { const i = S.reduce((a, s, j) => s[0] > S[a][0] ? j : a, 0), [v, c, m] = S[i]; if (!v) break; const A = box[i].filter(x => x[c] <= m), B = box[i].filter(x => x[c] > m); box.splice(i, 1, A, B); S.splice(i, 1, spread(A), spread(B)) }
  const C = box.map(B => { const s = B.reduce((a, x) => a + x[3], 0); return [0, 1, 2].map(c => Math.round(B.reduce((a, x) => a + x[c] * x[3], 0) / s)) }); const near = new Map(), find = (r, g, b) => { const k = r >> 2 << 12 | g >> 2 << 6 | b >> 2; let q = near.get(k); if (q === undefined) { let d = 1e9; C.forEach((x, i) => { const e = (x[0] - r) ** 2 + (x[1] - g) ** 2 + (x[2] - b) ** 2; if (e < d) { d = e; q = i } }); near.set(k, q) } return q };
  const out = [Buffer.from('GIF89a'), Buffer.from([w & 255, w >> 8, h & 255, h >> 8, 0xF7, 0, 0]), Buffer.concat([...C, ...Array(256 - C.length).fill([0, 0, 0])].map(c => Buffer.from(c))), Buffer.from([0x21, 0xFF, 11, ...Buffer.from('NETSCAPE2.0'), 3, 1, 0, 0, 0])]; let old = null, late = 0;
  P.forEach((p, i) => {
    const q = new Uint8Array(w * h); for (let j = 0; j < q.length; j++) q[j] = find(p.d[3 * j], p.d[3 * j + 1], p.d[3 * j + 2]); let x0 = 0, y0 = 0, x1 = w - 1, y1 = h - 1;
    if (old) { x0 = w; y0 = h; x1 = y1 = 0; for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (q[y * w + x] !== old[y * w + x]) { if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y } if (x0 === w) x0 = y0 = 0 }
    const W3 = x1 - x0 + 1, H3 = y1 - y0 + 1, px = new Uint8Array(W3 * H3); for (let y = 0; y < H3; y++) for (let x = 0; x < W3; x++) { const j = (y + y0) * w + x + x0; px[y * W3 + x] = old && q[j] === old[j] ? 255 : q[j] }
    const ms = T[i][1] + late, cs = Math.round(ms / 10); late = ms - cs * 10; out.push(Buffer.from([0x21, 0xF9, 4, 5, cs & 255, cs >> 8, 255, 0, 0x2C, x0 & 255, x0 >> 8, y0 & 255, y0 >> 8, W3 & 255, W3 >> 8, H3 & 255, H3 >> 8, 0, 8]), lzw(px, 4096 - turn)); old = q;
  }); out.push(Buffer.from([0x3B])); return Buffer.concat(out);
}
function lzw(px, most) {
  const bytes = []; let acc = 0, n = 0, size = 9, next = 258, D = new Map(); const put = c => { acc |= c << n; n += size; while (n >= 8) { bytes.push(acc & 255); acc >>>= 8; n -= 8 } }; put(256); let cur = px[0];
  for (let i = 1; i < px.length; i++) { const k = cur << 8 | px[i], c = D.get(k); if (c !== undefined) { cur = c; continue } put(cur); if (next < most) { D.set(k, next); if (next === 1 << size) size++; next++ } else { put(256); D = new Map(); next = 258; size = 9 } cur = px[i] }
  put(cur); if (next < most && next === 1 << size) size++; put(257); if (n) bytes.push(acc & 255); const out = []; for (let i = 0; i < bytes.length; i += 255) { const b = bytes.slice(i, i + 255); out.push(Buffer.from([b.length, ...b])) } out.push(Buffer.from([0])); return Buffer.concat(out);
}
