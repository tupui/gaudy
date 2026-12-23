// One grinder: an engine of the browser module that grinds until told to
// stop, and sells its own finds. Finds leave it as handles only. It yields to
// its event loop about every 20 ms, so messages land fast, and reports what it
// tried and found every SLICE_MS. The last worker may grind on the GPU
// (gpu.js), with the same engine and the same reports.

import { grindOn, openGpu } from './gpu.js';
import { SLICE_MS } from './protocol.js';

/** How often a lost or stalled GPU is opened again, and how long after. */
const GPU_RETRIES = 3;
const GPU_RETRY_MS = 5_000;

let glue = null;
let engine = null;
let running = false;
/** Whether the last start grinds on the GPU, which a resume goes back to. */
let onGpu = false;
let generation = 0;
/** The page's count of starts: slices of an older engine are ignored there. */
let epoch = 0;

/** The page shows it: this worker's engine may be broken, and its finds with it. */
function fault(error) {
  self.postMessage({ type: 'fault', message: String(error?.message ?? error) });
}

self.onmessage = async ({ data }) => {
  try {
    switch (data.type) {
      case 'init':
        glue = await import(data.glue);
        glue.initSync({ module: data.module });
        self.postMessage({ type: 'ready' });
        break;
      case 'start':
        // Ends the last start's loop, even if this start fails.
        running = false;
        epoch = data.epoch;
        engine?.free();
        engine = null;
        engine = new glue.Engine(data.kind, data.deployer);
        onGpu = !!data.gpu;
        if (data.gpu) gpuLoop();
        else loop().catch(fault);
        break;
      case 'hunts':
        engine?.setHunts(data.hunts);
        break;
      case 'stop':
        running = false;
        break;
      case 'resume':
        // the same engine, its finds kept: only the loop starts again
        if (engine && !running) {
          if (onGpu) gpuLoop();
          else loop().catch(fault);
        }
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
    fault(error);
  }
};

/** Adds up what is tried and found, and posts it every SLICE_MS, and what is left when its loop ends. */
function reporter() {
  const mine = engine;
  let tried = 0;
  let finds = [];
  let since = performance.now();
  const send = () => {
    self.postMessage({ type: 'slice', epoch, tried, finds });
    tried = 0;
    finds = [];
    since = performance.now();
  };
  return {
    add(slice) {
      tried += slice.tried;
      finds = finds.concat(slice.finds);
      if (performance.now() - since >= SLICE_MS) send();
    },
    /** A hunt's one find may be in the last slice. Finds of an engine a new start replaced went with it. */
    end() {
      if (engine === mine && tried) send();
    },
  };
}

async function loop() {
  const mine = ++generation;
  running = true;
  const report = reporter();
  // A zero-delay yield: nested setTimeout is clamped to 4 ms, a message is
  // not. Each loop has its own channel: on a shared one, a restarted loop
  // would also wake on the last loop's message, and every wait after it
  // would return a slice early.
  const { port1, port2 } = new MessageChannel();
  const breathe = () =>
    new Promise((resolve) => {
      port1.onmessage = resolve;
      port2.postMessage(0);
    });
  let batches = 1;
  while (running && mine === generation) {
    const c0 = performance.now();
    const slice = engine.grind(batches);
    const took = performance.now() - c0;
    if (took < 10) batches *= 2;
    else if (took > 40 && batches > 1) batches >>= 1;
    report.add(slice);
    await breathe();
  }
  report.end();
  port1.close();
}

/** The GPU once it passed its probe, kept from one start to the next. */
let gpu = null;
let gpuFailures = 0;
/** Ends when the last start's loop has: two would share the GPU's buffers. */
let gpuIdle = Promise.resolve();

function gpuLoop() {
  const mine = ++generation;
  running = true;
  const going = () => running && mine === generation;
  gpuIdle = gpuIdle.then(() => gpuGrind(going)).catch(fault);
}

async function gpuGrind(going) {
  // This start's own: a later start frees it.
  const mine = engine;
  const report = reporter();
  while (going() && gpuFailures <= GPU_RETRIES) {
    try {
      gpu ??= await openGpu(glue);
      if (!going()) return;
      self.postMessage({ type: 'gpu', on: true });
      await grindOn(gpu, mine, going, report.add);
    } catch (error) {
      gpu?.close();
      gpu = null;
      // Anything but a lost or stalled GPU, a wrong answer above all, is final.
      gpuFailures += error?.final === false ? 1 : GPU_RETRIES + 1;
      self.postMessage({ type: 'gpu', on: false, why: String(error?.message ?? error) });
    }
    // Stopped or failed, the jobs it never answered hold the scalars of keys:
    // wiped now, unless this engine is freed, and they went with it.
    if (engine === mine) mine.gpuStop();
    report.end();
    if (going() && gpuFailures <= GPU_RETRIES) await new Promise((resolve) => setTimeout(resolve, GPU_RETRY_MS));
  }
}
