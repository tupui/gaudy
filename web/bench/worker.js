// One bench worker: a kernel that runs until told to stop, as the page's
// workers do (../src/grind/worker.js), but alone: no engine, no finds.

import { SLICE_MS } from '../src/grind/protocol.js';

let glue = null;
let generation = 0;

self.onmessage = async ({ data }) => {
  try {
    if (data.type === 'init') {
      glue = await import(data.glue);
      glue.initSync({ module: data.module });
      self.postMessage({ type: 'ready' });
    } else {
      // A new job or `stop`: either ends the last job's loop.
      generation++;
      if (data.type === 'start') await loop(generation, new glue.Bench(data.kernel, data.index));
    }
  } catch (error) {
    self.postMessage({ type: 'fault', message: String(error?.message ?? error) });
  }
};

async function loop(mine, bench) {
  const { port1, port2 } = new MessageChannel();
  let batches = 1;
  let tried = 0;
  let since = performance.now();
  while (mine === generation) {
    const c0 = performance.now();
    tried += bench.run(batches);
    const now = performance.now();
    if (now - c0 < 10) batches *= 2;
    else if (now - c0 > 40 && batches > 1) batches >>= 1;
    if (now - since >= SLICE_MS) {
      self.postMessage({ type: 'slice', tried, ms: now - since });
      tried = 0;
      since = now;
    }
    await new Promise((resolve) => {
      port1.onmessage = resolve;
      port2.postMessage(0);
    });
  }
  port1.close();
  bench.free();
}
