// Runs inside a worker of the browser. It gets { id, module, lists, facts } once, then { id, files }, { id, zip }, { id, forget } or
// { id, question }, and gives back { id, answer }. The module imports nothing, and this file calls nothing that could send
// anything: the only way out is postMessage to the page.
'use strict';
let engine;
const text = new TextDecoder(), bytes = new TextEncoder();
function write(...parts) {
  const at = Number(engine.room(parts.reduce((n, p) => n + p.length, 0))); // first ask, then look at the memory: the call can make it larger
  const room = new Uint8Array(engine.memory.buffer);
  let to = at;
  for (const p of parts) { room.set(p, to); to += p.length; }
}
function ask(question) {
  write(bytes.encode(JSON.stringify(question)));
  const length = engine.ask();
  return JSON.parse(text.decode(new Uint8Array(engine.memory.buffer, Number(engine.answer()), length)));
}
function work({ module, lists, facts, files, zip, forget, question }) {
  if (module) {
    engine = new WebAssembly.Instance(module, {}).exports;
    write(new Uint8Array(lists));
    if (!engine.take_lists()) return { error: { code: 'lists', text: 'the lists are damaged or of another version' } };
    for (const f of facts) { write(new Uint8Array(f)); if (!engine.take_facts()) return { error: { code: 'facts', text: 'the hints are damaged' } }; }
    return ask({ do: 'versions' });
  }
  if (forget) { engine.forget(); return {}; }
  if (files) {
    let taken = 0;
    for (const f of files) {
      const path = bytes.encode(f.path);
      if (f.left) { write(path); engine.not_read(['large', 'closed', 'link', 'many'].indexOf(f.left)); continue; }
      write(path, new Uint8Array(f.bytes)); taken += engine.take_file(path.length);
    }
    return { taken };
  }
  if (zip) { write(new Uint8Array(zip)); const taken = engine.take_zip(); return taken < 0 ? { error: { code: 'zip', text: 'this is not a .zip' } } : { taken }; }
  return ask(question);
}
onmessage = ({ data }) => {
  const start = performance.now();
  try {
    const answer = work(data);
    postMessage({ id: data.id, answer, ms: performance.now() - start, memory: engine.memory.buffer.byteLength });
  } catch (e) {
    // A stop in the middle: no memory left, or a mistake in the engine. The page has to start a new worker.
    const code = engine?.memory_is_full?.() ? 'memory' : 'engine_stopped';
    postMessage({ id: data.id, answer: { error: { code, text: String(e) } }, dead: true });
  }
};
