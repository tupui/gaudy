// Sales on testnet without a page: the browser module and the page's own
// network and sale code, with a throwaway friendbot wallet. Agents buy like
// this. The page's flows are the end-to-end tests' (web/e2e).
// - A G account. What the wallet signs is exactly the sale, decoded by
//   stellar-sdk, not our code. Then the account is the wallet's alone.
// - What the module refuses: another price, another address, a find it
//   dropped, a denied word. The account again: TAKEN, and nothing signed.
// - A C address for a contract as its deployer: what the wallet signs, and
//   the salt, which gives the address (stellar-sdk).
// - A C sale that someone wraps in a fee bump, and whose tab closes: a second
//   try pays nothing more, and gets the salt.
//
//   make smoke      (builds web/pkg first)

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { Address, Asset, Horizon, Keypair, Networks, StrKey, TransactionBuilder, hash, xdr } from '@stellar/stellar-sdk';

import { initSync } from '../web/pkg/gaudy.js';
import * as gaudy from '../web/pkg/gaudy.js';
import { createHorizon } from '../web/src/net/horizon.js';
import { createRpc } from '../web/src/net/rpc.js';
import { createStellar } from '../web/src/net/stellar.js';
import { buyAccount } from '../web/src/sale/account.js';
import { buyContract, settlePending } from '../web/src/sale/contract.js';
import { memoryEscrows } from '../web/src/sale/escrows.js';

initSync({ module: readFileSync(join(import.meta.dir, '../web/pkg/gaudy_bg.wasm')) });
const site = gaudy.site();
if (site.network !== 'testnet') throw new Error(`the smoke test runs on testnet, this build is ${site.network}`);

const rpc = createRpc(site.rpc);
const chain = createStellar({ gaudy, rpc, horizon: createHorizon(site.horizon) });
const horizon = new Horizon.Server(site.horizon);

function check(ok: unknown, what: string) {
  if (!ok) throw new Error(`FAILED: ${what}`);
  console.log(`✓ ${what}`);
}

async function funded() {
  const keys = Keypair.random();
  const response = await fetch(`https://friendbot.stellar.org?addr=${keys.publicKey()}`);
  if (!response.ok) throw new Error(`friendbot would not fund ${keys.publicKey()}`);
  return keys;
}

const keys = await funded();
const wallet = keys.publicKey();
console.log(`wallet ${wallet}`);

/** What the wallet was last asked to sign. */
let asked: any;
async function sign(unsigned: string) {
  asked = TransactionBuilder.fromXDR(unsigned, Networks.TESTNET);
  asked.sign(keys);
  return asked.toEnvelope().toXDR('base64');
}
const neverSign = () => Promise.reject(new Error('signed'));

/** Whether the wallet was asked to sign one payment of `price` to us naming `address`, then `rest`, and nothing more. */
async function askedFor(address: string, price: number, seq: bigint, rest: any[] = []) {
  const bytes = address[0] === 'G' ? StrKey.decodeEd25519PublicKey(address) : StrKey.decodeContract(address);
  const payment = { type: 'payment', destination: site.payTo, asset: Asset.native(), amount: (price / 1e7).toFixed(7) };
  const ops = asked.operations.map((op: any) => Object.fromEntries(Object.entries(op).filter(([, value]) => value !== undefined)));
  const expires = Number(asked.timeBounds.maxTime) - Date.now() / 1000;
  return (
    asked.source === wallet &&
    asked.sequence === String(seq + 1n) &&
    Number(asked.fee) === 10_000 * ops.length &&
    asked.timeBounds.minTime === '0' &&
    expires > 200 &&
    expires <= 300 &&
    asked.memo.type === 'hash' &&
    Buffer.from(asked.memo.value).equals(Buffer.from(bytes)) &&
    Bun.deepEquals(ops, [payment, ...rest])
  );
}

async function paidTo(txHash: string, price: number) {
  const ops = await horizon.operations().forTransaction(txHash).call();
  const payment: any = ops.records.find((op: any) => op.type === 'payment' && op.to === site.payTo);
  return payment && Math.round(Number(payment.amount) * 1e7) === price;
}

/** Grinds until the engine reports a find for `prefix`. */
function hunt(engine: gaudy.Engine, prefix: string) {
  engine.setHunts([{ id: 1, prefix, suffix: '' }]);
  for (;;) {
    for (const find of engine.grind(4).finds) {
      if (find.hunt === 1) return find;
      engine.forget(find.handle);
    }
  }
}

/** The contract `deployer` deploys with `salt`, by stellar-sdk. */
function deploysAt(deployer: string, salt: string) {
  const preimage = xdr.HashIdPreimage.envelopeTypeContractId(
    new xdr.HashIdPreimageContractId({
      networkId: hash(Buffer.from(Networks.TESTNET)),
      contractIdPreimage: xdr.ContractIdPreimage.contractIdPreimageFromAddress(
        new xdr.ContractIdPreimageFromAddress({ address: Address.fromString(deployer).toScAddress(), salt: Buffer.from(salt, 'hex') }),
      ),
    }),
  );
  return StrKey.encodeContract(hash(preimage.toXDR()));
}

// A G account.
const accounts = new gaudy.Engine('G');
const g = hunt(accounts, 'GA');
let { seq } = (await chain.account(wallet))!;
const refused = (act: () => unknown) => {
  try {
    act();
    return 'nothing';
  } catch (error: any) {
    return error.name;
  }
};
const sell = (address: string, price: number) => () => accounts.sellAccount(g.handle, address, wallet, seq, 5_000_000, 0, price);
check(refused(sell(g.address, g.price + 1)) === 'price', 'another price is refused');
check(refused(sell(wallet, g.price)) === 'mismatch', 'another address is refused');
check(refused(() => accounts.setHunts([{ id: 2, prefix: 'G?ELON', suffix: '' }])) === 'denied', 'a denied word is not hunted');

const bought = await buyAccount({ gaudy, chain, engine: accounts, find: g, wallet, sign });
check(bought.status === 'bought', `G ${g.address} bought for ${gaudy.formatXlm(g.price)} XLM`);
const handover = [
  { type: 'createAccount', destination: g.address, startingBalance: (bought.funding! / 1e7).toFixed(7) },
  {
    type: 'setOptions',
    source: g.address,
    masterWeight: 0,
    lowThreshold: 1,
    medThreshold: 1,
    highThreshold: 1,
    signer: { ed25519PublicKey: wallet, weight: 1 },
  },
];
check(await askedFor(g.address, g.price, seq, handover), 'the wallet signed the payment, the new account and its handover, and nothing more');
const account = await horizon.loadAccount(g.address);
const weights = Object.fromEntries(account.signers.map((s) => [s.key, s.weight]));
check(Bun.deepEquals(weights, { [g.address]: 0, [wallet]: 1 }), 'the wallet is its only signer, its own key has no weight');
const { low_threshold, med_threshold, high_threshold } = account.thresholds;
check([low_threshold, med_threshold, high_threshold].every((t) => t === 1), 'the thresholds are 1, which weight 0 never meets');
check(await paidTo(bought.hash!, g.price), 'PAY_TO received the price');
check(refused(sell(g.address, g.price)) === 'gone', 'a find that was sold is gone');
const again = await buyAccount({ gaudy, chain, engine: accounts, find: g, wallet, sign: neverSign });
check(again.status === 'taken', 'the account again shows TAKEN, and nothing is signed');

// A C address, for a contract to deploy.
const factory = StrKey.encodeContract(Buffer.from(crypto.getRandomValues(new Uint8Array(32))));
const byFactory = new gaudy.Engine('C', factory);
const escrows = memoryEscrows();
const c = hunt(byFactory, 'CA');
({ seq } = (await chain.account(wallet))!);
const sold = await buyContract({ gaudy, chain, engine: byFactory, find: c, wallet, deployer: factory, sign, escrows });
check(sold.status === 'bought', `C ${c.address} bought for a contract as its deployer`);
check(await askedFor(c.address, c.price, seq), 'the wallet signed the payment, and nothing more');
check(deploysAt(factory, sold.salt!) === c.address, 'the salt deploys at the bought address');
check(await paidTo(sold.hash!, c.price), 'PAY_TO received the price');
const [record] = await escrows.all();
check(!Buffer.from(record.escrow).includes(Buffer.from(sold.salt!, 'hex')), 'the escrow, kept until the buyer is done with the salt, does not show it');
await escrows.delete(sold.hash!);

// A C sale for the wallet to deploy. A stranger wraps the payment in a fee
// bump as it goes out, and the tab closes.
const stranger = await funded();
const byWallet = new gaudy.Engine('C', wallet);
const d = hunt(byWallet, 'CA');
const closing = {
  ...chain,
  async send(envelope: Uint8Array) {
    const inner: any = TransactionBuilder.fromXDR(Buffer.from(envelope).toString('base64'), Networks.TESTNET);
    const bump = TransactionBuilder.buildFeeBumpTransaction(stranger, '20000', inner, Networks.TESTNET);
    bump.sign(stranger);
    const sent = await rpc.call('sendTransaction', { transaction: bump.toXDR() });
    throw Object.assign(new Error(`the tab closed, the fee bump ${sent.status}`), { name: 'closed' });
  },
};
const closed = await buyContract({ gaudy, chain: closing, engine: byWallet, find: d, wallet, deployer: wallet, sign, escrows }).catch((e) => e);
check(closed.name === 'closed' && closed.message.endsWith('PENDING'), 'someone sends the payment in a fee bump, and the tab closes');
// The second try may not sign: a signature would mean a second payment.
const retried = await buyContract({ gaudy, chain, engine: byWallet, find: d, wallet, deployer: wallet, sign: neverSign, escrows });
check(retried.status === 'bought' && deploysAt(wallet, retried.salt!) === d.address, 'a second try waits for that payment and gets the salt');
check(await paidTo(retried.hash!, d.price), 'PAY_TO received the price');
const [reopened] = await settlePending({ gaudy, chain, escrows });
check(reopened?.salt === retried.salt, 'the next visit opens the same salt from the record alone');

console.log('smoke passed');
