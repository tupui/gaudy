// Campaign sales on testnet through the local campaign server (worker/,
// `make campaign-dev`, then the launch configuration `campaign`): real G and C
// sales by the browser module and the page's own sale code, with throwaway
// friendbot wallets, each handed to the server as the page will.
// - A session's luck: the same seed for the same nonce, every address its own
//   NFT and the same address the same one; past its day's share of draws, a
//   client's new session gets its latest luck again, and is never refused.
// - A G sale: the claim shows the token and the free name; the wallet signs
//   the name's consent before the account exists, buys, and the server
//   delivers the token the claim drew, with the name: its picture and
//   metadata pinned on IPFS, which its token_uri leads to. Nobody without
//   the session's nonce can say the sale is paid first. The session goes on.
// - A C sale for the NFT contract as deployer: the salt, once paid, goes to
//   the server, which puts the placeholder at the address, with the payer as
//   its admin, and the token and the name on it. A salt for another address
//   is refused.
// - A word sells once: another address of a word sold, or of a word whose
//   name someone else holds, is refused before anything is paid.
// - Several buyers of one word: the first signed payment holds it, and only
//   the chain ends that: a payment that failed, or was never sent in its time,
//   frees the word, one that landed sells it. Two at once: one goes out.
// - A C sale whose claim the server does not have: the payer still gets the
//   address, without the NFT. Less than the address's price deploys nothing.
// - What a token stores of its session checks its luck under the luck key
//   (read from worker/.dev.vars, so locally only), in a session that repeats
//   an earlier one's luck too, and opens nothing on the server.
// - Payments that buy nothing: less than the claim, for another address,
//   from another wallet, for an account no sale created, or for a sale
//   already paid by another transaction.
//
//   make campaign-smoke      (the server must be running on :8645)
//   CAMPAIGN_SERVER=https://… make campaign-smoke   (a deployed one)

import { createHmac } from 'node:crypto';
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
  StrKey,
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
import { buyAccount, offerAccount, payAccount } from '../web/src/sale/account.js';
import { buyContract, offerContract, payContract } from '../web/src/sale/contract.js';
import { memoryEscrows } from '../web/src/sale/escrows.js';

initSync({ module: readFileSync(join(import.meta.dir, '../web/pkg/gaudy_bg.wasm')) });
const site = gaudy.site();
const campaign = gaudy.campaign();
if (site.network !== 'testnet') throw new Error(`the smoke test runs on testnet, this build is ${site.network}`);
if (!campaign) throw new Error('no campaign runs in this build');

const SERVER = process.env.CAMPAIGN_SERVER ?? 'http://localhost:8645';
const LOCAL = SERVER.startsWith('http://localhost');
/** Locally, each run is a client of its own, so that runs do not share a day's sessions. */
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
  const response = await fetch(`${SERVER}${path}?network=testnet`, {
    method,
    // Cloudflare refuses a request that names its own client: only the local server takes one.
    headers: { 'content-type': 'application/json', ...(LOCAL ? { 'cf-connecting-ip': CLIENT } : {}) },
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
/** What a token stores of its session: the nonce's hash. */
const originOf = (session: string) => hex(hash(Buffer.from(session, 'hex')));

const wallet = await funded();
console.log(`wallet ${wallet.publicKey()}, client ${CLIENT}`);
const signer = (keys: Keypair) => async (unsigned: string) => {
  const tx = TransactionBuilder.fromXDR(unsigned, Networks.TESTNET);
  tx.sign(keys);
  return tx.toEnvelope().toXDR('base64');
};
const sign = signer(wallet);

/** Three letters no word list nor Rust holds, so that a run's word is new and can be a name. */
function freshWord() {
  const letters = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';
  const pick = () => letters[Math.floor(Math.random() * 26)];
  return pick() + pick() + pick();
}

/**
 * A find of `kind` (an engine of that kind) for a word, fresh unless given,
 * behind `?`, as the page would hunt it: `{find, hunt}`, the hunt as the claim
 * takes it.
 */
function hunted(engine: gaudy.Engine, kind: 'G' | 'C', given?: string) {
  for (;;) {
    const word = given ?? freshWord();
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

/** A claim with its name, regrinding if an earlier run took the word. */
async function claimed(engine: gaudy.Engine, kind: 'G' | 'C', session: string) {
  for (;;) {
    const { find, hunt } = hunted(engine, kind);
    const answer = await ask('POST', '/claim', { nonce: session, nft: campaign.nft, address: find.address, buyer: wallet.publicKey(), hunt });
    if (answer.status !== 200 && answer.error !== 'word') throw new Error(`claim refused: ${JSON.stringify(answer)}`);
    if (answer.named) return { find, hunt, answer };
    engine.forget(find.handle);
  }
}

/** Waits until the server delivered the sale of `address`. */
async function delivered(address: string) {
  for (let k = 0; k < 90; k++) {
    const sale = await ask('GET', `/sale/${address}`);
    if (sale.state === 'done') return sale;
    await Bun.sleep(2000);
  }
  throw new Error(`${address} was not delivered`);
}

/** A pinned file through its gateway URL: its bytes, or null; a gateway may need a moment for a new pin. */
async function fetchPinned(url: string): Promise<Uint8Array | null> {
  for (let k = 0; k < 10; k++) {
    const response = await fetch(url).catch(() => null);
    if (response?.ok) return new Uint8Array(await response.arrayBuffer());
    await Bun.sleep(3000);
  }
  return null;
}

/** What a wallet's `signAuthEntry` gives for the claim's consent: its signature of the preimage's hash, in base64. */
function consent(preimage: string) {
  return Buffer.from(wallet.sign(hash(Buffer.from(preimage, 'base64')))).toString('base64');
}

/**
 * Whether this client is past its day's share of draws, as a machine that ran
 * this twice is on a deployed server: a new session then repeats the luck of
 * its latest one, and a token stores that one's nonce, not its own session's.
 */
const repeats = async (seed: string) => (await ask('POST', '/session', { nonce: nonce() })).seed === seed;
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
    (hex(token.nonce) === originOf(session) || (await repeats(seed))) &&
    hex(token.seed) === hex(gaudy.tokenSeed(Buffer.from(seed, 'hex'), address)) &&
    Bun.deepEquals(drawn, claim.draw)
  );
}
/** Who holds `name` in the registry, which names accounts and contracts apart. */
const nameOf = (kind: 'G' | 'C', name: string) =>
  read(campaign.registry, kind === 'G' ? 'fetch_account_id' : 'fetch_contract_id', [str(name)]).catch(() => null);

/** Someone else registers `name`, for an account of their own. */
async function register(name: string) {
  const tx = new TransactionBuilder(await server.getAccount(wallet.publicKey()), { fee: BASE_FEE, networkPassphrase: Networks.TESTNET })
    .addOperation(Operation.invokeContractFunction({ contract: campaign.registry, function: 'register_account', args: [str(name), addr(wallet.publicKey()), addr(wallet.publicKey())] }))
    .setTimeout(60)
    .build();
  const ready = await server.prepareTransaction(tx);
  ready.sign(wallet);
  const { hash: sent } = await server.sendTransaction(ready);
  const got = await server.pollTransaction(sent, { attempts: 30 });
  if (got.status !== 'SUCCESS') throw new Error(`${name} was not registered: ${got.status}`);
}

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
check(
  Buffer.from(gaudy.consentPreimage(g.find.address, g.answer.name, g.answer.consentNonce, g.answer.consentUntil)).toString('base64') === g.answer.consent,
  'the page builds the very consent the server offers, so it signs nothing else',
);
// Every address its own NFT, the same address the same one: other finds of
// the session draw otherwise (one of several, as two may draw alike).
const reclaimed = await ask('POST', '/claim', { nonce: session, nft: campaign.nft, address: g.find.address, buyer: wallet.publicKey(), hunt: g.hunt });
const others: { address: string; hunt: object; draw: any }[] = [];
for (let k = 0; k < 4; k++) {
  const { find, hunt, answer } = await claimed(accounts, 'G', session);
  others.push({ address: find.address, hunt, draw: answer.draw });
  accounts.forget(find.handle);
}
check(Bun.deepEquals(reclaimed.draw, g.answer.draw), 'the same address claimed again shows the same NFT');
check(others.some(({ draw }) => draw && !Bun.deepEquals(draw.traits, g.answer.draw.traits)), 'other addresses of the session show other NFTs');
const gConsent = consent(g.answer.consent);
const gBought = await buyAccount({ gaudy, chain, engine: accounts, find: g.find, wallet: wallet.publicKey(), sign });
check(gBought.status === 'bought', 'the wallet signs the name’s consent, then buys');
// Front-running: whoever sees the sale on chain, without the session's nonce,
// can neither say it is paid nor drop its consent.
const early = await ask('POST', '/paid', { nonce: nonce(), address: g.find.address, hash: gBought.hash });
check(early.error === 'unclaimed', `without the session's nonce, nobody says the sale is paid ${JSON.stringify(early)}`);
const gPaid = await ask('POST', '/paid', { nonce: session, address: g.find.address, hash: gBought.hash, consent: gConsent });
check(gPaid.status === 200 && gPaid.consent, `the server takes the payment and the consent ${JSON.stringify(gPaid)}`);
const gSale = await delivered(g.find.address);
check(gSale.state === 'done' && gSale.token !== null && gSale.named, `token ${gSale.token} delivered, named ${g.answer.name}`);
check(await holds(g.find.address, 'G', g.answer, session, seed), 'the account holds exactly the token the claim drew');
check((await nameOf('G', g.answer.name)) === g.find.address, `${g.answer.name} points at it in ${campaign.registryName}/`);
const after = await ask('POST', '/claim', { nonce: session, nft: campaign.nft, address: others[0]!.address, buyer: wallet.publicKey(), hunt: others[0]!.hunt });
check(after.status === 200 && Bun.deepEquals(after.draw, others[0]!.draw), 'after the sale, the session goes on: an address seen before shows the same NFT');
check((await ask('POST', '/paid', { nonce: session, address: g.find.address, hash: gBought.hash, consent: gConsent })).status === 200, 'the same payment again delivers nothing more');
// The chain shows what the token stores of its session: it opens nothing.
const stored = hex((await read(campaign.nft, 'token', [u32(gSale.token)])).nonce);
const replay = await ask('POST', '/claim', { nonce: stored, nft: campaign.nft, address: others[0]!.address, buyer: wallet.publicKey(), hunt: others[0]!.hunt });
check(replay.error === 'session', `the session id a token stores opens no session ${JSON.stringify(replay)}`);
// A C address deploys from the contract its page knew: after a new one, a tab still open must not sell.
const stale = await ask('POST', '/claim', { nonce: session, nft: campaign.registry, address: others[0]!.address, buyer: wallet.publicKey(), hunt: others[0]!.hunt });
check(stale.error === 'release', `a page of another NFT contract is refused before it pays ${JSON.stringify(stale)}`);
// A page of before 2026-12-24 names no contract. It sells for this one, so it goes on.
const older = await ask('POST', '/claim', { nonce: session, address: others[0]!.address, buyer: wallet.publicKey(), hunt: others[0]!.hunt });
check(older.status === 200 && older.token, `a page open since before the upgrade still sells ${JSON.stringify(older.error ?? older.word)}`);
// What the token's URI leads to: its metadata on IPFS, whose picture is pinned too.
const gToken = await read(campaign.nft, 'token', [u32(gSale.token)]);
const gUri = await read(campaign.nft, 'token_uri', [u32(gSale.token)]);
check(gUri === `${campaign.gateway}${gToken.cid}` && gSale.metadata === gUri, `token_uri is the metadata's id behind the gateway: ${gUri}`);
const gMeta = await fetchPinned(gUri);
const meta = gMeta && JSON.parse(new TextDecoder().decode(gMeta));
check(meta?.name === `GAUDY · ${g.answer.word}` && meta?.attributes?.some((a: any) => a.trait_type === 'Word' && a.value === g.answer.word), 'the metadata names the token and its word');
const picture = meta && (await fetchPinned(meta.image));
check(picture && picture.length > 10_000 && Buffer.from(picture.subarray(1, 4)).toString() === 'PNG', `its picture is a PNG on IPFS, ${picture?.length} bytes`);

// A C sale, for the NFT contract to deploy.
const cSession = nonce();
const cSeed = (await ask('POST', '/session', { nonce: cSession })).seed;
const contracts = new gaudy.Engine('C', campaign.nft);
const c = await claimed(contracts, 'C', cSession);
const escrows = memoryEscrows();
const cSold = await buyContract({ gaudy, chain, engine: contracts, find: c.find, wallet: wallet.publicKey(), deployer: campaign.nft, sign, escrows });
check(cSold.status === 'bought', `C ${c.find.address} bought for the NFT contract as its deployer`);
const otherSalt = hex(crypto.getRandomValues(new Uint8Array(32)));
check((await ask('POST', '/paid', { nonce: cSession, address: c.find.address, hash: cSold.hash, salt: otherSalt })).error === 'salt', 'a salt for another address is refused');
check((await ask('POST', '/paid', { nonce: cSession, address: c.find.address, hash: cSold.hash, salt: cSold.salt })).status === 200, 'the salt, once paid, goes to the server');
const cSale = await delivered(c.find.address);
check(cSale.state === 'done' && cSale.token !== null && cSale.named, `token ${cSale.token} delivered, named ${c.answer.name}`);
const admin = await read(c.find.address, 'admin').catch(() => null);
check(admin && Address.fromString(admin).toString() === wallet.publicKey(), 'the placeholder stands at the address, the payer its admin');
check(await holds(c.find.address, 'C', c.answer, cSession, cSeed), 'it holds exactly the token the claim drew');
check((await nameOf('C', c.answer.name)) === c.find.address, `${c.answer.name} points at it`);

// A word sells once, on an address of either kind, and with its name.
const twin = hunted(contracts, 'C', g.answer.word);
const refused = await ask('POST', '/claim', { nonce: cSession, nft: campaign.nft, address: twin.find.address, buyer: wallet.publicKey(), hunt: twin.hunt });
check(refused.error === 'word', `${g.answer.word} is sold: another address of it is refused before it pays ${JSON.stringify(refused)}`);
const named = await claimed(accounts, 'G', session);
await register(named.answer.name);
const squatted = await ask('POST', '/claim', { nonce: session, nft: campaign.nft, address: named.find.address, buyer: wallet.publicKey(), hunt: named.hunt });
check(squatted.error === 'word', `someone else takes the name ${named.answer.name}: the address no longer sells ${JSON.stringify(squatted)}`);

// Several buyers of one word, each with an address of it and a claim that said it was free.
const contested = (await claimed(accounts, 'G', session)).answer.word;
async function buyerOf(engine: gaudy.Engine, kind: 'G' | 'C') {
  const keys = await funded();
  const { find, hunt } = hunted(engine, kind, contested);
  const [own, buyer, address] = [kind === 'G' ? session : cSession, keys.publicKey(), find.address];
  const kept = memoryEscrows();
  const sale = { gaudy, chain, engine, find, wallet: buyer, deployer: campaign.nft, sign: signer(keys), escrows: kept };
  const claim = () => ask('POST', '/claim', { nonce: own, nft: campaign.nft, address, buyer, hunt });
  const hold = ({ hash, maxTime }: { hash: string; maxTime: number }) => ask('POST', '/hold', { nonce: own, address, buyer, hash, until: maxTime });
  check((await claim()).status === 200, `${contested} is free: ${address} may be bought`);
  return {
    keys, address, kept, claim, hold,
    offer: () => (kind === 'G' ? offerAccount(sale) : offerContract(sale)) as Promise<any>,
    pay: (offer: any, held: (offer: any) => Promise<any>) => (kind === 'G' ? payAccount : payContract)({ ...sale, offer, hold: held } as any) as Promise<any>,
    tell: (sold: any) => ask('POST', '/paid', { nonce: own, address, hash: sold.hash, salt: sold.salt }),
  };
}
const [slow, one, two] = [await buyerOf(accounts, 'G'), await buyerOf(accounts, 'G'), await buyerOf(contracts, 'C')];
/** A signed payment of `slow`'s that the chain will refuse: more than the wallet holds. */
const doomed = new TransactionBuilder(await server.getAccount(slow.keys.publicKey()), { fee: BASE_FEE, networkPassphrase: Networks.TESTNET })
  .addOperation(Operation.payment({ destination: site.payTo, asset: Asset.native(), amount: '1000000' }))
  .setTimeout(300)
  .build();
doomed.sign(slow.keys);
const until = Number(doomed.timeBounds!.maxTime);
check((await slow.hold({ hash: hex(doomed.hash()), maxTime: until })).held, 'a signed payment holds its word');
const stopped = await two
  .pay(await two.offer(), async (offer) => {
    const { error } = await two.hold(offer);
    if (error) throw Object.assign(new Error(error), { name: error });
  })
  .catch((error) => error.name);
check(stopped === 'word' && !(await two.kept.all()).length, `another buyer's signed payment is not sent (${stopped})`);
check((await one.claim()).error === 'word', 'and a card of the word says it is taken');
await server.sendTransaction(doomed);
check((await server.pollTransaction(hex(doomed.hash()), { attempts: 30 })).status === 'FAILED', 'the first payment fails on chain');
check((await one.claim()).status === 200, 'so the word is free again, at once');
// Any transaction that is in will not do: it must buy the address, at its price.
check((await slow.hold({ hash: await pay(slow.keys, hex(Keypair.fromPublicKey(slow.address).rawPublicKey()), 1), maxTime: until })).held, 'a payment of one stroop is told as the sale');
check((await one.claim()).status === 200, 'and holds nothing');
// Signed and never sent: its time limit ends it, as the ledgers tell time.
const never = { hash: nonce(), maxTime: Math.floor(Date.now() / 1000) + 5 };
check((await slow.hold(never)).held, 'another payment holds the word, and is never sent');
check((await one.claim()).error === 'word', 'while it may still land, the word is taken');
const offers = [await one.offer(), await two.offer()] as const;
while (Number((await server.getTransaction(never.hash)).latestLedgerCloseTime) <= never.maxTime) await Bun.sleep(1000);
const asked = await Promise.all([one.hold(offers[0]), two.hold(offers[1])]);
check(asked.filter((a) => a.held).length === 1 && asked.some((a) => a.error === 'word'), `then two buyers at once: one gets the word ${JSON.stringify(asked)}`);
const [winner, loser, offer] = asked[0].held ? [one, two, offers[0]] : [two, one, offers[1]];
const won = await winner.pay(offer, () => winner.hold(offer));
check(won.status === 'bought', `${winner.address} is bought`);
check((await loser.claim()).error === 'word', 'the payment is in: the word is sold before the server hears of it');
check((await winner.tell(won)).status === 200, 'and the server takes the payment');
const wonSale = await delivered(winner.address);
check(wonSale.token !== null, `token ${wonSale.token} delivered to the one who paid`);

// A C sale the server has no claim of: a claim pruned, lost, or of another session.
const lost = hunted(contracts, 'C');
const lostSold = await buyContract({ gaudy, chain, engine: contracts, find: lost.find, wallet: wallet.publicKey(), deployer: campaign.nft, sign, escrows });
const lostPaid = await ask('POST', '/paid', { nonce: nonce(), address: lost.find.address, hash: lostSold.hash, salt: lostSold.salt, hunt: lost.hunt });
check(lostPaid.status === 200, `a paid C sale without its claim is taken ${JSON.stringify(lostPaid)}`);
const lostSale = await delivered(lost.find.address);
const lostAdmin = await read(lost.find.address, 'admin').catch(() => null);
check(lostAdmin && Address.fromString(lostAdmin).toString() === wallet.publicKey(), 'the address is deployed, its payer the admin');
check(lostSale.token === null && !lostSale.named, 'and comes without the NFT no card showed');

// A salt ground without the page, paid one stroop under its address's price.
function ownSalt() {
  for (;;) {
    const salt = crypto.getRandomValues(new Uint8Array(32));
    const address = StrKey.encodeContract(
      hash(
        xdr.HashIdPreimage.envelopeTypeContractId(
          new xdr.HashIdPreimageContractId({
            networkId: hash(Buffer.from(Networks.TESTNET)),
            contractIdPreimage: xdr.ContractIdPreimage.contractIdPreimageFromAddress(
              new xdr.ContractIdPreimageFromAddress({ address: Address.fromString(campaign.nft).toScAddress(), salt: Buffer.from(salt) }),
            ),
          }),
        ).toXDR(),
      ),
    );
    const hunt = { word: address.slice(2, 5).toLowerCase(), prefix: `C?${address.slice(2, 5)}`, suffix: '' };
    try {
      return { salt: hex(salt), address, hunt, price: gaudy.claim(address, hunt).price };
    } catch {
      // Digits, or a denied word: another salt.
    }
  }
}
const cheap = ownSalt();
const cheapPaid = await pay(wallet, hex(StrKey.decodeContract(cheap.address)), cheap.price - 1);
const cheapTold = await ask('POST', '/paid', { nonce: nonce(), address: cheap.address, hash: cheapPaid, salt: cheap.salt, hunt: cheap.hunt });
check(cheapTold.error === 'price', `a home-made salt paid under its address's price deploys nothing ${JSON.stringify(cheapTold)}`);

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
check((await ask('POST', '/paid', { nonce: pSession, address: p.find.address, hash: short })).error === 'price', 'a payment one stroop short buys nothing');
check((await ask('POST', '/paid', { nonce: pSession, address: p.find.address, hash: gBought.hash })).error === 'mismatch', 'a payment for another address buys nothing');
const stranger = await funded();
const theirs = await pay(stranger, memo, p.answer.price);
check((await ask('POST', '/paid', { nonce: pSession, address: p.find.address, hash: theirs })).error === 'unclaimed', 'a payment from a wallet without the claim buys nothing');
const bare = await pay(wallet, memo, p.answer.price);
check((await ask('POST', '/paid', { nonce: pSession, address: p.find.address, hash: bare })).error === 'unsold', 'a payment that created no account buys nothing');
const pBought = await buyAccount({ gaudy, chain, engine: accounts, find: p.find, wallet: wallet.publicKey(), sign });
const forged = await ask('POST', '/paid', { nonce: pSession, address: p.find.address, hash: pBought.hash, consent: consent(g.answer.consent) });
check(forged.status === 200 && !forged.consent, 'the sale itself is taken, without a consent signed for another address');
const again = await pay(wallet, memo, p.answer.price);
check((await ask('POST', '/paid', { nonce: pSession, address: p.find.address, hash: again })).error === 'taken', 'a second payment for the same sale takes nothing');
const pSale = await delivered(p.find.address);
check(pSale.state === 'done' && pSale.token !== null && !pSale.named, 'and the sale is delivered once, its token without the name');

// A client's day of sessions: past its share of draws, its latest luck again,
// never a refusal. (A deployed server knows the client by its real IP, which
// earlier runs may have used up: then every new session repeats.)
const seeds: string[] = [];
// Until two new sessions in a row draw the same luck: the share is used up (at most 60, under the rate limit).
while (seeds.length < 60 && !(seeds.length > 1 && seeds.at(-1) === seeds.at(-2))) seeds.push((await ask('POST', '/session', { nonce: nonce() })).seed);
for (let k = 0; k < 3; k++) seeds.push((await ask('POST', '/session', { nonce: nonce() })).seed);
check(seeds.every((x) => /^[0-9a-f]{64}$/.test(x)), `a client past its share still gets a session (${seeds.length} opened)`);
check(seeds.length < 63 && seeds.slice(-4).every((x) => x === seeds.at(-1)), 'past its share of draws, a client gets its latest luck again');

// Once the luck key is published, every token's luck can be checked, a session's that repeated an earlier one's too.
if (LOCAL) {
  const key = readFileSync(join(import.meta.dir, '../worker/.dev.vars'), 'utf8').match(/^TESTNET_LUCK_KEY="?([0-9a-f]{64})/m)![1]!;
  const rSession = nonce();
  const repeated = (await ask('POST', '/session', { nonce: rSession })).seed;
  check(repeated === seeds.at(-1), 'one more session repeats the luck');
  const r = await claimed(accounts, 'G', rSession);
  const rBought = await buyAccount({ gaudy, chain, engine: accounts, find: r.find, wallet: wallet.publicKey(), sign });
  await ask('POST', '/paid', { nonce: rSession, address: r.find.address, hash: rBought.hash });
  const rSale = await delivered(r.find.address);
  for (const [what, id, address] of [['a drawn', gSale.token, g.find.address], ['a repeated', rSale.token, r.find.address]] as const) {
    const token = await read(campaign.nft, 'token', [u32(id)]);
    const luck = createHmac('sha256', Buffer.from(key, 'hex')).update(token.nonce).digest();
    check(hex(gaudy.tokenSeed(luck, address)) === hex(token.seed), `the luck key checks the token of ${what} session`);
  }
}

if (failed.length) {
  console.log(`campaign smoke FAILED:\n- ${failed.join('\n- ')}`);
  process.exit(1);
}
console.log('campaign smoke passed');
