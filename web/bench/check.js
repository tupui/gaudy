// The kernels inside the field32+simd bench module (`checkKernel`): their
// SIMD128 arithmetic as the browser runs it. `make wasm-check` runs this in
// Node and in Bun. For each hunt:
// - every hit is re-derived the slow way, so a wrong one fails;
// - the hits are as many as the odds give, within five standard deviations,
//   so the keys a kernel misses show too: one lane in eight is over six.

import { readFileSync } from 'node:fs';

const pkg = new URL('./pkg/field32-simd/', import.meta.url);
const glue = await import(new URL('gaudy.js', pkg).href);
glue.initSync({ module: readFileSync(new URL('gaudy_bg.wasm', pkg)) });

const engine = typeof Bun === 'undefined' ? 'node' : 'bun';
// [kernel, prefix, suffix, bits, tails per key, batches]: a few hits per
// batch at most, below the 16 a G batch stops at.
const hunts = [
  ['fast', 'G?AB', '', 10, 1, 1500],
  ['fast', 'GBXY', '', 12, 1, 6000],
  ['fast', '', 'QZ', 10, 2, 800],
  ['fast', 'GB', '7A', 12, 2, 3000],
  ['salt', 'C?AB', '', 10, 1, 3000],
  ['salt', 'CBXY', '', 12, 1, 12000],
  ['salt', '', 'QZ', 10, 1, 3000],
  ['salt', 'CA', 'QZ7', 17, 1, 300000],
];
let bad = false;
for (const [kernel, prefix, suffix, bits, tails, batches] of hunts) {
  const [tried, hits, failed] = glue.checkKernel(kernel, prefix, suffix, batches);
  const expected = (tried * tails) / 2 ** bits;
  const off = (hits - expected) / Math.sqrt(expected);
  const ok = failed === 0 && Math.abs(off) < 5;
  bad ||= !ok;
  console.log(
    `${ok ? '✓' : '✗'} ${engine} ${glue.build()} ${kernel} ${prefix || '-'}…${suffix || '-'}: ` +
      `${hits} hits, ${Math.round(expected)} expected (${off.toFixed(1)}σ), ${failed} failed`,
  );
}
process.exit(bad ? 1 : 0);
