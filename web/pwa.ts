/**
 * The PWA's two build steps, called last by build.ts once every file is in out/.
 *
 * rewriteManifest: manifest.webmanifest, its icons pointed at their hashed names.
 * It keeps its own name, like index.html, so the page links it at a fixed path.
 *
 * writeServiceWorker: sw.js at the root of out/, unhashed so the page can
 * register it at a fixed path. A release installs whole into a
 * cache of its own and drops the others, so a page never runs one release's
 * index.html with another's files. Its VERSION is a digest of every file it
 * holds and of its own code: any change to the site is a new worker, which the
 * browser installs, and reload.js reloads the page into it.
 *
 * The worker answers page loads and the files it installed, from its cache
 * first. Everything else (RPC, Horizon, Kraken, any other host) goes to the
 * network untouched: nothing live is ever served from a cache.
 */
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const web = import.meta.dir;

/** What the worker does not install: the host's config, the worker itself, licence texts, the social card no page shows, a campaign's art (fetched as cards draw it). */
const SKIP = /^(_headers|sw\.js)$|\.txt$|^assets\/card(-[0-9a-z]+)?\.png$|^campaign\//;

/**
 * Writes out/manifest.webmanifest from web/manifest.webmanifest, each icon's
 * `src` replaced by its hashed name. `rename` maps a source path such as
 * `assets/icon-192.png` to its path in out/; an icon it does not know fails the build.
 * Returns the manifest's path in out/.
 */
export function rewriteManifest(outDir: string, rename: (src: string) => string | undefined): string {
  const manifest = JSON.parse(readFileSync(join(web, 'manifest.webmanifest'), 'utf8'));
  for (const icon of manifest.icons) {
    const src = icon.src.replace(/^\.\//, '');
    const to = rename(src);
    if (!to) throw new Error(`manifest.webmanifest: ${src} was not written to out/`);
    icon.src = `./${to}`;
  }
  writeFileSync(join(outDir, 'manifest.webmanifest'), `${JSON.stringify(manifest, null, 2)}\n`);
  return 'manifest.webmanifest';
}

/**
 * Writes out/sw.js holding `files` (paths relative to out/, as written), minus
 * SKIP. Returns its VERSION and SHELL.
 */
export function writeServiceWorker(outDir: string, files: string[]): { version: string; shell: string[] } {
  const kept = [...new Set(files.map((f) => f.replace(/^\.\//, '')))].filter((f) => !SKIP.test(f)).sort();
  if (!kept.includes('index.html')) throw new Error('sw.js: index.html is not among the written files');
  const hash = createHash('sha256').update(WORKER);
  for (const f of kept) hash.update(`${f}\0`).update(readFileSync(join(outDir, f)));
  const version = hash.digest('hex').slice(0, 8);
  const shell = ['./', ...kept.map((f) => `./${f}`)];
  const code = WORKER
    .replace("const VERSION = '';", `const VERSION = '${version}';`)
    .replace('const SHELL = [];', `const SHELL = [\n${shell.map((f) => `  '${f}',`).join('\n')}\n];`);
  writeFileSync(join(outDir, 'sw.js'), code);
  return { version, shell };
}

/** The worker, with VERSION and SHELL filled in by writeServiceWorker. */
const WORKER = `/**
 * GAUDY's service worker, written by web/pwa.ts at the end of the build.
 * A release installs whole into a cache of its own and drops the others; the
 * page reloads into it (reload.js). Page loads and the files below answer from
 * this release's cache; everything else goes to the network untouched.
 */
const VERSION = '';
const CACHE = \`gaudy-\${VERSION}\`;

const SHELL = [];

/** The shell as absolute paths, to tell this release's files from any other request. */
const PATHS = new Set(SHELL.map((f) => new URL(f, self.registration.scope).pathname));

async function seed() {
  const cache = await caches.open(CACHE);
  // \`reload\` asks the server: a copy the browser still counts as fresh would seed the old release.
  const results = await Promise.allSettled(SHELL.map((url) => cache.add(new Request(url, { cache: 'reload' }))));
  const missed = SHELL.filter((url, i) => results[i].status === 'rejected');
  // A partial release would start offline and fail on a missing file, so it does not install.
  if (missed.length) {
    await caches.delete(CACHE);
    throw new Error(\`could not install \${missed.join(', ')}\`);
  }
}

self.addEventListener('install', (event) => {
  event.waitUntil(seed().then(() => self.skipWaiting()));
});

self.addEventListener('activate', (event) => {
  event.waitUntil((async () => {
    // Older releases go, but the one just replaced stays a release longer: a page still
    // open on it (busy, its reload pending) may yet load one of its files.
    const older = (await caches.keys()).filter((k) => k.startsWith('gaudy-') && k !== CACHE);
    await Promise.all(older.slice(0, -1).map((k) => caches.delete(k)));
    await self.clients.claim();
  })());
});

/** A file named by its hash (build.ts): one of a release's own. */
const HASHED = /-[0-9a-z]{8}\\.[0-9a-z]+$/;

self.addEventListener('fetch', (event) => {
  const { request } = event;
  if (request.method !== 'GET') return;
  const url = new URL(request.url);
  if (url.origin !== self.location.origin) return;
  if (request.mode !== 'navigate' && !PATHS.has(url.pathname)) {
    // A file of the previous release, gone from the host: its cache still has it (the wallet chunk on CONNECT).
    if (HASHED.test(url.pathname)) event.respondWith(caches.match(request).then((hit) => hit || fetch(request)));
    return;
  }

  event.respondWith((async () => {
    // This release's copy; a query string (?card) is the page's to read. A redirected copy cannot answer a navigation.
    const hit = await caches.match(request, { ignoreSearch: true, cacheName: CACHE });
    if (hit && !hit.redirected) return hit;
    // Not installed (a page outside the release): the network, revalidating whatever the host's cache headers say.
    const init = { cache: 'no-cache', credentials: 'same-origin' };
    if (request.mode === 'navigate') init.redirect = 'manual';
    try {
      return await fetch(request.url, init);
    } catch (err) {
      const any = await caches.match(request, { ignoreSearch: true });
      if (any) return any;
      throw err;
    }
  })());
});
`;
