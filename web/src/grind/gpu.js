// A worker's GPU: it runs the engine's jobs through the shader and gives the
// records back. It only adds to the other workers, which grind without it, so
// everything here may fail: no WebGPU, no real GPU, a shader that does not
// compile, a device lost or stalled. Each throws, and the worker goes without.
//
// A GPU can also compute wrongly and look fine, since the engine drops what
// does not check. So before it grinds it has to pass a probe: for a job of
// keys only the test uses, exactly the records the engine's own kernel finds.

import { HUNTS, LIMBS, RECORD, shader } from './shader.js';

/** The most centers in a job: 2048 take 42 MB, which any WebGPU device has, and 10 ms on an Apple M1. */
const CENTERS = 2048;
/** Three field elements each, for a center as for a point of the table. */
const CENTER = 3 * LIMBS;
/**
 * Records a job can hold. A hunt whose test is the loosest the GPU takes, 10
 * bits (`Pattern::gpu`), fills half of them in the largest job. One of a
 * letter or two overflows them, and the rest is dropped.
 */
const CAPACITY = 4096;
const WORKGROUP = 64;
/** A job shorter than the first doubles the next one, one longer than the second halves it: the page draws in between. */
const JOB_MS = [7, 16];
/** What a step may take before the GPU is given up. */
const OPEN_MS = 20_000;
const STALL_MS = 5_000;
/** A GPU that does fewer keys per second in its first seconds is not worth the frames it costs. */
const MIN_RATE = 10e6;
const TRIAL_MS = 3_000;

// The probe's hunts ask every filter of the shader: a start, an end and, with
// the engine's index, the words. About 400 records in its 131,072 keys.
const PROBE_CENTERS = 256;
const PROBE_HUNTS = [
  { id: 1, prefix: 'G?AB', suffix: '' },
  { id: 2, prefix: '', suffix: 'QZ' },
];

/** Why there is no GPU, in short: a compiler may quote the whole shader. `final`: trying again would not help. */
export class NoGpu extends Error {
  constructor(message, final = true) {
    super(message.split('\n')[0].slice(0, 200));
    this.final = final;
  }
}

function within(promise, ms, what) {
  let timer;
  const late = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new NoGpu(`${what} took over ${ms / 1000} s`, false)), ms);
  });
  return Promise.race([promise, late]).finally(() => clearTimeout(timer));
}

/** Opens the GPU and probes it with an engine of its own. Throws {@link NoGpu}. */
export async function openGpu(glue) {
  const engine = new glue.Engine('G');
  const opening = setUp(engine.gpuSetup());
  try {
    const gpu = await within(opening, OPEN_MS, 'opening the GPU');
    engine.setHunts(PROBE_HUNTS);
    const records = await gpu.run(gpu.slots[0], engine.gpuProbe(PROBE_CENTERS), engine.gpuHunts());
    if (!engine.gpuProbed(records)) throw new NoGpu('the GPU failed its probe');
    return gpu;
  } catch (error) {
    // Even if it only opens later.
    opening.then((gpu) => gpu.close(), () => {});
    throw error instanceof NoGpu ? error : new NoGpu(String(error?.message ?? error));
  } finally {
    engine.free();
  }
}

async function setUp(parts) {
  const adapter = await self.navigator.gpu?.requestAdapter({ powerPreference: 'high-performance' });
  if (!adapter) throw new NoGpu('no WebGPU here');
  if (adapter.info?.isFallbackAdapter ?? adapter.isFallbackAdapter) throw new NoGpu('only a software GPU');
  const device = await adapter.requestDevice();
  try {
    return await load(device, parts);
  } catch (error) {
    device.destroy();
    throw error;
  }
}

/** The kernel and its buffers on `device`. */
async function load(device, { half, table, filters }) {
  // A lost device, or any error it reports, ends whatever waits on it.
  let broken = null;
  let breakNow;
  const failure = new Promise((_, reject) => {
    breakNow = (error) => {
      broken ??= error;
      reject(broken);
    };
  });
  failure.catch(() => {});
  device.lost.then(({ message }) => breakNow(new NoGpu(`the GPU was lost: ${message}`, false)));
  device.addEventListener('uncapturederror', ({ error }) => breakNow(new NoGpu(`GPU error: ${error.message}`)));

  const pipeline = await Promise.race([
    device.createComputePipelineAsync({
      layout: 'auto',
      compute: { module: device.createShaderModule({ code: shader({ half, workgroup: WORKGROUP }) }), entryPoint: 'main' },
    }),
    failure,
  ]);

  const { STORAGE, UNIFORM, COPY_SRC, COPY_DST, MAP_READ } = GPUBufferUsage;
  const buffer = (size, usage) => device.createBuffer({ size, usage });
  const filled = (data) => {
    const b = buffer(data.byteLength, STORAGE | COPY_DST);
    device.queue.writeBuffer(b, 0, data);
    return b;
  };
  const foundBytes = 4 + CAPACITY * RECORD * 4;
  const shared = { table: filled(table), prefix: buffer(CENTERS * half * LIMBS * 4, STORAGE), filters: filled(filters) };
  // Two jobs at a time, so the GPU never waits for this worker.
  const slots = [0, 1].map(() => {
    const own = {
      centers: buffer(CENTERS * CENTER * 4, STORAGE | COPY_DST),
      found: buffer(foundBytes, STORAGE | COPY_SRC | COPY_DST),
      params: buffer(16 + HUNTS * 16, UNIFORM | COPY_DST),
      back: buffer(foundBytes, MAP_READ | COPY_DST),
    };
    const bound = [shared.table, own.centers, shared.prefix, shared.filters, own.found, own.params];
    own.group = device.createBindGroup({
      layout: pipeline.getBindGroupLayout(0),
      entries: bound.map((b, binding) => ({ binding, resource: { buffer: b } })),
    });
    return own;
  });

  return {
    slots,
    /** Runs a job, its centers' constants and the hunts as the engine gives them; resolves with its records. */
    async run(slot, centers, hunts) {
      if (broken) throw broken;
      const count = centers.length / CENTER;
      const hunted = hunts.length / 4;
      if (hunted > HUNTS) throw new NoGpu('too many hunts');
      const params = new Uint32Array(4 + HUNTS * 4);
      params.set([count, CENTERS, CAPACITY, hunted]);
      params.set(hunts, 4);
      device.queue.writeBuffer(slot.centers, 0, centers);
      device.queue.writeBuffer(slot.params, 0, params);
      device.queue.writeBuffer(slot.found, 0, new Uint32Array(1));
      const encoder = device.createCommandEncoder();
      const pass = encoder.beginComputePass();
      pass.setPipeline(pipeline);
      pass.setBindGroup(0, slot.group);
      pass.dispatchWorkgroups(Math.ceil(count / WORKGROUP));
      pass.end();
      encoder.copyBufferToBuffer(slot.found, 0, slot.back, 0, foundBytes);
      device.queue.submit([encoder.finish()]);
      // A read refused is a lost device, which may only say so later.
      const read = slot.back.mapAsync(GPUMapMode.READ).catch(({ message }) => {
        throw new NoGpu(`the GPU's answer cannot be read: ${message}`, false);
      });
      await within(Promise.race([read, failure]), STALL_MS, 'a GPU job');
      const found = new Uint32Array(slot.back.getMappedRange());
      const records = found.slice(1, 1 + Math.min(found[0], CAPACITY) * RECORD);
      slot.back.unmap();
      return records;
    },
    close: () => device.destroy(),
  };
}

/**
 * Grinds `engine`'s jobs on `gpu` for as long as `going()`, which turns false
 * before the engine is freed. `report({tried, finds})` after each job.
 */
export async function grindOn(gpu, engine, going, report) {
  let centers = 128;
  let tried = 0;
  let trial = true;
  const started = performance.now();
  await Promise.all(
    gpu.slots.map(async (slot) => {
      while (going()) {
        const { id, centers: constants } = engine.gpuJob(centers);
        const t0 = performance.now();
        const records = await gpu.run(slot, constants, engine.gpuHunts());
        if (!going()) return;
        const done = engine.gpuDone(id, records);
        report(done);
        // Two jobs share the GPU, so each takes about half of what it waits.
        const ms = (performance.now() - t0) / gpu.slots.length;
        if (ms < JOB_MS[0]) centers = Math.min(CENTERS, centers * 2);
        else if (ms > JOB_MS[1]) centers = Math.max(WORKGROUP, centers >> 1);
        // Once, at first: later it may only be busy, or the computer have slept.
        tried += done.tried;
        const ran = performance.now() - started;
        if (trial && ran > TRIAL_MS) {
          trial = false;
          if ((tried * 1000) / ran < MIN_RATE) throw new NoGpu('the GPU is slower than a worker');
        }
      }
    }),
  );
}
