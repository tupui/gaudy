// Every hit of a few short hunts, re-derived the slow way inside the
// field32+simd bench module (`checkKernel`): the kernels' SIMD128 arithmetic
// as the browser runs it. `make wasm-check` runs it in Node and in Bun.

import { readFileSync } from 'node:fs';

const pkg = new URL('./pkg/field32-simd/', import.meta.url);
const glue = await import(new URL('gaudy.js', pkg).href);
glue.initSync({ module: readFileSync(new URL('gaudy_bg.wasm', pkg)) });

const engine = typeof Bun === 'undefined' ? 'node' : 'bun';
const hunts = [
  ['fast', 'G?A', '', 60],
  ['fast', '', 'Q', 60],
  ['fast', 'GB', '7', 60],
  ['salt', 'C?A', '', 400],
  ['salt', '', 'Q', 400],
];
let bad = false;
for (const [kernel, prefix, suffix, batches] of hunts) {
  const [hits, failed] = glue.checkKernel(kernel, prefix, suffix, batches);
  bad ||= failed > 0 || hits === 0;
  console.log(`${engine} ${glue.build()} ${kernel} ${prefix || '-'}…${suffix || '-'}: ${hits} hits, ${failed} failed`);
}
process.exit(bad ? 1 : 0);
