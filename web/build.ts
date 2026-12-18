/**
 * The deployable site, into web/out (`make web`, after `make wasm`).
 *
 * Every file is named by a hash of its content, so the host's minute of cache
 * never mixes two deploys, but those found at a fixed address: the pages
 * (index.html, legal/*.html), _headers, manifest.webmanifest, sw.js and the
 * social card. Every URL is relative, so the site works at a domain root or
 * under a base path. Leaves first, so each step knows the names it refers to:
 *   1. assets/ and the module's wasm, copied;
 *   2. the CSS, its url()s rewritten;
 *   3. the module's glue, the grinder worker, the wallet (wallet.js and the kit,
 *      which the page imports on CONNECT) and the page's scripts (gate.js,
 *      classic, and app.js, a module): each bundled and minified on its own,
 *      so a change to one renames no other;
 *   4. index.html and legal/*.html, their references rewritten, and
 *      legal/licences.html, the notices of what steps 1 and 3 ship (web/licences.ts);
 *   5. _headers: the CSP, its connections those of both networks' modules: the page is
 *      one, on mainnet, and on testnet with ?network=testnet (gate.js);
 *   6. the installable app's manifest and service worker (web/pwa.ts).
 *
 * The source keeps the paths it runs with unbundled, and the build points them
 * at the hashed files: `new URL('…', import.meta.url)` relative to the module
 * that says it, any other './…' string in a module relative to the page, and in
 * CSS and HTML relative to the file. A module's `new URL` that names no hashed
 * file fails the build: bundling moves the module away from what it names.
 * Imports of the glue and of the wallet stay imports of their hashed files, so
 * the page and its workers share one glue, and the wallet loads only when asked.
 */
import type { BunPlugin } from 'bun';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { basename, dirname, extname, join, normalize, relative, resolve } from 'node:path';
import { crates, fonts, noticesPage, packages } from './licences.ts';
import { rewriteManifest, writeServiceWorker } from './pwa.ts';

const web = import.meta.dir;
const out = join(web, 'out');
/** The module of each network, as `make wasm` leaves them: one glue, two binaries. */
const MODULES = { mainnet: 'pkg/mainnet_bg.wasm', testnet: 'pkg/gaudy_bg.wasm' };
/** A source path relative to web/ → its output relative to out/. */
const hashed = new Map<string, string>();

// Where the kit's default modules (2.8.0) load images from: the wallet icons.
// No module opens a connection: each one talks to its extension, or to its
// popup (Albedo, xBull, GHOSTSIG), by postMessage; D'CENT, GHOSTSIG and MetaMask
// ship their icon as a data: URI.
const KIT_IMAGES = [
  'https://stellar.creit.tech', // Albedo, Varial, Fordefi, Rabet, xBull, LOBSTR, Hana, Klever, Bitget, Cactus Link
  'https://uni.onekey-asset.com', // OneKey
  'https://scopuly.com', // Scopuly
];
const KRAKEN = 'https://api.kraken.com'; // a receipt's XLM/EUR rate after Reflector's 18 h
// Twind, the kit's CSS, puts its rules into an empty <style> through the CSSOM.
// The CSSOM is not subject to the CSP, but the element is: this is its hash.
const EMPTY_STYLE = `'sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU='`;

if (!Object.values(MODULES).every((wasm) => existsSync(join(web, wasm)))) throw new Error('web/pkg is missing: run `make wasm` first');
rmSync(out, { recursive: true, force: true });

const read = (src: string) => readFileSync(join(web, src), 'utf8');
/** The running campaign's folder name (config/gaudy.toml's `[campaign] active`), if one runs. */
const active = read('../config/gaudy.toml').match(/^\[campaign\][^[]*?^active\s*=\s*"([\w-]+)"/ms)?.[1];
const sha256 = (data: string | Uint8Array) => createHash('sha256').update(data);

function write(name: string, data: string | Uint8Array) {
  mkdirSync(dirname(join(out, name)), { recursive: true });
  writeFileSync(join(out, name), data);
}

/** Writes web/`src` as `data`, named by its hash. */
function emit(src: string, data: string | Uint8Array) {
  const ext = extname(src);
  const name = join(dirname(src), `${basename(src, ext)}-${sha256(data).digest('hex').slice(0, 8)}${ext}`);
  write(name, data);
  hashed.set(src, name);
}

/** `ref`, written in web/`from` and read from out/`to`, pointed at its hashed file; null if it names none. */
function link(ref: string, from: string, to = from): string | null {
  const cut = ref.search(/[?#]/);
  const path = cut < 0 ? ref : ref.slice(0, cut);
  if (!path || /^([a-z][\w+.-]*:|\/)/i.test(path)) return null;
  const target = hashed.get(normalize(join(dirname(from), path)));
  if (!target) return null;
  const rel = relative(dirname(to), target);
  return (rel.startsWith('../') ? rel : `./${rel}`) + (cut < 0 ? '' : ref.slice(cut));
}

// 1. Files used as they are. The social card keeps its name: og:image is an
// absolute address that link previews fetch long after a deploy.
for (const src of new Bun.Glob('assets/**/*').scanSync(web)) {
  if (src === 'assets/card.png') write(src, readFileSync(join(web, src)));
  else emit(src, readFileSync(join(web, src)));
}
for (const wasm of Object.values(MODULES)) emit(wasm, readFileSync(join(web, wasm)));

// 2. The CSS. data: URIs are left alone, and so is the url() nested in one.
for (const src of ['theme.css', 'legal/legal.css']) {
  emit(src, read(src).replace(/url\((['"]?)([^'")]+)\1\)/g, (m, q, ref) => {
    const to = link(ref, src);
    return to ? `url(${q}${to}${q})` : m;
  }));
}

// 3. The JavaScript. Every bundle lands at the root of out/, so a module's
// `new URL` resolves from there once bundled.
const rewrite: BunPlugin = {
  name: 'hashed-urls',
  setup(build) {
    build.onResolve({ filter: /\/(pkg\/gaudy|dist\/wallet)\.js$/ }, ({ path, importer }) => {
      const to = importer && link(path, relative(web, importer), 'bundle.js');
      return to ? { path: to, external: true } : undefined;
    });
    build.onLoad({ filter: new RegExp(`^${RegExp.escape(web)}/(?!node_modules/).*\\.js$`) }, async ({ path }) => {
      const from = relative(web, path);
      const code = (await Bun.file(path).text())
        .replace(/new URL\(\s*(['"`])([^'"`]+)\1\s*,\s*import\.meta\.url\s*\)/g, (m, q, ref) => {
          const to = link(ref, from, 'bundle.js');
          if (!to) throw new Error(`${from}: ${m} names no file of the site`);
          return `new URL(${q}${to}${q}, import.meta.url)`;
        })
        .replace(/(['"`])(\.\/[^'"`\s]+)\1/g, (m, q, ref) => {
          const to = !ref.endsWith('.js') && link(ref, 'index.html');
          return to ? q + to + q : m;
        });
      return { contents: code, loader: 'js' };
    });
  },
};

/** The npm packages that put bytes into a bundle, by directory: their notices ship. */
const bundled = new Set<string>();

/** The package directory of a bundled file under node_modules, or null. */
function packageDir(file: string): string | null {
  const m = /^(.*node_modules\/(?:@[^/]+\/)?[^/]+)\//.exec(file);
  if (!m) return null;
  const dir = [resolve(m[1]), resolve(web, m[1])].find((d) => existsSync(join(d, 'package.json')));
  if (!dir) throw new Error(`${file}: no package.json above it`);
  return dir;
}

/** Bundles web/`entry` into one file, which the source names as `as`. */
async function bundle(entry: string, as = entry, format: 'esm' | 'iife' = 'esm') {
  const result = await Bun.build({
    entrypoints: [join(web, entry)],
    outdir: out,
    naming: '[name]-[hash].[ext]',
    target: 'browser',
    format,
    minify: true,
    metafile: true,
    plugins: [rewrite],
  });
  hashed.set(as, relative(out, result.outputs.find((o) => o.kind === 'entry-point')!.path));
  for (const output of Object.values(result.metafile!.outputs)) {
    for (const [file, input] of Object.entries(output.inputs)) {
      const dir = input.bytesInOutput ? packageDir(file) : null;
      if (dir) bundled.add(dir);
    }
  }
}

await bundle('pkg/gaudy.js'); // its default wasm URL, which init() fetches
await bundle('src/grind/worker.js'); // gets the glue's URL and the compiled wasm from the page
await bundle('wallet.js', 'dist/wallet.js'); // the unbundled page loads it prebuilt (`bun run build`)
// The page's scripts: gate.js, classic, and app.js, a module.
const index = read('index.html');
for (const [, type, src] of index.matchAll(/<script( type="module")? src="\.\/([^"]+)"><\/script>/g)) {
  await bundle(src, src, type ? 'esm' : 'iife');
}

// Each module as built: its network, and the campaign running on it, if any.
const networks = await Promise.all(
  Object.entries(MODULES).map(async ([network, wasm]) => {
    const glue = await import(`${join(out, hashed.get('pkg/gaudy.js')!)}?${network}`);
    glue.initSync({ module: readFileSync(join(out, hashed.get(wasm)!)) });
    const site = glue.site();
    if (site.network !== network) throw new Error(`web/${wasm} is a ${site.network} build: run \`make wasm\``);
    return { site, campaign: glue.campaign(), landing: glue.landing() };
  }),
);
/** Whether the page opens on the campaign's landing: on every network, or (GAUDY_CAMPAIGN=off) on none. */
const landing = !!networks[0]!.landing;

// 4. The pages. The CSP allows no inline script, so none may be left in one.
function page(src: string, html: string) {
  if (/<script>/.test(html)) throw new Error(`${src}: an inline <script>, which the CSP blocks; give it a file`);
  return html.replace(/(["'])([^"'\s<>]+)\1/g, (m, q, ref) => {
    const to = link(ref, src);
    return to ? q + to + q : m;
  });
}

// The page knows before its module loads its network, mainnet unless the query
// says otherwise (gate.js), and whether it opens on a campaign's landing.
const marks = `data-network="mainnet"${landing ? ` data-campaign="${active}"` : ''}`;
write('index.html', page('index.html', index.replace('<html ', `<html ${marks} `)));
for (const src of new Bun.Glob('legal/*.html').scanSync(web)) write(src, page(src, read(src)));
write(
  'legal/licences.html',
  page(
    'legal/licences.html',
    noticesPage([
      ['Compiled into the WebAssembly module', crates(join(web, '..'))],
      ['Bundled into the scripts', packages(bundled)],
      ['Fonts', fonts(join(web, 'assets/fonts'))],
    ]),
  ),
);

// 5. The CSP, the one header the host's allowlist has. The page connects only
// to the RPCs and Horizons of the two networks, and Kraken.
const connect = new Set(networks.flatMap(({ site }) => [...site.rpc, new URL(site.horizon).origin]));
// A running campaign's server, which its cards ask.
for (const { campaign } of networks) if (campaign) connect.add(new URL(campaign.server).origin);
const csp = [
  `default-src 'self'`,
  `script-src 'self' 'wasm-unsafe-eval'`,
  `style-src 'self' ${EMPTY_STYLE}`,
  `img-src 'self' data: ${KIT_IMAGES.join(' ')}`,
  `connect-src 'self' ${[...connect].join(' ')} ${KRAKEN}`,
  `frame-src 'none'`,
  `frame-ancestors 'none'`,
  `base-uri 'none'`,
  `object-src 'none'`,
].join('; ');
// The running campaign's art, at the paths its manifest names (`drawToken`'s
// layers): cards fetch the layers a draw picks, so they keep their names, and
// sw.js leaves them out (web/pwa.ts).
if (landing && active) {
  const folder = join(web, '../campaigns', active);
  for (const src of new Bun.Glob('{art,splash}/**/*.{webp,svg}').scanSync(folder)) write(`campaign/${src}`, readFileSync(join(folder, src)));
}

write(
  '_headers',
  `# Sent with every response by the host, which applies only the headers its
# operator allowlists and drops a whole rule over one it does not: this rule
# holds the CSP alone. Written by web/build.ts.
/*
  Content-Security-Policy: ${csp}
`,
);

// 6. The installable app (web/pwa.ts), once every other file is in out/: the
// manifest, its icons at their hashed names, then sw.js, unhashed at the root,
// over every file out/ holds, the manifest included.
rewriteManifest(out, (src) => hashed.get(src));
writeServiceWorker(out, [...new Bun.Glob('**/*').scanSync(out)]);

console.log(`web/out: ${hashed.size} hashed files, mainnet and ?network=testnet`);
