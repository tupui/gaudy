// Keys per second of each kernel, alone and on every word list, in the
// worker pool the page uses. `?auto` runs at once, `?workers=4` sets the
// pool, `?sustain=300` measures the `G` kernel for that many seconds
// instead, as a phone slows down once it is warm. Results are shown and
// posted to the bench's server (serve.ts).

import { createPool, poolSize } from '../src/grind/pool.js';

const params = new URLSearchParams(location.search);
const WARM_MS = 1500;
const MEASURE_MS = 3000;
const size = Number(params.get('workers')) || poolSize();
const out = document.getElementById('out');
const button = document.getElementById('run');
document.getElementById('head').textContent =
  `${navigator.userAgent} · ${navigator.hardwareConcurrency} cores · ${size} workers`;

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
let onSlice = () => {};

async function openPool() {
  const pool = await createPool({
    wasmUrl: new URL('./pkg/gaudy_bg.wasm', import.meta.url),
    glueUrl: new URL('./pkg/gaudy.js', import.meta.url).href,
    worker: new URL('./worker.js', import.meta.url),
    size,
  });
  await pool.ready;
  pool.listen((i, data) => data.type === 'slice' && onSlice(i, data));
  return pool;
}

/** A job's rate on `count` workers, the sum of their own. */
async function measure(pool, job, count = size, ms = MEASURE_MS) {
  const workers = new Map();
  pool.start(job, count);
  await sleep(WARM_MS);
  onSlice = (i, { tried, ms }) => {
    const w = workers.get(i) ?? { tried: 0, ms: 0 };
    workers.set(i, { tried: w.tried + tried, ms: w.ms + ms });
  };
  await sleep(ms);
  onSlice = () => {};
  pool.stop();
  return [...workers.values()].reduce((sum, w) => sum + (w.tried / w.ms) * 1000, 0);
}

function show(text) {
  out.append(Object.assign(document.createElement('div'), { textContent: text }));
}

async function run() {
  button.disabled = true;
  out.textContent = '';
  const report = { ua: navigator.userAgent, cores: navigator.hardwareConcurrency, workers: size, rates: {} };
  const note = (what, rate) => {
    report.rates[what] = rate;
    show(`${what}: ${(rate / 1e6).toFixed(1)} M/s`);
  };
  try {
    const pool = await openPool();
    const page = { kernel: 'fast', index: 'full' };
    const seconds = Number(params.get('sustain'));
    for (let s = 10; s <= seconds; s += 10) note(`${s} s`, await measure(pool, page, size, 8500));
    if (!seconds) {
      for (const kernel of ['fast', 'salt']) {
        for (const index of ['none', 'full']) note(`${kernel} ${index}`, await measure(pool, { kernel, index }));
      }
      for (const n of [1, 2, 4].filter((n) => n < size)) note(`fast full, ${n} workers`, await measure(pool, page, n));
    }
    await fetch('./report', { method: 'POST', body: JSON.stringify(report) });
  } catch (error) {
    show(`FAILED ${error.message}`);
  }
  button.disabled = false;
}

button.onclick = run;
if (params.has('auto')) run();
