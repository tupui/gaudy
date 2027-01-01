// Gives a token back the first letter its word lost: until January 2027 a
// word typed with the address's own first letter (GANDALF, on GANDALF…) was
// minted, drawn and named without it. In order, each step read from the chain
// first, so that a run that stopped goes on with the next one:
//
// 1. what the token should say, and its picture and metadata redrawn with it,
//    written into a folder as the CARs to pin, and pinned with FILEBASE_TOKEN
//    if it is set;
// 2. for a named account, the transaction by which its owner consents to the
//    new name, for the buyer's wallet to sign and send (from the account, such
//    as in Stratum), printed until the registry has it;
// 3. with `send`, the admin (the Stellar CLI identity gaudy-admin-<network>)
//    upgrades the contract to contracts/correct, whose one call corrects the
//    token and its name and puts the contract back on the code it ran. A mint
//    between the two waits in the server's queue.
//
//   make contracts worker-wasm
//   bun correct-word.ts testnet|mainnet <address> [send]
//
// UNPINNED=1 goes on without the files on IPFS, on testnet only.

import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { Address, BASE_FEE, Operation, TransactionBuilder, nativeToScVal, rpc, scValToNative, xdr } from '@stellar/stellar-sdk';

import { initSync } from '../worker/pkg/gaudy.js';
import * as gaudy from '../worker/pkg/gaudy.js';
import { pin } from '../worker/src/ipfs.ts';

const [network, address, mode] = process.argv.slice(2);
if ((network !== 'testnet' && network !== 'mainnet') || !/^[GC][A-Z2-7]{55}$/.test(address ?? '') || (mode && mode !== 'send')) {
  throw new Error('usage: bun correct-word.ts testnet|mainnet <address> [send]');
}
const root = join(import.meta.dir, '..');
// The server's build carries the art and every network's contracts.
initSync({ module: readFileSync(join(root, 'worker/pkg/gaudy_bg.wasm')) });
const campaign = gaudy.campaign();
const { nft, registry, rpc: urls, passphrase } = gaudy.networks().find((net: { network: string }) => net.network === network);
const admin = `gaudy-admin-${network}`;
const chain = new rpc.Server(urls[0]);

function stellar(...args: string[]): string {
  const run = Bun.spawnSync(['stellar', ...args], { stderr: 'pipe' });
  if (run.exitCode !== 0) throw new Error(`stellar ${args.slice(0, 2).join(' ')}: ${run.stderr.toString()}`);
  return run.stdout.toString().trim();
}
const adminAddress = stellar('keys', 'address', admin);
const str = (s: string) => nativeToScVal(s, { type: 'string' });
const u32 = (n: number) => nativeToScVal(n, { type: 'u32' });
const addr = (a: string) => Address.fromString(a).toScVal();

async function simulate(source: string, contract: string, method: string, args: xdr.ScVal[]) {
  const tx = new TransactionBuilder(await chain.getAccount(source), { fee: BASE_FEE, networkPassphrase: passphrase })
    .setTimeout(0)
    .addOperation(Operation.invokeContractFunction({ contract, function: method, args }))
    .build();
  return { tx, sim: await chain.simulateTransaction(tx) };
}
async function read(contract: string, method: string, args: xdr.ScVal[] = []) {
  const { sim } = await simulate(adminAddress, contract, method, args);
  if (rpc.Api.isSimulationError(sim)) throw new Error(`${method}: ${sim.error}`);
  return scValToNative(sim.result!.retval);
}
async function codeOf() {
  const { val } = await chain.getContractData(nft, xdr.ScVal.scvLedgerKeyContractInstance());
  return val.contractData.val.instance.executable.wasmHash.toXDR('hex') as string;
}

const code = await codeOf();
const wasm = join(root, 'contracts/target/wasm32v1-none/release/gaudy_correct.wasm');
const bridge = createHash('sha256').update(readFileSync(wasm)).digest('hex');
if (code === bridge) throw new Error(`${nft} is still on contracts/correct: upgrade it by hand to the code it ran, then run this again`);

// 1. the token, and what it should say
const id = await read(nft, 'token_of', [addr(address)]);
if (id == null) throw new Error(`${address} holds no token`);
const token = await read(nft, 'token', [u32(id)]);
const word = address[0] + token.word;
if (!address.startsWith(word)) throw new Error(`token ${id} says ${token.word}, and ${address} does not start with ${word}: nothing to correct`);
const tier = ['plain', 'cool', 'legendary'][token.tier];
const claimed = gaudy.claim(address, { word, prefix: word, suffix: '' });
if (claimed.word !== word || claimed.level !== token.level || claimed.tier !== tier) {
  throw new Error(`${word} would earn ${JSON.stringify(claimed)}, not the token's level ${token.level} and ${tier}`);
}
if ((await read(nft, 'token_of_word', [str(word)])) != null) throw new Error(`${word} has a token`);
const prefix: string = await read(nft, 'prefix');
const [from, to] = [token.word, word].map((w) => prefix + w.toLowerCase());
console.log(`token ${id} of ${address}: ${token.word} → ${word}, name ${token.named ? `${from} → ${to}` : 'none'}`);

const files = gaudy.tokenFiles(token.seed, address[0], token.level, tier, word, address);
const out = join(root, 'target/correct', word);
mkdirSync(out, { recursive: true });
for (const [name, bytes] of Object.entries({ 'image.webp': files.image, 'metadata.json': files.metadata, 'image.car': files.imageCar, 'metadata.car': files.metadataCar })) writeFileSync(join(out, name), bytes as Uint8Array);
console.log(`${out}: picture ${files.imageCid}, metadata ${files.metadataCid}`);
if (process.env.FILEBASE_TOKEN) {
  await pin(process.env as any, files.imageCar, files.imageCid);
  await pin(process.env as any, files.metadataCar, files.metadataCid);
}
const served = async (cid: string, bytes: Uint8Array) => {
  const answer = await fetch(campaign.gateway + cid, { signal: AbortSignal.timeout(20_000) }).catch(() => null);
  return !!answer?.ok && Buffer.from(await answer.arrayBuffer()).equals(Buffer.from(bytes));
};
const pinned = (await served(files.imageCid, files.image)) && (await served(files.metadataCid, files.metadata));
console.log(pinned ? 'both are on IPFS' : 'they are not on IPFS yet: pin both CARs, or set FILEBASE_TOKEN');

// 2. the owner's consent to the name
let consented = true;
if (token.named) {
  const [holder, rename] = address[0] === 'C' ? ['fetch_contract_id', 'rename_contract'] : ['fetch_account_id', 'rename_account'];
  if (await read(registry, holder, [str(to)]).catch(() => null)) throw new Error(`the name ${to} is taken`);
  // The simulation records whose authorization it takes: the contract's, which it gives as the caller, and the account's while the registry keeps no consent of it.
  const { sim } = await simulate(adminAddress, registry, rename, [str(from), str(to)]);
  if (rpc.Api.isSimulationError(sim)) throw new Error(`the registry will not rename ${from}: ${sim.error}`);
  consented = !sim.result!.auth.some(({ credentials }: any) => JSON.stringify(credentials).includes(address));
  if (!consented) {
    const { tx, sim: recorded } = await simulate(address, registry, 'preauthorize_account', [str(to), addr(address), addr(nft)]);
    if (rpc.Api.isSimulationError(recorded)) throw new Error(`the consent: ${recorded.error}`);
    console.log(`the owner has not consented to ${to} yet. From ${address}, its wallet signs and sends:\n${rpc.assembleTransaction(tx, recorded).build().toXDR()}`);
  } else console.log(`the registry would rename ${from} to ${to}`);
}

// 3. the correction
if (!mode) process.exit(0);
if (!consented) throw new Error('nothing sent: the consent comes first');
if (!pinned && !(network === 'testnet' && process.env.UNPINNED)) throw new Error('nothing sent: the files come first');
const call = (...args: string[]) => stellar('contract', 'invoke', '--id', nft, '--source', admin, '--network', network, '--send=yes', '--', ...args);
const until = async (hash: string) => {
  for (let k = 0; k < 15; k++) {
    if ((await codeOf()) === hash) return;
    await Bun.sleep(2000);
  }
  throw new Error(`${nft} is not on ${hash} yet`);
};
console.log(`${nft} runs ${code}`);
stellar('contract', 'upload', '--wasm', wasm, '--source', admin, '--network', network);
call('upgrade', '--wasm_hash', bridge);
await until(bridge);
try {
  call('correct', '--token_id', String(id), '--cid', files.metadataCid, '--code', code);
} catch (error) {
  console.error(`the contract is on contracts/correct (${bridge}) and takes no sale: fix the cause and call \`correct\` again, with --code ${code}`);
  throw error;
}
await until(code);
const after = await read(nft, 'token', [u32(id)]);
const kept = ({ word, cid, ...rest }: any) => JSON.stringify(rest, (_, v) => (typeof v === 'bigint' ? String(v) : v));
if (after.word !== word || after.cid !== files.metadataCid || kept(after) !== kept(token)) throw new Error(`token ${id} is not as it should be: ${kept(after)}`);
if ((await read(nft, 'token_of_word', [str(word)])) !== id || (await read(nft, 'token_of_word', [str(token.word)])) != null) throw new Error('the words do not lead to the token');
if (token.named) {
  const fetchId = address[0] === 'C' ? 'fetch_contract_id' : 'fetch_account_id';
  if ((await read(registry, fetchId, [str(to)])) !== address) throw new Error(`${to} does not point at ${address}`);
}
console.log(`token ${id} says ${word}${token.named ? `, and ${to} points at ${address}` : ''}; the contract is back on ${code}`);
