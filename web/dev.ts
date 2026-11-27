/**
 * The page on localhost while working on it: web/ as static files, with the
 * module from `make wasm` in pkg/ and the wallet from `bun run build` in
 * dist/. Nothing else: the page talks to the chain itself.
 *
 *   bun web/dev.ts      http://localhost:8644/
 */
import { extname, join, normalize } from 'node:path';

const root = import.meta.dir;
const port = Number(process.env.PORT ?? 8644);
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
      headers: { 'content-type': types[extname(path)] ?? 'application/octet-stream', 'cache-control': 'no-store' },
    });
  },
});
console.log(`gaudy on http://localhost:${port}/`);
