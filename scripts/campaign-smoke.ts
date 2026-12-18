// Campaign sales on testnet through the local campaign server (worker/,
// `make campaign-dev`, then the launch configuration `campaign`): real G and C
// sales by the browser module and the page's own sale code, with throwaway
// friendbot wallets, each handed to the server as the page will.
// - A session's luck: the same seed for the same nonce, every address its own
//   NFT and the same address the same one, and a client opens only its day's
//   share of sessions.
// - A G sale: the claim shows the token and the free name; the wallet signs
//   the name's consent before the account exists, buys, and the server
//   delivers the token the claim drew, with the name. The session goes on.
// - A C sale for the NFT contract as deployer: the salt, once paid, goes to
//   the server, which puts the placeholder at the address, with the payer as
//   its admin, and the token and the name on it. A salt for another address
//   is refused.
// - Payments that buy nothing: less than the claim, for another address,
//   from another wallet, for an account no sale created, or for a sale
//   already paid by another transaction.
//
//   make campaign-smoke      (the server must be running on :8645)

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import {
  Address,
  Asset,
  BASE_FEE,
  Keypair,
  Memo,
  Networks,
  Operation,
  TransactionBuilder,
  hash,
  nativeToScVal,
  rpc,
  scValToNative,
  xdr,
} from '@stellar/stellar-sdk';

import { initSync } from '../web/pkg/gaudy.js';
import * as gaudy from '../web/pkg/gaudy.js';
import { createHorizon } from '../web/src/net/horizon.js';
import { createRpc } from '../web/src/net/rpc.js';
import { createStellar } from '../web/src/net/stellar.js';
import { buyAccount } from '../web/src/sale/account.js';
import { buyContract } from '../web/src/sale/contract.js';
import { memoryEscrows } from '../web/src/sale/escrows.js';

initSync({ module: readFileSync(join(import.meta.dir, '../web/pkg/gaudy_bg.wasm')) });
const site = gaudy.site();
const campaign = gaudy.campaign();
if (site.network !== 'testnet') throw new Error(`the smoke test runs on testnet, this build is ${site.network}`);
if (!campaign) throw new Error('no campaign runs in this build');

const SERVER = process.env.CAMPAIGN_SERVER ?? 'http://localhost:8645';
/** Each run is a client of its own, so that runs do not share a day's sessions. */
const CLIENT = `10.${[0, 0, 0].map(() => Math.floor(Math.random() * 256)).join('.')}`;
const chain = createStellar({ gaudy, rpc: createRpc(site.rpc), horizon: createHorizon(site.horizon) });
const server = new rpc.Server(site.rpc[0]);

/** A failed check is reported and the run goes on, so that one run shows every story that fails. */
const failed: string[] = [];
function check(ok: unknown, what: string) {
  if (!ok) failed.push(what);
  console.log(`${ok ? '✓' : '✗'} ${what}`);
}

async function ask(method: 'GET' | 'POST', path: string, body?: object) {
  const response = await fetch(`${SERVER}${path}`, {
    method,
    headers: { 'content-type': 'application/json', 'cf-connecting-ip': CLIENT },
    body: body && JSON.stringify(body),
  });
  const text = await response.text();
  try {
    return { status: response.status, ...JSON.parse(text) };
  } catch {
    // A crash answers with no JSON: the story it was in fails, the rest go on.
    return { status: response.status, error: text.slice(0, 200) };
  }
}

async function funded() {
  const keys = Keypair.random();
  const response = await fetch(`https://friendbot.stellar.org?addr=${keys.publicKey()}`);
  if (!response.ok) throw new Error(`friendbot would not fund ${keys.publicKey()}`);
  return keys;
}

/** What `method` answers, read by simulation. */
async function read(contract: string, method: string, args: xdr.ScVal[] = []) {
  const source = await server.getAccount(wallet.publicKey());
  const tx = new TransactionBuilder(source, { fee: BASE_FEE, networkPassphrase: Networks.TESTNET })
    .addOperation(Operation.invokeContractFunction({ contract, function: method, args }))
    .setTimeout(60)
    .build();
  const sim = await server.simulateTransaction(tx);
  if (rpc.Api.isSimulationError(sim)) throw new Error(sim.error);
  return scValToNative(sim.result!.retval);
}
const str = (s: string) => nativeToScVal(s, { type: 'string' });
const u32 = (n: number) => nativeToScVal(n, { type: 'u32' });
const addr = (a: string) => Address.fromString(a).toScVal();
const hex = (b: Uint8Array) => Buffer.from(b).toString('hex');
const nonce = () => hex(crypto.getRandomValues(new Uint8Array(32)));

const wallet = await funded();
console.log(`wallet ${wallet.publicKey()}, client ${CLIENT}`);
async function sign(unsigned: string) {
  const tx = TransactionBuilder.fromXDR(unsigned, Networks.TESTNET);
  tx.sign(wallet);
  return tx.toEnvelope().toXDR('base64');
}

/** Three letters no word list nor Rust holds, so that a run's word is new and can be a name. */
function freshWord() {
  const letters = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';
  const pick = () => letters[Math.floor(Math.random() * 26)];
  return pick() + pick() + pick();
}

/**
 * A find of `kind` (an engine of that kind) for a fresh word behind `?`, as
 * the page would hunt it: `{find, hunt}`, the hunt as the claim takes it.
 */
function hunted(engine: gaudy.Engine, kind: 'G' | 'C') {
  for (;;) {
    const word = freshWord();
    let placements;
    try {
      placements = gaudy.quote(kind, word.toLowerCase(), 'A');
    } catch {
      continue;
    }
    const placed = placements.find((p: any) => p.prefix === `${kind}?${word}`);
    engine.setHunts([{ id: 1, prefix: placed.prefix, suffix: '' }]);
    for (;;) {
      const find = engine.grind(4).finds.find((f: any) => f.hunt === 1);
      if (find) return { find, hunt: { word: word.toLowerCase(), prefix: placed.prefix, suffix: '' } };
    }
  }
}

/** A claim with a token and a name still free, regrinding if an earlier run took the word. */
async function claimed(engine: gaudy.Engine, kind: 'G' | 'C', session: string) {
  for (;;) {
    const { find, hunt } = hunted(engine, kind);
    const answer = await ask('POST', '/claim', { nonce: session, address: find.address, buyer: wallet.publicKey(), hunt });
    if (answer.status !== 200) throw new Error(`claim refused: ${JSON.stringify(answer)}`);
    if (answer.token && answer.named) return { find, hunt, answer };
    engine.forget(find.handle);
  }
}

/** Waits until the server delivered the sale of `address`. */
async function delivered(address: string) {
  for (let k = 0; k < 90; k++) {
    const sale = await ask('GET', `/sale/${address}`);
    if (sale.state === 'done' || sale.state === 'stuck') return sale;
    await Bun.sleep(2000);
  }
  throw new Error(`${address} was not delivered`);
}

/** What a wallet's `signAuthEntry` gives for the claim's consent: its signature of the preimage's hash, in base64. */
function consent(preimage: string) {
  return Buffer.from(wallet.sign(hash(Buffer.from(preimage, 'base64')))).toString('base64');
}

/** The token on `address`, as the chain holds it, is the one the claim drew. */
async function holds(address: string, kind: 'G' | 'C', claim: any, session: string, seed: string) {
  const id = await read(campaign.nft, 'token_of', [addr(address)]);
  if (id == null) return false;
  const token = await read(campaign.nft, 'token', [u32(id)]);
  const drawn = gaudy.drawToken(token.seed, kind, token.level, ['plain', 'cool', 'legendary'][token.tier]);
  return (
    token.owner === address &&
    token.word === claim.word &&
    token.level === claim.level &&
    hex(token.nonce) === session &&
    hex(token.seed) === hex(gaudy.tokenSeed(Buffer.from(seed, 'hex'), address)) &&
    Bun.deepEquals(drawn, claim.draw)
  );
}
const nameOf = (name: string) => read(campaign.registry, 'fetch_account_id', [str(name)]).catch(() => null);

// A session's luck.
const session = nonce();
const { seed } = await ask('POST', '/session', { nonce: session });
check(/^[0-9a-f]{64}$/.test(seed), 'a session draws its seed');
check((await ask('POST', '/session', { nonce: session })).seed === seed, 'the same nonce keeps the same seed');

// A G sale.
const accounts = new gaudy.Engine('G');
const g = await claimed(accounts, 'G', session);
check(g.answer.draw && g.answer.price === g.find.price, `G ${g.find.address}: the claim shows ${g.answer.word}'s token and its name, at the find's price`);
check(typeof g.answer.consent === 'string', 'the claim offers the name’s consent to sign');
// Every address its own NFT, the same address the same one: other finds of
// the session draw otherwise (one of several, as two may draw alike).
const reclaimed = await ask('POST', '/claim', { nonce: session, address: g.find.address, buyer: wallet.publicKey(), hunt: g.hunt });
const others: { address: string; hunt: object; draw: any }[] = [];
for (let k = 0; k < 4; k++) {
  const { find, hunt } = hunted(accounts, 'G');
  others.push({ address: find.address, hunt, draw: (await ask('POST', '/claim', { nonce: session, address: find.address, buyer: wallet.publicKey(), hunt })).draw });
  accounts.forget(find.handle);
}
check(Bun.deepEquals(reclaimed.draw, g.answer.draw), 'the same address claimed again shows the same NFT');
check(others.some(({ draw }) => draw && !Bun.deepEquals(draw.traits, g.answer.draw.traits)), 'other addresses of the session show other NFTs');
const gConsent = consent(g.answer.consent);
const gBought = await buyAccount({ gaudy, chain, engine: accounts, find: g.find, wallet: wallet.publicKey(), sign });
check(gBought.status === 'bought', 'the wallet signs the name’s consent, then buys');
const gPaid = await ask('POST', '/paid', { address: g.find.address, hash: gBought.hash, consent: gConsent });
check(gPaid.status === 200 && gPaid.consent, `the server takes the payment and the consent ${JSON.stringify(gPaid)}`);
const gSale = await delivered(g.find.address);
check(gSale.state === 'done' && gSale.token !== null && gSale.named, `token ${gSale.token} delivered, named ${g.answer.name}`);
check(await holds(g.find.address, 'G', g.answer, session, seed), 'the account holds exactly the token the claim drew');
check((await nameOf(g.answer.name)) === g.find.address, `${g.answer.name} points at it in ${campaign.registryName}/`);
const after = await ask('POST', '/claim', { nonce: session, address: others[0]!.address, buyer: wallet.publicKey(), hunt: others[0]!.hunt });
check(after.status === 200 && Bun.deepEquals(after.draw, others[0]!.draw), 'after the sale, the session goes on: an address seen before shows the same NFT');
check((await ask('POST', '/paid', { address: g.find.address, hash: gBought.hash, consent: gConsent })).status === 200, 'the same payment again delivers nothing more');

// A C sale, for the NFT contract to deploy.
const cSession = nonce();
const cSeed = (await ask('POST', '/session', { nonce: cSession })).seed;
const contracts = new gaudy.Engine('C', campaign.nft);
const c = await claimed(contracts, 'C', cSession);
const escrows = memoryEscrows();
const cSold = await buyContract({ gaudy, chain, engine: contracts, find: c.find, wallet: wallet.publicKey(), deployer: campaign.nft, sign, escrows });
check(cSold.status === 'bought', `C ${c.find.address} bought for the NFT contract as its deployer`);
const otherSalt = hex(crypto.getRandomValues(new Uint8Array(32)));
check((await ask('POST', '/paid', { address: c.find.address, hash: cSold.hash, salt: otherSalt })).error === 'salt', 'a salt for another address is refused');
check((await ask('POST', '/paid', { address: c.find.address, hash: cSold.hash, salt: cSold.salt })).status === 200, 'the salt, once paid, goes to the server');
const cSale = await delivered(c.find.address);
check(cSale.state === 'done' && cSale.token !== null && cSale.named, `token ${cSale.token} delivered, named ${c.answer.name}`);
const admin = await read(c.find.address, 'admin').catch(() => null);
check(admin && Address.fromString(admin).toString() === wallet.publicKey(), 'the placeholder stands at the address, the payer its admin');
check(await holds(c.find.address, 'C', c.answer, cSession, cSeed), 'it holds exactly the token the claim drew');
check((await nameOf(c.answer.name)) === c.find.address, `${c.answer.name} points at it`);

// Payments that buy nothing.
const pSession = nonce();
await ask('POST', '/session', { nonce: pSession });
const p = await claimed(accounts, 'G', pSession);
async function pay(from: Keypair, memo: string, stroops: number) {
  const tx = new TransactionBuilder(await server.getAccount(from.publicKey()), { fee: BASE_FEE, networkPassphrase: Networks.TESTNET })
    .addOperation(Operation.payment({ destination: site.payTo, asset: Asset.native(), amount: (stroops / 1e7).toFixed(7) }))
    .addMemo(Memo.hash(memo))
    .setTimeout(60)
    .build();
  tx.sign(from);
  const sent = await server.sendTransaction(tx);
  for (;;) {
    const got = await server.getTransaction(sent.hash);
    if (got.status === 'SUCCESS') return sent.hash;
    if (got.status === 'FAILED') throw new Error(`payment ${sent.hash} failed`);
    await Bun.sleep(1000);
  }
}
const memo = hex(Keypair.fromPublicKey(p.find.address).rawPublicKey());
const short = await pay(wallet, memo, p.answer.price - 1);
check((await ask('POST', '/paid', { address: p.find.address, hash: short })).error === 'price', 'a payment one stroop short buys nothing');
check((await ask('POST', '/paid', { address: p.find.address, hash: gBought.hash })).error === 'mismatch', 'a payment for another address buys nothing');
const stranger = await funded();
const theirs = await pay(stranger, memo, p.answer.price);
check((await ask('POST', '/paid', { address: p.find.address, hash: theirs })).error === 'unclaimed', 'a payment from a wallet without the claim buys nothing');
const bare = await pay(wallet, memo, p.answer.price);
check((await ask('POST', '/paid', { address: p.find.address, hash: bare })).error === 'unsold', 'a payment that created no account buys nothing');
const pBought = await buyAccount({ gaudy, chain, engine: accounts, find: p.find, wallet: wallet.publicKey(), sign });
const forged = await ask('POST', '/paid', { address: p.find.address, hash: pBought.hash, consent: consent(g.answer.consent) });
check(forged.status === 200 && !forged.consent, 'the sale itself is taken, without a consent signed for another address');
const again = await pay(wallet, memo, p.answer.price);
check((await ask('POST', '/paid', { address: p.find.address, hash: again })).error === 'taken', 'a second payment for the same sale takes nothing');
const pSale = await delivered(p.find.address);
check(pSale.state === 'done' && pSale.token !== null && !pSale.named, 'and the sale is delivered once, its token without the name');

// A client's day of sessions.
let refused = false;
for (let k = 0; k < 50 && !refused; k++) refused = (await ask('POST', '/session', { nonce: nonce() })).error === 'sessions';
check(refused, 'a client opens its day of sessions, then no more');

if (failed.length) {
  console.log(`campaign smoke FAILED:\n- ${failed.join('\n- ')}`);
  process.exit(1);
}
console.log('campaign smoke passed');
