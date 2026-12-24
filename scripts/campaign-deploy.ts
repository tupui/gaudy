// Deploys the campaign's NFT contract, fresh, on a network, and makes it
// ready to mint: the placeholder's Wasm uploaded, the contract deployed with
// its admin (the Stellar CLI identity gaudy-admin-<network>, whose key never
// leaves the CLI), the campaign's supply, registry and IPFS gateway, and the
// art's manifest hash set. It then writes the contract's id into the
// campaign's [network.<network>] (campaigns/<active>/campaign.toml): rebuild
// the module and the server after it (`make wasm worker-wasm`).
//
// With `upgrade`, it makes no contract: it brings the campaign's own to this
// build's code, placeholder and art, through contracts/migrate, since the art
// is frozen at the first mint. The id, the tokens, their words and the count
// stay. Stopped half way, run it again: it goes on from what the chain holds.
//
// On mainnet the admin's account pays, and the runbook
// (campaigns/dripped/RUNBOOK.md) says when.
//
//   bun campaign-deploy.ts testnet
//   bun campaign-deploy.ts testnet upgrade [contract]

import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { rpc, scValToNative, xdr } from '@stellar/stellar-sdk';

import { active } from '../web/active.ts';
import { initSync } from '../web/pkg/gaudy.js';
import * as gaudy from '../web/pkg/gaudy.js';

const [network, mode, given] = process.argv.slice(2);
if ((network !== 'testnet' && network !== 'mainnet') || (mode && mode !== 'upgrade')) {
  throw new Error('usage: bun campaign-deploy.ts testnet|mainnet [upgrade [contract]]');
}
const root = join(import.meta.dir, '..');
initSync({ module: readFileSync(join(root, network === 'mainnet' ? 'web/pkg/mainnet_bg.wasm' : 'web/pkg/gaudy_bg.wasm')) });
const campaign = gaudy.campaign();
if (!campaign) throw new Error('no campaign runs in web/pkg: build it for the network (`make wasm`)');
if (gaudy.site().network !== network) throw new Error(`web/pkg is a ${gaudy.site().network} build: make wasm`);
const admin = `gaudy-admin-${network}`;

function stellar(...args: string[]): string {
  const run = Bun.spawnSync(['stellar', ...args], { stderr: 'pipe' });
  if (run.exitCode !== 0) throw new Error(`stellar ${args.slice(0, 2).join(' ')}: ${run.stderr.toString()}`);
  return run.stdout.toString().trim();
}

const wasm = (name: string) => join(root, `contracts/target/wasm32v1-none/release/${name}.wasm`);
const upload = (name: string) => stellar('contract', 'upload', '--wasm', wasm(name), '--source', admin, '--network', network);

if (mode === 'upgrade') {
  await upgrade(given ?? campaign.nft);
  process.exit(0);
}

/**
 * Brings `nft` to this build's code, placeholder and art, and checks that no
 * other setting it keeps has moved. Its tokens and words are entries of their
 * own, which nothing here writes.
 */
async function upgrade(nft: string) {
  const chain = new rpc.Server(gaudy.site().rpc[0]);
  /** What the chain keeps of the contract itself: its code's hash and its settings, by name. */
  const read = async () => {
    const { val } = await chain.getContractData(nft, xdr.ScVal.scvLedgerKeyContractInstance());
    const { executable, storage } = val.contractData.val.instance;
    const settings = Object.fromEntries((storage ?? []).map((e: xdr.ScMapEntry) => [String(scValToNative(e.key)), e.val.toXDR('hex')]));
    return { code: executable.wasmHash.toXDR('hex'), settings };
  };
  type Kept = Awaited<ReturnType<typeof read>>;
  /** Acts until the contract is `there`: a node may not have seen the last transaction yet. */
  const until = async (there: (kept: Kept) => boolean, act: (kept: Kept) => void) => {
    let refusal;
    for (let k = 0; k < 6; k++) {
      const kept = await read();
      if (there(kept)) return kept;
      try {
        act(kept);
      } catch (error) {
        refusal = error;
      }
      await Bun.sleep(4000);
    }
    throw refusal ?? new Error(`${nft} is not there yet: run this again`);
  };
  const call = (...args: string[]) =>
    void stellar('contract', 'invoke', '--id', nft, '--source', admin, '--network', network, '--send=yes', '--', ...args);

  const [placeholder, bridge, code] = [upload('gaudy_placeholder'), upload('gaudy_migrate'), upload('gaudy_nft')];
  const bytes = (hash: string) => xdr.ScVal.scvBytes(Buffer.from(hash, 'hex')).toXDR('hex');
  const next = { Placeholder: bytes(placeholder), Manifest: bytes(campaign.manifestHash) };
  const upgraded = (kept: Kept) => kept.code === code && Bun.deepEquals(kept.settings, { ...kept.settings, ...next });

  const before = await read();
  console.log(`${nft} runs ${before.code}`);
  if (upgraded(before)) return console.log('nothing to upgrade');
  if (before.code !== bridge) await until((kept) => kept.code === bridge, () => call('upgrade', '--wasm_hash', bridge));
  // From here to the new code the contract answers nothing else: a mint waits in the server's queue.
  const after = await until(upgraded, (kept) => {
    if (kept.code === bridge) call('migrate', '--placeholder', placeholder, '--manifest', campaign.manifestHash, '--code', code);
  });
  if (!Bun.deepEquals(after.settings, { ...before.settings, ...next })) throw new Error(`${nft} changed otherwise in the upgrade: ${JSON.stringify({ before, after })}`);
  console.log(`upgraded: code ${code}, placeholder ${placeholder}, manifest ${campaign.manifestHash}; ${Object.keys(after.settings).length - 2} other settings as before`);
}

// The campaign's settings name the contract: their [network.<network>] nft line, there before anything is paid for.
const settings = join(root, 'campaigns', active!, 'campaign.toml');
const text = readFileSync(settings, 'utf8');
const section = new RegExp(`(\\[network\\.${network}\\][^\\[]*?^nft = )"C[A-Z2-7]{55}"`, 'm');
if (!section.test(text)) throw new Error(`${settings} has no [network.${network}] nft line to write the contract into`);

const placeholder = upload('gaudy_placeholder');
console.log(`placeholder Wasm ${placeholder}`);
const adminAddress = stellar('keys', 'address', admin);
const nft = stellar(
  'contract', 'deploy', '--wasm', wasm('gaudy_nft'), '--source', admin, '--network', network, '--',
  '--admin', adminAddress,
  '--operators', '[]',
  '--max', String(campaign.supply),
  '--name', 'GAUDY',
  '--symbol', 'GAUDY',
  '--placeholder', placeholder,
  '--registry', JSON.stringify(campaign.registry), // an Option<Address>: JSON
  // The CLI takes no empty value: a string goes as JSON, which it reads as the string.
  '--prefix', JSON.stringify(campaign.prefix),
  '--uri_base', campaign.gateway,
);
console.log(`NFT contract ${nft}`);
const prefix = stellar('contract', 'invoke', '--id', nft, '--source', admin, '--network', network, '--send=no', '--', 'prefix');
if (JSON.parse(prefix) !== campaign.prefix) throw new Error(`${nft} keeps the prefix ${prefix}, not ${JSON.stringify(campaign.prefix)}`);
stellar('contract', 'invoke', '--id', nft, '--source', admin, '--network', network, '--', 'set_manifest', '--hash', campaign.manifestHash);
console.log(`manifest ${campaign.manifestHash}`);

writeFileSync(settings, text.replace(section, `$1"${nft}"`));
console.log(`${settings}: [network.${network}] nft = "${nft}"; now rebuild: make wasm worker-wasm`);
