// Deploys the campaign's NFT contract, fresh, on a network, and makes it
// ready to mint: the placeholder's Wasm uploaded, the contract deployed with
// its admin (the Stellar CLI identity gaudy-admin-<network>, whose key never
// leaves the CLI), the campaign's supply, registry and IPFS gateway, and the
// art's manifest hash set. It then writes the contract's id into the
// campaign's [network.<network>] (campaigns/<active>/campaign.toml): rebuild
// the module and the server after it (`make wasm worker-wasm`).
//
// A contract freezes the art at its first mint: new art needs a new contract,
// and this is how one is made. On mainnet the admin's account pays, and the
// runbook (campaigns/dripped/RUNBOOK.md) says when.
//
//   bun campaign-deploy.ts testnet

import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { initSync } from '../web/pkg/gaudy.js';
import * as gaudy from '../web/pkg/gaudy.js';

const network = process.argv[2];
if (network !== 'testnet' && network !== 'mainnet') throw new Error('usage: bun campaign-deploy.ts testnet|mainnet');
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

// The campaign's settings name the contract: their [network.<network>] nft line, there before anything is paid for.
const active = readFileSync(join(root, 'config/gaudy.toml'), 'utf8').match(/^\[campaign\][^[]*?^active\s*=\s*"([\w-]+)"/ms)?.[1];
const settings = join(root, 'campaigns', active!, 'campaign.toml');
const text = readFileSync(settings, 'utf8');
const section = new RegExp(`(\\[network\\.${network}\\][^\\[]*?^nft = )"C[A-Z2-7]{55}"`, 'm');
if (!section.test(text)) throw new Error(`${settings} has no [network.${network}] nft line to write the contract into`);

const wasm = (name: string) => join(root, `contracts/target/wasm32v1-none/release/${name}.wasm`);
const placeholder = stellar('contract', 'upload', '--wasm', wasm('gaudy_placeholder'), '--source', admin, '--network', network);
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
