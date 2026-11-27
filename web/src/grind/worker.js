// One grinder: an engine of the browser module that grinds until told to
// stop, and sells its own finds. Finds leave it as handles only. It yields to
// its event loop about every 20 ms, so messages land fast, and reports what it
// tried and found every SLICE_MS.

import { SLICE_MS } from './protocol.js';

let glue = null;
let engine = null;
let running = false;
let generation = 0;
/** The page's count of starts: slices of an older engine are ignored there. */
let epoch = 0;

// A zero-delay yield: nested setTimeout is clamped to 4 ms, a message is not.
const channel = new MessageChannel();
const breathe = () =>
  new Promise((resolve) => {
    channel.port1.onmessage = resolve;
    channel.port2.postMessage(0);
  });

self.onmessage = async ({ data }) => {
  try {
    switch (data.type) {
      case 'init': {
        const t0 = performance.now();
        glue = await import(data.glue);
        glue.initSync({ module: data.module });
        self.postMessage({ type: 'ready', build: glue.build(), ms: performance.now() - t0 });
        break;
      }
      case 'start':
        epoch = data.epoch;
        engine?.free();
        engine = new glue.Engine(data.kind, data.deployer);
        loop();
        break;
      case 'hunts':
        engine?.setHunts(data.hunts);
        break;
      case 'stop':
        running = false;
        break;
      case 'forget':
        engine?.forget(data.handle);
        break;
      case 'sell':
        try {
          self.postMessage({ id: data.id, value: engine[data.method](...data.args) });
        } catch (error) {
          self.postMessage({ id: data.id, error: { name: error?.name ?? 'Error', message: String(error?.message ?? error) } });
        }
        break;
    }
  } catch (error) {
    self.postMessage({ type: 'fault', message: String(error?.message ?? error) });
  }
};

async function loop() {
  const mine = ++generation;
  running = true;
  let batches = 1;
  let tried = 0;
  let finds = [];
  let since = performance.now();
  while (running && mine === generation) {
    const c0 = performance.now();
    const slice = engine.grind(batches);
    tried += slice.tried;
    finds = finds.concat(slice.finds);
    const took = performance.now() - c0;
    if (took < 10) batches *= 2;
    else if (took > 40 && batches > 1) batches >>= 1;
    const now = performance.now();
    if (now - since >= SLICE_MS) {
      self.postMessage({ type: 'slice', epoch, tried, ms: now - since, finds });
      tried = 0;
      finds = [];
      since = now;
    }
    await breathe();
  }
}
