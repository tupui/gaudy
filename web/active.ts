/**
 * The running campaign's folder in campaigns/ (config/gaudy.toml's `[campaign]
 * active`), if one runs: for dev.ts, build.ts and scripts/campaign-deploy.ts.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const config = readFileSync(join(import.meta.dir, '../config/gaudy.toml'), 'utf8');

export const active = config.match(/^\[campaign\][^[]*?^active\s*=\s*"([\w-]+)"/ms)?.[1];
