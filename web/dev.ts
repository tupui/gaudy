/**
 * The page on localhost, as static files. Nothing else: the page talks to the
 * chain itself.
 *
 *   bun web/dev.ts      http://localhost:8644/, web/ while working on it, with
 *                       the module and the wallet kit `make dev` builds
 *   bun web/dev.ts out  the site `make web` built, with the CSP it is served with
 */
import { readFileSync } from 'node:fs';
import { extname, join, normalize } from 'node:path';

const built = process.argv[2] === 'out';
const root = built ? join(import.meta.dir, 'out') : import.meta.dir;
const port = Number(process.env.PORT ?? 8644);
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

Bun.serve({
  port,
  async fetch(request) {
    let path = normalize(decodeURIComponent(new URL(request.url).pathname));
    if (path.endsWith('/')) path += 'index.html';
    const file = Bun.file(join(root, path));
    if (path.includes('..') || path.startsWith('/node_modules') || !(await file.exists())) {
      return new Response('not found', { status: 404 });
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
