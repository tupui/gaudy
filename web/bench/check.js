// The kernels inside the bench module (`checkKernel`): their SIMD128
// arithmetic as the browser runs it. `make wasm-check` runs this in Node and
// in Bun. For each hunt:
// - every hit is derived again the slow way, so a wrong one fails;
// - the hits are as many as the odds give, within five standard deviations,
//   so the keys a kernel misses show too: 3% of them are over five.

import { readFileSync } from 'node:fs';

const pkg = new URL('./pkg/', import.meta.url);
const glue = await import(new URL('gaudy.js', pkg).href);
glue.initSync({ module: readFileSync(new URL('gaudy_bg.wasm', pkg)) });

const engine = typeof Bun === 'undefined' ? 'node' : 'bun';
// [kernel, prefix, suffix, bits, tails per key, batches]: a few hits per
// batch at most, below the 16 a G batch stops at.
const hunts = [
  ['fast', 'G?AB', '', 10, 1, 15000],
  ['fast', 'GBXY', '', 12, 1, 60000],
  ['fast', '', 'QZ', 10, 2, 8000],
  ['fast', '', 'Q?Z??????', 10, 2, 8000],
  ['fast', 'GB', '7A', 12, 2, 30000],
  ['salt', 'C?AB', '', 10, 1, 30000],
  ['salt', 'CB', '7A', 12, 1, 120000],
  ['salt-contract', 'C?AB', '', 10, 1, 30000],
  ['salt-contract', '', 'QZ', 10, 1, 30000],
  ['salt-contract', '', 'Q?Z??????', 10, 1, 30000],
];
let bad = false;
for (const [kernel, prefix, suffix, bits, tails, batches] of hunts) {
  const [tried, hits, failed] = glue.checkKernel(kernel, prefix, suffix, batches);
  const expected = (tried * tails) / 2 ** bits;
  const off = (hits - expected) / Math.sqrt(expected);
  const ok = failed === 0 && Math.abs(off) < 5;
  bad ||= !ok;
  console.log(
    `${ok ? '✓' : '✗'} ${engine} ${kernel} ${prefix || '-'}…${suffix || '-'}: ` +
      `${hits} hits, ${Math.round(expected)} expected (${off.toFixed(1)}σ), ${failed} failed`,
  );
}
process.exit(bad ? 1 : 0);
