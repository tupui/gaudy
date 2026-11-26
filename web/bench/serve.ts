/**
 * Serves the bench on every interface, so a phone on the same network can
 * open it: only /bench/, /src/ and /pkg/ under web/. A run posts its results
 * to /bench/report; they are printed and appended to target/bench-web.jsonl.
 *
 *   make bench-web      http://localhost:8643/bench/?auto
 */
import { appendFile } from 'node:fs/promises';
import { networkInterfaces } from 'node:os';
import { extname, join, normalize } from 'node:path';

const web = join(import.meta.dir, '..');
const results = join(web, '..', 'target', 'bench-web.jsonl');
const port = Number(process.env.PORT ?? 8643);
const types: Record<string, string> = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.wasm': 'application/wasm',
};

Bun.serve({
  hostname: '0.0.0.0',
  port,
  async fetch(request) {
    const url = new URL(request.url);
    if (request.method === 'POST' && url.pathname === '/bench/report') {
      const body = await request.text();
      console.log(body);
      await appendFile(results, `${body}\n`);
      return new Response(null, { status: 204 });
    }
    let path = normalize(decodeURIComponent(url.pathname));
    if (path === '/bench' || path === '/') path = '/bench/';
    if (path.endsWith('/')) path += 'index.html';
    const allowed = path.startsWith('/bench/') || path.startsWith('/src/') || path.startsWith('/pkg/');
    const file = Bun.file(join(web, path));
    if (!allowed || path.includes('..') || !(await file.exists())) return new Response('not found', { status: 404 });
    return new Response(file, {
      headers: { 'content-type': types[extname(path)] ?? 'application/octet-stream', 'cache-control': 'no-store' },
    });
  },
});

const lan = Object.values(networkInterfaces())
  .flat()
  .filter((a) => a && a.family === 'IPv4' && !a.internal)
  .map((a) => `http://${a!.address}:${port}/bench/`);
console.log(`bench on http://localhost:${port}/bench/ ${lan.join(' ')}`);
