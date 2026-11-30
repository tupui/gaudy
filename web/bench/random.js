// The built module with its random generator in our hands: where its keys and
// salts come from, and what it does when the generator is broken. Part of
// `make wasm-check`, in Node and in Bun. Each case runs in a process of its
// own, since a module that stops stays stopped:
// - `real`, twice: no address in common, and each GPU job draws its own start;
// - `replay`, twice: a stream that never changes gives the same addresses, so
//   nothing but `crypto.getRandomValues` goes into them;
// - the generators that fail or are broken: the module stops. Those that only
//   show it by repeating may give an address before they do.

import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const hash = (text) => createHash('sha256').update(text).digest();
/** Byte `at` of the `n`th draw. */
const GENERATORS = {
  replay: (n, at) => hash(`${n}/${at >> 5}`)[at & 31],
  zeros: () => 0,
  ones: () => 255,
  few: (n, at) => (n * 7 + at) & 3,
  stuck: (n, at) => hash(`stuck/${at >> 5}`)[at & 31],
  cycle: (n, at) => hash(`cycle/${n % 3}/${at >> 5}`)[at & 31],
};
const FAILS = { never: 0, later: 12 };

const engine = typeof Bun === 'undefined' ? 'node' : 'bun';
const mode = process.argv[2];
if (mode) await run(mode);
else check();

async function run(mode) {
  const real = crypto.getRandomValues.bind(crypto);
  let draws = 0;
  Object.defineProperty(crypto, 'getRandomValues', {
    value(view) {
      const out = new Uint8Array(view.buffer, view.byteOffset, view.byteLength);
      if (mode in FAILS && draws >= FAILS[mode]) throw new Error('no randomness');
      if (mode in GENERATORS) out.forEach((_, at) => (out[at] = GENERATORS[mode](draws, at)));
      else real(out);
      draws++;
      return view;
    },
  });
  const pkg = new URL('./pkg/', import.meta.url);
  const glue = await import(new URL('gaudy.js', pkg).href);
  glue.initSync({ module: readFileSync(new URL('gaudy_bg.wasm', pkg)) });
  const found = [];
  const hunt = (engine, prefix, count) => {
    engine.setHunts([{ id: 1, prefix, suffix: '' }]);
    const before = found.length;
    while (found.length - before < count) for (const f of engine.grind(1).finds) if (f.hunt === 1) found.push(f.address);
  };
  let stopped = null;
  try {
    const g = new glue.Engine('G');
    hunt(g, 'G?QZ', 40);
    for (let job = 0; job < 4; job++) {
      const before = draws;
      found.push(hash(g.gpuJob(1).centers).toString('hex'));
      if (draws === before) throw new Error('a GPU job without randomness of its own');
    }
    hunt(new glue.Engine('C', 'GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN7'), 'C?QZ', 10);
  } catch (error) {
    stopped = String(error?.message ?? error);
  }
  console.log(JSON.stringify({ found, stopped, draws }));
}

function check() {
  const outcome = (mode) => {
    const { stdout, stderr, error } = spawnSync(process.execPath, [fileURLToPath(import.meta.url), mode], {
      encoding: 'utf8',
      timeout: 60_000,
    });
    if (error || !stdout) throw new Error(`${mode}: ${error?.message ?? stderr}`);
    return JSON.parse(stdout);
  };
  let bad = false;
  const say = (ok, what) => {
    bad ||= !ok;
    console.log(`${ok ? '✓' : '✗'} ${engine} ${what}`);
  };
  const [a, b] = [outcome('real'), outcome('real')];
  say(!a.stopped && !b.stopped && !a.found.some((x) => b.found.includes(x)), `real: ${a.found.length} and ${b.found.length} results, none in common`);
  const [c, d] = [outcome('replay'), outcome('replay')];
  say(!c.stopped && JSON.stringify(c) === JSON.stringify(d), `replay: the same ${c.found.length} results twice, from ${c.draws} draws`);
  for (const mode of ['never', 'zeros', 'ones', 'few', 'stuck']) {
    const { found, stopped } = outcome(mode);
    say(stopped && !found.length, `${mode}: stopped, ${found.length} results`);
  }
  for (const mode of ['later', 'cycle']) {
    const { found, stopped, draws } = outcome(mode);
    say(!!stopped, `${mode}: stopped at draw ${draws}, after ${found.length} results`);
  }
  process.exit(bad ? 1 : 0);
}
