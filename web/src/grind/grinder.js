// The page's grinder: a pool of engine workers for one kind (G, or C for one
// deployer). It merges their slices into a rate and a stream of finds, and
// gives each find an engine to sell it through, in the worker that holds it.
//
// On a desktop with WebGPU, one more worker, the last, grinds `G` on the GPU
// (gpu.js). It only adds to the others: without a GPU that works, it idles.
// Phones and tablets never use theirs, which would cost heat and battery.
// `backend` picks one side, to test it or to turn a GPU off: `cpu` or `gpu`.

import { createPool, handheld, poolSize } from './pool.js';

export async function createGrinder({ wasmUrl, glueUrl, backend, onSlice, onGpu, onFault }) {
  const gpu = backend === 'gpu' || (backend !== 'cpu' && 'gpu' in navigator && !handheld());
  const cpus = backend === 'gpu' ? 0 : poolSize();
  const pool = await createPool({ wasmUrl, glueUrl, size: cpus + (gpu ? 1 : 0) });
  await pool.ready;
  let hunts = [];
  /** How many workers the last start uses, the first ones. */
  let grinding = 0;
  let resting = false;
  // Only theirs: while the others grind `C`, the GPU's worker keeps its last
  // `G` engine, with its finds, and a `G` engine refuses a `C` hunt.
  const sendHunts = () => {
    for (let i = 0; i < grinding; i++) pool.post(i, { type: 'hunts', hunts });
  };
  // Handles restart with each engine: a slice from before the last start is
  // dropped whole, so its handles never meet the new engine's.
  let epoch = 0;

  pool.listen((worker, data) => {
    if (data.type === 'slice' && data.epoch === epoch) {
      onSlice({ tried: data.tried, finds: data.finds.map((find) => ({ ...find, worker })) });
    } else if (data.type === 'gpu') {
      onGpu({ on: data.on, why: data.why });
    } else if (data.type === 'fault') {
      onFault(data.message);
    }
  });

  return {
    /** Starts grinding `kind` (`G`, or `C` for `deployer`); finds of a previous start are dropped. */
    start(kind, deployer) {
      pool.start({ kind, deployer, epoch: ++epoch }, cpus);
      grinding = cpus;
      if (gpu && kind === 'G') {
        pool.post(cpus, { type: 'start', kind, epoch, gpu: true });
        grinding++;
      }
      sendHunts();
      if (resting) pool.stop();
    },
    hunts(next) {
      hunts = next;
      sendHunts();
    },
    /** Nothing to grind until the next start. */
    stop() {
      grinding = 0;
      pool.stop();
    },
    /** Rests the workers, or sets them going again: the same engines, whose finds stay for sale all along. */
    rest(on) {
      resting = on;
      for (let i = 0; i < grinding; i++) pool.post(i, { type: on ? 'stop' : 'resume' });
    },
    /** The engine holding `find`: what the sale flows call. */
    engineFor(find) {
      const sell = (method) => (...args) => pool.request(find.worker, { type: 'sell', method, args });
      return {
        sellAccount: sell('sellAccount'),
        sellContract: sell('sellContract'),
        forget: (handle) => pool.post(find.worker, { type: 'forget', handle }),
      };
    },
    /** Drops finds the page no longer shows. */
    forget(find) {
      pool.post(find.worker, { type: 'forget', handle: find.handle });
    },
  };
}
