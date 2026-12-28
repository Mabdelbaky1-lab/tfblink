// The page's side of the engine.
//   const engine = startEngine({ module, worker, lists, facts });   // bytes of engine.wasm, text of worker.js, bytes of lists.bin.gz, [bytes of the two .json];
//                                                                   // instead of bytes also a promise of them
//   await engine.ready;                                             // { lists: {...}, versions: [...] } or { error }
//   const found = readDrop(event.dataTransfer);                     // at once, inside the drop event
//   await engine.add(await found);                                  // or: engine.add(readInput(input.files)), engine.add([{ path, text }])
//   const answer = await engine.ask({ do: 'upgrade', to: '6', lang: 'ar' });
//   await engine.forget();
// An entry of the list can also be { path, left }: a file that was not handed over, and why (large, closed, link, many). The answers name it.
// Files are read here and handed to a worker of this page. Nothing in this file can send them anywhere.
function startEngine({ module, worker, lists, facts }) {
  const compiled = Promise.resolve(module).then((m) => WebAssembly.compile(m));
  // A worker from a blob address is bound by the rules (Content-Security-Policy) of this page: it cannot send anything either.
  const address = URL.createObjectURL(new Blob([worker], { type: 'text/javascript' }));
  const waiting = new Map(), last = { ms: 0, memory: 0 };
  let thread, count = 0;
  const send = (message, move = []) => new Promise((ok) => { const id = ++count; waiting.set(id, ok); thread.postMessage({ id, ...message }, move); });
  function start() {
    thread = new Worker(address);
    thread.onerror = () => { for (const o of waiting.values()) o({ error: { code: 'engine_stopped', text: '' } }); waiting.clear(); };
    thread.onmessage = ({ data }) => {
      const ok = waiting.get(data.id);
      waiting.delete(data.id);
      last.ms = data.ms; last.memory = data.memory;
      if (data.dead) { // the files are gone with the worker; the page has to add them again
        thread.terminate();
        for (const o of waiting.values()) o({ error: { code: 'engine_stopped', text: '' } });
        waiting.clear();
        engine.ready = start();
      }
      ok?.(data.answer);
    };
    return Promise.all([compiled, lists, ...facts]).then(([module, lists, ...facts]) => send({ module, lists, facts }));
  }
  const engine = {
    last, // time and memory of the last answer
    async add(files) {
      await engine.ready;
      let taken = 0;
      const list = [];
      for (const f of files) {
        if (f.left) { list.push({ path: f.path, left: f.left }); continue; }
        // One file that cannot be read is named in the answer, and the others are still checked.
        const bytes = f.file ? await f.file.arrayBuffer().catch(() => null) : new TextEncoder().encode(f.text).buffer;
        if (!bytes) { list.push({ path: f.path, left: 'closed' }); continue; }
        if (/\.zip$/i.test(f.path) && f.file) {
          const a = await send({ zip: bytes }, [bytes]);
          if (a.error) return a;
          taken += a.taken;
        } else list.push({ path: f.path, bytes });
      }
      const a = await send({ files: list }, list.map((f) => f.bytes).filter(Boolean));
      return a.error ? a : { taken: taken + a.taken };
    },
    async ask(question) { await engine.ready; return send({ question }); },
    async forget() { await engine.ready; return send({ forget: true }); },
    stop() { thread.terminate(); URL.revokeObjectURL(address); },
  };
  engine.ready = start();
  return engine;
}

// Only a quick look at the name, so that a large folder is not read as a whole. What counts is decided in the engine (project::role).
const mayBeCode = (path) => /\.(tf|tofu)(\.json)?$|(\.terraform\.lock|(^|\/)terragrunt)\.hcl$|test\.(hcl|json)$|\.jinja2?$|\.(tf|tofu)\.(j2|tmpl|tpl|tftpl|template|erb|mustache|hbs)$|(^|\/)\.terraform\/modules\/modules\.json$|\.zip$/i.test(path);
const isSkipped = (path) => /(^|\/)(\.git|node_modules|\.terragrunt-cache)$|(^|\/)\.terraform\/providers$/.test(path);
const LARGEST = 4 * 2 ** 20, LARGEST_ZIP = 256 * 2 ** 20, MOST = 20000;

// From <input type="file" multiple> or <input webkitdirectory>.
function readInput(files) {
  const l = [...files].map((file) => ({ path: file.webkitRelativePath || file.name, file })).filter(isWanted);
  return l.length > MOST ? [...l.slice(0, MOST).map(fitting), { path: l[MOST].path, left: 'many' }] : l.map(fitting);
}
function isWanted({ path }) {
  const folders = path.split('/').slice(0, -1);
  return mayBeCode(path) && !folders.some((_, i) => isSkipped(folders.slice(0, i + 1).join('/')));
}
// A file that is too large is not dropped in silence: only its name goes on, and the answer says so.
const fitting = ({ path, file }) => file.size <= (/\.zip$/i.test(path) ? LARGEST_ZIP : LARGEST) ? { path, file } : { path, left: 'large' };
// From a drop: files and folders. The entries have to be taken before the first await, afterwards the browser has emptied the list.
// `count` hears how many files were seen so far; the list carries that number as `seen`.
// (Everything is there when the folder is chosen with <input webkitdirectory>, or when the page has an address.)
async function readDrop(transfer, count = () => {}) {
  let seen = 0, full = false;
  const done = (out) => Object.assign(out, { seen });
  // Too many files: the place where reading stopped is named once.
  const stop = (out, path) => { if (out.length < MOST) return false; if (!full) { full = true; out.push({ path, left: 'many' }); } return true; };
  // In a page opened by double click Chrome does not open the entries of a folder, but it has a second way.
  if (location.protocol === 'file:' && DataTransferItem.prototype.getAsFileSystemHandle) {
    const handles = await Promise.all([...transfer.items].filter((i) => i.kind === 'file').map((i) => i.getAsFileSystemHandle()));
    const out = [];
    async function walk(h, path) {
      if (isSkipped(path)) return;
      if (h.kind === 'directory') {
        if (full) return;
        try { for await (const x of h.values()) await walk(x, path + '/' + x.name); } catch { out.push({ path, left: 'closed' }); }
        return;
      }
      count(++seen);
      if (!mayBeCode(path) || stop(out, path)) return;
      const file = await h.getFile().catch(() => null);
      out.push(file ? fitting({ path, file }) : { path, left: 'closed' });
    }
    for (const h of handles) if (h) await walk(h, h.name);
    return Object.assign(done(out), { hides: true }); // names with signs like < or ? are left out by Chrome here, without a word; `hides` lets the page say so
  }
  const entries = [...transfer.items].filter((i) => i.kind === 'file').map((i) => i.webkitGetAsEntry?.() ?? i.getAsFile()).filter(Boolean);
  const out = [];
  async function walk(e) {
    if (e instanceof File) { count(++seen); if (mayBeCode(e.name) && !stop(out, e.name)) out.push(fitting({ path: e.name, file: e })); return; }
    const path = e.fullPath.replace(/^\//, '');
    if (e.isFile) {
      count(++seen);
      if (!mayBeCode(path) || stop(out, path)) return;
      const file = await new Promise((ok) => e.file(ok, () => ok(null)));
      out.push(file ? fitting({ path, file }) : { path, left: 'closed' });
    } else if (!isSkipped(path) && !full) {
      const reader = e.createReader();
      for (;;) { // the browser gives at most 100 entries at a time
        const some = await new Promise((ok) => reader.readEntries(ok, () => { out.push({ path, left: 'closed' }); ok([]); }));
        if (!some.length) break;
        for (const x of some) await walk(x);
      }
    }
  }
  for (const e of entries) await walk(e);
  return done(out);
}
