// One bench worker: a WebAssembly instance that runs a kernel until told to stop.
// It yields to its event loop between chunks of about 20 ms, so `stop` lands
// fast, and reports what it tried every SLICE_MS.

import { SLICE_MS } from '../src/grind/protocol.js';

let glue = null;
let memory = null;
let bench = null;
let running = false;

// A zero-delay yield: nested setTimeout is clamped to 4 ms, a message is not.
const channel = new MessageChannel();
const breathe = () =>
  new Promise((resolve) => {
    channel.port1.onmessage = resolve;
    channel.port2.postMessage(0);
  });

self.onmessage = async ({ data }) => {
  try {
    if (data.type === 'init') {
      const t0 = performance.now();
      glue = await import(data.glue);
      memory = glue.initSync({ module: data.module }).memory;
      self.postMessage({ type: 'ready', build: glue.build(), ms: performance.now() - t0 });
    } else if (data.type === 'start') {
      await start(data);
    } else if (data.type === 'stop') {
      running = false;
    } else if (data.type === 'close') {
      running = false;
      bench?.free();
      self.close();
    }
  } catch (error) {
    self.postMessage({ type: 'fault', message: String(error?.message ?? error) });
  }
};

async function start({ kernel, index }) {
  running = false;
  await breathe();
  bench?.free();
  const t0 = performance.now();
  bench = new glue.Bench(kernel, index);
  self.postMessage({ type: 'started', setupMs: performance.now() - t0, memory: memory.buffer.byteLength });

  running = true;
  let batches = 1;
  let tried = 0;
  let found = bench.found();
  let since = performance.now();
  while (running) {
    const c0 = performance.now();
    tried += bench.run(batches);
    const took = performance.now() - c0;
    if (took < 10) batches *= 2;
    else if (took > 40 && batches > 1) batches >>= 1;
    const now = performance.now();
    if (now - since >= SLICE_MS) {
      self.postMessage({ type: 'slice', tried, ms: now - since, found: bench.found() - found });
      tried = 0;
      found = bench.found();
      since = now;
    }
    await breathe();
  }
}
