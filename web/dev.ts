/**
 * The page on localhost, as static files. Nothing else: the page talks to the
 * chain itself.
 *
 *   bun web/dev.ts      http://localhost:8644/, web/ while working on it, with
 *                       the modules and the wallet kit `make dev` builds, on
 *                       testnet to play with (?network=mainnet for the other)
 *   bun web/dev.ts out  the site `make web` built, with the CSP it is served with
 *
 * While working, ./campaign/ is the running campaign's folder (config/gaudy.toml's
 * `[campaign] active`), whose art a campaign card draws, if the module runs it.
 * ./sw.js then removes the worker a built site (`out`) left on this origin, which
 * would go on serving that build.
 */
import { readFileSync } from 'node:fs';
import { extname, join, normalize } from 'node:path';

const built = process.argv[2] === 'out';
const root = built ? join(import.meta.dir, 'out') : import.meta.dir;
const port = Number(process.env.PORT ?? 8644);
const active = readFileSync(join(import.meta.dir, '../config/gaudy.toml'), 'utf8').match(/^\[campaign\][^[]*?^active\s*=\s*"([\w-]+)"/ms)?.[1];
// build.ts marks the built page so too, but on mainnet unless the query says.
const glue = built ? null : await import(join(import.meta.dir, 'pkg/gaudy.js'));
glue?.initSync({ module: readFileSync(join(import.meta.dir, 'pkg/gaudy_bg.wasm')) });
const campaign = glue?.landing() && active ? join(import.meta.dir, '../campaigns', active) : null;
const marks = glue && `data-network="testnet"${campaign ? ` data-campaign="${active}"` : ''}`;
const csp = built && readFileSync(join(root, '_headers'), 'utf8').match(/^ +(Content-Security-Policy): (.+)$/m);
const types: Record<string, string> = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.wasm': 'application/wasm',
  '.svg': 'image/svg+xml',
  '.webp': 'image/webp',
  '.png': 'image/png',
  '.woff2': 'font/woff2',
};

const NO_WORKER = `self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (event) => event.waitUntil((async () => {
  for (const key of await caches.keys()) await caches.delete(key);
  await self.registration.unregister();
  for (const page of await self.clients.matchAll({ type: 'window' })) await page.navigate(page.url);
})()));`;

Bun.serve({
  port,
  async fetch(request) {
    let path = normalize(decodeURIComponent(new URL(request.url).pathname));
    if (path.endsWith('/')) path += 'index.html';
    if (!built && path === '/sw.js') return new Response(NO_WORKER, { headers: { 'content-type': types['.js'], 'cache-control': 'no-store' } });
    const inCampaign = campaign && /^\/campaign\/(art|splash)\//.test(path);
    const file = Bun.file(inCampaign ? join(campaign, path.slice('/campaign/'.length)) : join(root, path));
    if (path.includes('..') || path.startsWith('/node_modules') || !(await file.exists())) {
      return new Response('not found', { status: 404 });
    }
    // The page knows before its module loads its network and whether a campaign runs.
    if (marks && path === '/index.html') {
      const html = (await file.text()).replace('<html ', `<html ${marks} `);
      return new Response(html, { headers: { 'content-type': types['.html'], 'cache-control': 'no-store', ...(csp && { [csp[1]]: csp[2] }) } });
    }
    return new Response(file, {
      headers: {
        'content-type': types[extname(path)] ?? 'application/octet-stream',
        'cache-control': 'no-store',
        ...(csp && { [csp[1]]: csp[2] }),
      },
    });
  },
});
console.log(`gaudy on http://localhost:${port}/`);
