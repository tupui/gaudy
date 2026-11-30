// The GPU's `G` kernel, as WGSL: the batch of crates/fast (its module doc has
// the formula), one center per invocation. It sees public points only: the
// centers' constants, the table of `j·B` and the filters. It answers with
// positions and the `y` found there; the module, which alone knows the
// scalars, works out each key and checks it.
//
// WGSL multiplies 32 bits to 32, so a field element is 20 limbs of 13 bits,
// and 2^260 = 608. A product's columns add up to 20 terms. With one operand
// tight (every limb below 8192, but limb 1, up to 8327) and the other tight, a
// sum or a difference (up to 24709), a column and its carry stay below
// 4.04e9, inside 32 bits.
//
// Everything on limbs is written out, term by term, on a struct of 20 fields:
// in loops over an array, GPU compilers keep the limbs in memory. And it has
// to be a struct: Safari 27 turns an array built from its values into Metal
// that its own compiler refuses.

/** A field element takes this many words, in every buffer. */
export const LIMBS = 20;
/** A record: a position, then the eight words of `y`. */
export const RECORD = 9;
/** The most hunts a job can carry. */
export const HUNTS = 4;
/** Where the checksum's table starts in the module's filters, past the words' bitmaps. */
const CHECKSUMS = 3 << 15;
const limbs = Array.from({ length: LIMBS }, (_, i) => i);
const F = (f) => `F(${limbs.map(f).join(', ')})`;
/** Limb `i` of `x`. */
const l = (x, i) => `${x}.l${i}`;

/** 64p, limb by limb above any tight limb: added before a subtraction. */
const BIAS = limbs.map((i) => (i ? 16382 : 15168));

/** Carries the 39 columns `c0`…`c38` of a product, then folds them: a tight element. */
function reduce() {
  const out = [`  var t = c0;`, `  let d0 = t & 8191u;`];
  for (let k = 1; k < 2 * LIMBS - 1; k++) out.push(`  t = c${k} + (t >> 13u);`, `  let d${k} = t & 8191u;`);
  out.push(`  let d${2 * LIMBS - 1} = t >> 13u;`);
  for (const i of limbs) {
    out.push(`  t = d${i} + 608u * d${i + LIMBS}${i ? ' + (t >> 13u)' : ''};`, `  let r${i} = t & 8191u;`);
  }
  out.push(`  let e = r0 + 608u * (t >> 13u);`);
  out.push(`  return ${F((i) => (i === 0 ? 'e & 8191u' : i === 1 ? 'r1 + (e >> 13u)' : `r${i}`))};`);
  return out.join('\n');
}

function product() {
  const columns = [];
  for (let k = 0; k < 2 * LIMBS - 1; k++) {
    const terms = limbs.filter((i) => k - i >= 0 && k - i < LIMBS).map((i) => `${l('a', i)} * ${l('b', k - i)}`);
    columns.push(`  let c${k} = ${terms.join(' + ')};`);
  }
  return columns.join('\n');
}

function square() {
  const columns = [];
  for (let k = 0; k < 2 * LIMBS - 1; k++) {
    const pairs = limbs.filter((i) => i < k - i && k - i < LIMBS).map((i) => `${l('a', i)} * ${l('a', k - i)}`);
    const twice = pairs.length ? `2u * (${pairs.join(' + ')})` : '';
    const middle = k % 2 ? '' : `${l('a', k / 2)} * ${l('a', k / 2)}`;
    columns.push(`  let c${k} = ${[twice, middle].filter(Boolean).join(' + ')};`);
  }
  return columns.join('\n');
}

/** Carries `y` from `e` on, its top bits already folded, and packs it into eight words. */
function pack() {
  const out = [];
  for (const i of limbs) {
    const limb = i === 0 ? 'e' : i === LIMBS - 1 ? '(y.l19 & 0xffu)' : l('y', i);
    out.push(`  let s${i} = ${limb}${i ? ` + (s${i - 1} >> 13u)` : ''};`);
  }
  out.push('  var out: array<u32, 8>;');
  for (let w = 0; w < 8; w++) {
    const parts = limbs
      .filter((i) => 13 * i < 32 * (w + 1) && 13 * (i + 1) > 32 * w)
      .map((i) => {
        const limb = i === LIMBS - 1 ? `s${i}` : `(s${i} & 8191u)`;
        const shift = 13 * i - 32 * w;
        return shift === 0 ? limb : shift > 0 ? `(${limb} << ${shift}u)` : `(${limb} >> ${-shift}u)`;
      });
    out.push(`  out[${w}] = ${parts.join(' | ')};`);
  }
  out.push('  return out;');
  return out.join('\n');
}

/**
 * The kernel over `half` table points: each invocation looks at the
 * `2 × half` keys around its center, the center itself left out.
 */
export function shader({ half, workgroup }) {
  return /* wgsl */ `
struct F { ${limbs.map((i) => `l${i}: u32`).join(', ')} };

struct Params {
  centers: u32,        // in this dispatch
  stride: u32,         // centers the prefix buffer is laid out for
  capacity: u32,       // records \`found\` can hold
  hunts: u32,
  hunt: array<vec4<u32>, ${HUNTS}>,  // Pattern::gpu: masks and values of a start and a tail
};
struct Found {
  count: atomic<u32>,
  record: array<u32>,
};

@group(0) @binding(0) var<storage, read> table: array<u32>;
@group(0) @binding(1) var<storage, read> centers: array<u32>;
@group(0) @binding(2) var<storage, read_write> prefix: array<u32>;
@group(0) @binding(3) var<storage, read> bitmaps: array<u32>;
@group(0) @binding(4) var<storage, read_write> found: Found;
@group(0) @binding(5) var<uniform> params: Params;

fn mul(a: F, b: F) -> F {
${product()}
${reduce()}
}

fn sqr(a: F) -> F {
${square()}
${reduce()}
}

fn add(a: F, b: F) -> F {
  return ${F((i) => `${l('a', i)} + ${l('b', i)}`)};
}

fn sub(a: F, b: F) -> F {
  return ${F((i) => `${l('a', i)} + ${BIAS[i]}u - ${l('b', i)}`)};
}

fn sqr_n(a: F, n: u32) -> F {
  var x = a;
  for (var i = 0u; i < n; i++) { x = sqr(x); }
  return x;
}

// z^(p-2), the chain of crates/fast's field.rs.
fn invert(z: F) -> F {
  var t0 = sqr(z);
  var t1 = mul(z, sqr(sqr(t0)));
  t0 = mul(t0, t1);
  t1 = mul(t1, sqr(t0));
  t1 = mul(sqr_n(t1, 5u), t1);
  var t2 = mul(sqr_n(t1, 10u), t1);
  t2 = mul(sqr_n(t2, 20u), t2);
  t1 = mul(sqr_n(t2, 10u), t1);
  t2 = mul(sqr_n(t1, 50u), t1);
  t2 = mul(sqr_n(t2, 100u), t2);
  t1 = mul(sqr_n(t2, 50u), t1);
  return mul(sqr_n(t1, 5u), t0);
}

// Part \`part\` of table point \`j\`: y, w or y².
fn entry(j: u32, part: u32) -> F {
  let at = (3u * j + part) * ${LIMBS}u;
  return ${F((i) => `table[at + ${i}u]`)};
}

// Part \`part\` of center \`id\`: κ, then what y and w are multiplied by.
fn center(id: u32, part: u32) -> F {
  let at = (3u * id + part) * ${LIMBS}u;
  return ${F((i) => `centers[at + ${i}u]`)};
}

fn load(j: u32, id: u32) -> F {
  let at = j * ${LIMBS}u;
  return ${F((i) => `prefix[(at + ${i}u) * params.stride + id]`)};
}

fn store(j: u32, id: u32, x: F) {
  let at = j * ${LIMBS}u;
${limbs.map((i) => `  prefix[(at + ${i}u) * params.stride + id] = ${l('x', i)};`).join('\n')}
}

fn bit(map: u32, key: u32) -> bool {
  return ((bitmaps[map * 32768u + (key >> 5u)] >> (key & 31u)) & 1u) == 1u;
}

// WordIndex::head: the four characters at a start, then the five or six,
// hashed as WordIndex::long hashes them.
fn word(map: u32, four: u32, five: u32, six: u32) -> bool {
  return bit(map, four)
    && (bit(2u, ((five | 0x40000000u) * 0x9e3779b1u) >> 12u) || bit(2u, ((six | 0x80000000u) * 0x9e3779b1u) >> 12u));
}

// layout::tail of an even \`x\`: the last four characters, checksum and all.
fn tail(y: array<u32, 8>) -> u32 {
  var bytes = y;
  var crc = 0u;
  for (var i = 0u; i < 32u; i++) {
    crc ^= bitmaps[${CHECKSUMS}u + 256u * i + ((bytes[i >> 2u] >> (8u * (i & 3u))) & 0xffu)];
  }
  return (((bytes[7] >> 24u) & 0xfu) << 16u) | ((crc & 0xffu) << 8u) | (crc >> 8u);
}

// Reports \`y\` at \`position\` if a word may start it, or a hunt match it under
// either sign of \`x\`. Its first 32 bits are canonical once what is above
// 2^255 is folded back (unless y is below 19); only a suffix needs more.
fn look(position: u32, y: F) {
  let e = y.l0 + 19u * (y.l19 >> 8u);
  let low = e + (y.l1 << 13u) + (y.l2 << 26u);
  let first = ((low & 0xffu) << 24u) | ((low & 0xff00u) << 8u) | ((low >> 8u) & 0xff00u) | (low >> 24u);
  var wanted = word(0u, first >> 15u, first >> 10u, first >> 5u)
    || word(1u, (first >> 10u) & 0xfffffu, (first >> 5u) & 0x1ffffffu, first & 0x3fffffffu);
  var tails = false;
  for (var h = 0u; h < params.hunts; h++) {
    let hunt = params.hunt[h];
    if (((first ^ hunt.y) & hunt.x) == 0u) {
      if (hunt.z == 0u) { wanted = true; } else { tails = true; }
    }
  }
  if (!wanted && !tails) { return; }
  let whole = pack(y, e);
  if (!wanted) {
    let even = tail(whole);
    let odd = even ^ bitmaps[${CHECKSUMS + 8192}u];
    for (var h = 0u; h < params.hunts; h++) {
      let hunt = params.hunt[h];
      if (((first ^ hunt.y) & hunt.x) == 0u
        && ((((even ^ hunt.w) & hunt.z) == 0u) || (((odd ^ hunt.w) & hunt.z) == 0u))) {
        wanted = true;
      }
    }
    if (!wanted) { return; }
  }
  let at = atomicAdd(&found.count, 1u);
  if (at >= params.capacity) { return; }
  found.record[${RECORD}u * at] = position;
${Array.from({ length: 8 }, (_, w) => `  found.record[${RECORD}u * at + ${w + 1}u] = whole[${w}];`).join('\n')}
}

// The eight words of \`y\`, canonical; \`e\` is its first limb with what is above
// 2^255 folded back.
fn pack(y: F, e: u32) -> array<u32, 8> {
${pack()}
}

@compute @workgroup_size(${workgroup})
fn main(@builtin(global_invocation_id) at: vec3<u32>) {
  let id = at.x;
  if (id >= params.centers) { return; }
  let kappa = center(id, 0u);
  let ay = center(id, 1u);
  let aw = center(id, 2u);
  var acc = ${F((i) => (i ? '0u' : '1u'))};
  for (var j = 0u; j < ${half}u; j++) {
    acc = mul(add(kappa, entry(j, 2u)), acc);
    store(j, id, acc);
  }
  var inv = invert(acc);
  for (var j = ${half - 1}i; j >= 0i; j--) {
    let n = u32(j);
    var inv_den = inv;
    if (n > 0u) {
      inv_den = mul(load(n - 1u, id), inv);
      inv = mul(add(kappa, entry(n, 2u)), inv);
    }
    let alpha = mul(ay, entry(n, 0u));
    let beta = mul(aw, entry(n, 1u));
    let position = id * ${2 * half}u + 2u * n;
    look(position, mul(add(alpha, beta), inv_den));
    look(position + 1u, mul(sub(alpha, beta), inv_den));
  }
}
`;
}
