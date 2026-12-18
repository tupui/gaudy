// `wrangler dev` for the campaign's server on :8645, with the Filebase token
// from the Keychain (item gaudy, account production: base64 of
// {"FILEBASE_TOKEN": …}). macOS asks before giving it. Wrangler takes a
// secret only from a file: the token goes into one of its own, readable by
// this user alone, in a fresh temporary folder that goes when the server
// stops; never into the repository. Without the token the server runs, and
// every delivery waits at its pin.

import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const read = Bun.spawnSync(['security', 'find-generic-password', '-s', 'gaudy', '-a', 'production', '-w'], { stderr: 'pipe' });
let token = '';
if (read.exitCode === 0) {
  try {
    token = JSON.parse(Buffer.from(read.stdout.toString().trim(), 'base64').toString()).FILEBASE_TOKEN ?? '';
  } catch {
    console.warn('the Keychain item gaudy/production is not base64 of {"FILEBASE_TOKEN": …}');
  }
} else console.warn('no Filebase token in the Keychain: deliveries will wait at their pin');

const folder = mkdtempSync(join(tmpdir(), 'gaudy-campaign-'));
const secrets = join(folder, 'filebase.env');
writeFileSync(secrets, `FILEBASE_TOKEN=${token}\n`, { mode: 0o600 });
const gone = () => rmSync(folder, { recursive: true, force: true });

const dev = Bun.spawn(['bunx', 'wrangler', 'dev', '--port', '8645', '--env-file', '.dev.vars', '--env-file', secrets, ...process.argv.slice(2)], {
  stdio: ['inherit', 'inherit', 'inherit'],
});
for (const signal of ['SIGINT', 'SIGTERM'] as const) process.on(signal, () => dev.kill(signal));
const code = await dev.exited;
gone();
process.exit(code);
