// Readies the campaign's server for `wrangler dev` on testnet: worker/.dev.vars
// with a throwaway operator, funded by friendbot and made an operator of the
// campaign's NFT contract by its admin (the Stellar CLI identity
// gaudy-admin-testnet, whose key never leaves the CLI), and a throwaway luck
// key. A run keeps the operator of the last while testnet still holds it.
//
//   make campaign-dev

import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { Keypair } from '@stellar/stellar-sdk';

import { initSync } from '../web/pkg/gaudy.js';
import * as gaudy from '../web/pkg/gaudy.js';

initSync({ module: readFileSync(join(import.meta.dir, '../web/pkg/gaudy_bg.wasm')) });
const site = gaudy.site();
const campaign = gaudy.campaign();
if (site.network !== 'testnet') throw new Error(`the local server runs on testnet, this build is ${site.network}`);
if (!campaign) throw new Error('no campaign runs: config/gaudy.toml has no [campaign] active');

const vars = join(import.meta.dir, '../worker/.dev.vars');
const kept = existsSync(vars) ? Object.fromEntries(readFileSync(vars, 'utf8').split('\n').filter((l) => l.includes('=')).map((l) => l.split('=', 2))) : {};

async function onChain(address: string) {
  const response = await fetch(`${site.horizon}/accounts/${address}`);
  return response.ok;
}

let operator = kept.TESTNET_OPERATOR_SECRET ? Keypair.fromSecret(kept.TESTNET_OPERATOR_SECRET) : null;
if (!operator || !(await onChain(operator.publicKey()))) {
  operator = Keypair.random();
  const funded = await fetch(`https://friendbot.stellar.org?addr=${operator.publicKey()}`);
  if (!funded.ok) throw new Error(`friendbot would not fund ${operator.publicKey()}`);
}

/** `stellar contract invoke` on the NFT contract; its answer as JSON. */
function nft(source: string, send: boolean, ...args: string[]) {
  const run = Bun.spawnSync(
    ['stellar', 'contract', 'invoke', '--id', campaign.nft, '--network', 'testnet', '--source', source, `--send=${send ? 'yes' : 'no'}`, '--', ...args],
    { stderr: 'pipe' },
  );
  if (run.exitCode !== 0) throw new Error(`stellar contract invoke ${args[0]}: ${run.stderr.toString()}`);
  const out = run.stdout.toString().trim();
  return out ? JSON.parse(out) : null;
}

const operators: string[] = nft('gaudy-admin-testnet', false, 'operators');
if (!operators.includes(operator.publicKey())) {
  nft('gaudy-admin-testnet', true, 'set_operators', '--operators', JSON.stringify([...operators, operator.publicKey()]));
  console.log(`operator ${operator.publicKey()} added to ${campaign.nft}`);
}
const luck = kept.TESTNET_LUCK_KEY || Buffer.from(crypto.getRandomValues(new Uint8Array(32))).toString('hex');
writeFileSync(vars, `# Written by make campaign-dev: testnet only, throwaway keys.\nTESTNET_OPERATOR_SECRET=${operator.secret()}\nTESTNET_OPERATOR_PUBLIC=${operator.publicKey()}\nTESTNET_LUCK_KEY=${luck}\n# More sessions a day than deployed, for playing locally; the smoke still reaches the limit.\nSESSIONS_PER_DAY=40\n`, { mode: 0o600 });
console.log(`worker/.dev.vars: operator ${operator.publicKey()} of ${campaign.nft}`);
