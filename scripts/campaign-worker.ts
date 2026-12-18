// Readies the campaign's deployed server (worker/, `wrangler deploy --env
// <network>`) for its NFT contract: a fresh operator, which the contract's
// admin (the Stellar CLI identity gaudy-admin-<network>) adds, a fresh luck
// key, and the Filebase token, all three handed to `wrangler secret bulk` on
// its standard input, never printed nor written to a file of the repository.
//
// The operator's and the luck key's secrets go into the Keychain first (item
// gaudy, accounts operator-<network> and luck-<network>): the luck key is
// published when the campaign ends, so that anyone can check every seed, and
// a run that stops, on mainnet to fund the operator, takes up the same keys.
// macOS asks before each Keychain read.
//
// On testnet friendbot funds the operator. On mainnet the run stops until the
// owner has sent the operator its XLM (it pays every delivery's fees), and
// goes on when run again.
//
//   bun campaign-worker.ts testnet

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { Keypair } from '@stellar/stellar-sdk';

import { initSync } from '../worker/pkg/gaudy.js';
import * as gaudy from '../worker/pkg/gaudy.js';

const network = process.argv[2];
if (network !== 'testnet' && network !== 'mainnet') throw new Error('usage: bun campaign-worker.ts testnet|mainnet');
const root = join(import.meta.dir, '..');
initSync({ module: readFileSync(join(root, 'worker/pkg/gaudy_bg.wasm')) });
const site = gaudy.site();
const campaign = gaudy.campaign();
if (site.network !== network) throw new Error(`worker/pkg is a ${site.network} build: GAUDY_NETWORK=${network} make worker-wasm`);
if (!campaign) throw new Error(`no campaign runs on ${network} in worker/pkg`);

/** A secret of the Keychain item gaudy, or null. */
function keychain(account: string): string | null {
  const run = Bun.spawnSync(['security', 'find-generic-password', '-s', 'gaudy', '-a', account, '-w'], { stderr: 'pipe' });
  return run.exitCode === 0 ? run.stdout.toString().trim() : null;
}
function remember(account: string, secret: string) {
  // -T "": every read asks, as the owner's own item does.
  const run = Bun.spawnSync(['security', 'add-generic-password', '-U', '-T', '', '-s', 'gaudy', '-a', account, '-w', secret], { stderr: 'pipe' });
  if (run.exitCode !== 0) throw new Error(`the Keychain refused gaudy/${account}: ${run.stderr.toString()}`);
}
function stellar(...args: string[]): string {
  const run = Bun.spawnSync(['stellar', ...args], { stderr: 'pipe' });
  if (run.exitCode !== 0) throw new Error(`stellar ${args.slice(0, 2).join(' ')}: ${run.stderr.toString()}`);
  return run.stdout.toString().trim();
}

let operatorSecret = keychain(`operator-${network}`);
if (!operatorSecret) {
  operatorSecret = Keypair.random().secret();
  remember(`operator-${network}`, operatorSecret);
}
const operator = Keypair.fromSecret(operatorSecret);
let luck = keychain(`luck-${network}`);
if (!luck) {
  luck = Buffer.from(crypto.getRandomValues(new Uint8Array(32))).toString('hex');
  remember(`luck-${network}`, luck);
}
const filebase = keychain('production');
const token = filebase && JSON.parse(Buffer.from(filebase, 'base64').toString()).FILEBASE_TOKEN;
if (!token) throw new Error('no Filebase token in the Keychain (item gaudy, account production)');

// The operator pays every delivery's fees: it must exist.
if (!(await fetch(`${site.horizon}/accounts/${operator.publicKey()}`)).ok) {
  if (network === 'mainnet') {
    console.log(`Send the operator ${operator.publicKey()} its XLM (100 covers a thousand deliveries), then run this again.`);
    process.exit(2);
  }
  if (!(await fetch(`https://friendbot.stellar.org?addr=${operator.publicKey()}`)).ok) throw new Error('friendbot would not fund the operator');
}

const admin = `gaudy-admin-${network}`;
const nft = (send: boolean, ...args: string[]) =>
  stellar('contract', 'invoke', '--id', campaign.nft, '--source', admin, '--network', network, `--send=${send ? 'yes' : 'no'}`, '--', ...args);
const operators: string[] = JSON.parse(nft(false, 'operators'));
if (!operators.includes(operator.publicKey())) {
  nft(true, 'set_operators', '--operators', JSON.stringify([...operators, operator.publicKey()]));
  console.log(`operator ${operator.publicKey()} added to ${campaign.nft}`);
}

const bulk = Bun.spawn(['bunx', 'wrangler', 'secret', 'bulk', '--env', network], {
  cwd: join(root, 'worker'),
  stdin: new Blob([JSON.stringify({ OPERATOR_SECRET: operatorSecret, LUCK_KEY: luck, FILEBASE_TOKEN: token })]),
  stdout: 'inherit',
  stderr: 'inherit',
});
if ((await bulk.exited) !== 0) throw new Error('wrangler secret bulk failed');
const hash = new Bun.CryptoHasher('sha256').update(Buffer.from(luck, 'hex')).digest('hex');
console.log(`secrets set on the ${network} worker; its /about should publish the luck key's hash ${hash}`);
