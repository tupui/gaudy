// The phase-1 speed gate: keys per second of every kernel, field build and
// word index, in the worker pool the page will use. `?auto` runs at once,
// `?sustain=300` measures the fast kernel for that many seconds instead.
// Results are shown and posted to the dev server (bench/serve.ts).

import { createPool, poolSize } from '../src/grind/pool.js';

const params = new URLSearchParams(location.search);
const WARM_MS = 1500;
const MEASURE_MS = 3000;
const BUILDS = ['field64', 'field64-simd', 'field32', 'field32-simd'];
const INDEXES = ['none', 'words', 'full'];
const PLAN = [
  ...BUILDS.flatMap((build) => INDEXES.map((index) => ({ build, kernel: 'fast', index }))),
  ...['field32', 'field32-simd'].map((build) => ({ build, kernel: 'ref', index: 'none' })),
  ...['field32', 'field32-simd'].flatMap((build) => INDEXES.map((index) => ({ build, kernel: 'salt', index }))),
];

const out = document.getElementById('out');
const size = Number(params.get('workers')) || poolSize();
document.getElementById('head').textContent =
  `${navigator.userAgent} · ${navigator.hardwareConcurrency} cores · ${size} workers`;

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const pkg = (build, file) => new URL(`./pkg/${build}/${file}`, import.meta.url).href;
const mega = (rate) => (rate / 1e6).toFixed(2);

async function gzipped(url) {
  const raw = await (await fetch(url)).arrayBuffer();
  const stream = new Blob([raw]).stream().pipeThrough(new CompressionStream('gzip'));
  return { raw: raw.byteLength, gzip: (await new Response(stream).arrayBuffer()).byteLength };
}

async function openPool(build, count = size) {
  const pool = await createPool({
    wasmUrl: pkg(build, 'gaudy_bg.wasm'),
    glueUrl: pkg(build, 'gaudy.js'),
    worker: new URL('./worker.js', import.meta.url),
    size: count,
  });
  const ready = await pool.ready;
  return { pool, readyMs: Math.max(...ready.map((r) => r.ms)), label: ready[0].build };
}

// Runs a job on `count` workers: warm up, then sum each worker's own rate.
async function measure(pool, job, count, ms = MEASURE_MS) {
  const per = new Map();
  let setupMs = 0;
  let memory = 0;
  let found = 0;
  let collecting = false;
  const off = pool.listen((i, data) => {
    if (data.type === 'started') {
      setupMs = Math.max(setupMs, data.setupMs);
      memory = Math.max(memory, data.memory);
    } else if (data.type === 'slice' && collecting) {
      const w = per.get(i) ?? { tried: 0, ms: 0 };
      w.tried += data.tried;
      w.ms += data.ms;
      per.set(i, w);
      found += data.found;
    }
  });
  pool.start(job, count);
  await sleep(WARM_MS);
  collecting = true;
  await sleep(ms);
  collecting = false;
  pool.stop();
  off();
  const rate = [...per.values()].reduce((sum, w) => sum + (w.ms ? (w.tried / w.ms) * 1000 : 0), 0);
  return { rate, setupMs, memory, found };
}

function table(head, rows) {
  const t = document.createElement('table');
  t.innerHTML = `<tr>${head.map((h) => `<th>${h}</th>`).join('')}</tr>` +
    rows.map((r) => `<tr>${r.map((c) => `<td>${c}</td>`).join('')}</tr>`).join('');
  out.append(t);
  return t;
}

function line(text, cls = '') {
  const p = document.createElement('div');
  p.textContent = text;
  if (cls) p.className = cls;
  out.append(p);
}

async function matrix() {
  const report = { ua: navigator.userAgent, cores: navigator.hardwareConcurrency, workers: size, rows: [], sizes: {}, scaling: [] };
  for (const build of BUILDS) report.sizes[build] = await gzipped(pkg(build, 'gaudy_bg.wasm'));
  table(['build', 'bytes', 'gzipped'], BUILDS.map((b) => [b, report.sizes[b].raw, report.sizes[b].gzip]));

  const results = table(['build', 'kernel', 'index', 'M keys/s', 'ready ms', 'setup ms', 'memory MB'], []);
  for (const build of BUILDS) {
    const jobs = PLAN.filter((j) => j.build === build);
    if (!jobs.length) continue;
    const { pool, readyMs, label } = await openPool(build);
    for (const job of jobs) {
      const m = await measure(pool, job, size);
      const row = { ...job, label, workers: size, rate: m.rate, readyMs, setupMs: m.setupMs, memory: m.memory, found: m.found };
      report.rows.push(row);
      results.insertAdjacentHTML('beforeend',
        `<tr><td>${label}</td><td>${job.kernel}</td><td>${job.index}</td><td>${mega(m.rate)}</td>` +
        `<td>${readyMs.toFixed(0)}</td><td>${m.setupMs.toFixed(0)}</td><td>${(m.memory / 2 ** 20).toFixed(1)}</td></tr>`);
    }
    pool.close();
  }

  const fastFull = report.rows.filter((r) => r.kernel === 'fast' && r.index === 'full');
  const best = fastFull.reduce((a, b) => (b.rate > a.rate ? b : a));
  const counts = [...new Set([1, 2, 4, 8].filter((n) => n < size).concat(size))];
  const { pool } = await openPool(best.build);
  const scaling = table(['workers', `${best.label} fast full M keys/s`, 'per worker'], []);
  for (const count of counts) {
    const m = await measure(pool, { kernel: 'fast', index: 'full' }, count);
    report.scaling.push({ workers: count, rate: m.rate });
    scaling.insertAdjacentHTML('beforeend', `<tr><td>${count}</td><td>${mega(m.rate)}</td><td>${mega(m.rate / count)}</td></tr>`);
  }
  pool.close();

  const saltBest = Math.max(...report.rows.filter((r) => r.kernel === 'salt' && r.index === 'full').map((r) => r.rate));
  const gate = [
    [`G fast full ${mega(best.rate)} M/s ≥ 10 (desktop)`, best.rate >= 10e6],
    [`C salt full ${mega(saltBest)} M/s ≥ 2 × G`, saltBest >= 2 * best.rate],
    [`gzipped ${report.sizes[best.build].gzip} ≤ 200 KB`, report.sizes[best.build].gzip <= 200 * 1024],
    [`worker start ${(best.readyMs + best.setupMs).toFixed(0)} ms < 300`, best.readyMs + best.setupMs < 300],
  ];
  for (const [text, ok] of gate) line(`${ok ? 'GO   ' : 'NO-GO'} ${text}`, ok ? 'go' : 'nogo');
  report.best = best.build;
  return report;
}

async function sustain(seconds) {
  const build = params.get('build') || 'field32-simd';
  const { pool, label } = await openPool(build);
  const report = { ua: navigator.userAgent, cores: navigator.hardwareConcurrency, workers: size, build: label, sustain: [] };
  const t = table(['second', `${label} fast full M keys/s`], []);
  for (let s = 10; s <= seconds; s += 10) {
    const m = await measure(pool, { kernel: 'fast', index: 'full' }, size, 8500);
    report.sustain.push({ second: s, rate: m.rate });
    t.insertAdjacentHTML('beforeend', `<tr><td>${s}</td><td>${mega(m.rate)}</td></tr>`);
  }
  pool.close();
  const rates = report.sustain.map((r) => r.rate);
  const low = Math.min(...rates);
  line(`${low >= 1e6 ? 'GO   ' : 'NO-GO'} lowest ${mega(low)} M/s ≥ 1 (phone, sustained)`, low >= 1e6 ? 'go' : 'nogo');
  return report;
}

async function run() {
  document.getElementById('run').disabled = true;
  out.textContent = '';
  try {
    const seconds = Number(params.get('sustain'));
    const report = seconds ? await sustain(seconds) : await matrix();
    await fetch('./report', { method: 'POST', body: JSON.stringify(report) }).catch(() => {});
    window.benchReport = report;
  } catch (error) {
    line(`FAULT ${error.message}`, 'nogo');
  }
  document.getElementById('run').disabled = false;
}

document.getElementById('run').onclick = run;
if (params.has('auto')) run();
