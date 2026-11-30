// The sale end to end on testnet, through the browser module and the page's
// own network and sale code, with a throwaway friendbot wallet:
// - a G account bought at its price: PAY_TO credited, the wallet its only
//   signer, master weight 0, thresholds 1, the memo naming the account;
// - the same account offered again: TAKEN, nothing moves;
// - a C address bought: its salt, from the buyer's deployer, gives the
//   address (checked with stellar-sdk, not our code);
// - a C sale whose tab closed right after sending: a second try pays nothing
//   more, and the next visit opens the salt from the browser's record alone;
// - a G and a C found by their end, which take other paths through the
//   kernels: the checksum, and for a G either sign of its point;
// - purchases list the sales, and a receipt prices one in EUR.
//
//   make smoke      (builds web/pkg first)

import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { Address, Horizon, Keypair, Networks, StrKey, TransactionBuilder, hash, xdr } from '@stellar/stellar-sdk';

import { initSync } from '../web/pkg/gaudy.js';
import * as gaudy from '../web/pkg/gaudy.js';
import { createHorizon } from '../web/src/net/horizon.js';
import { createRpc } from '../web/src/net/rpc.js';
import { createStellar } from '../web/src/net/stellar.js';
import { buyAccount } from '../web/src/sale/account.js';
import { buyContract, settlePending } from '../web/src/sale/contract.js';
import { memoryEscrows } from '../web/src/sale/escrows.js';
import { purchases } from '../web/src/sale/purchases.js';
import { receiptFor } from '../web/src/sale/receipt.js';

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

async function friendbot(address: string) {
  const response = await fetch(`https://friendbot.stellar.org?addr=${address}`);
  if (!response.ok) throw new Error(`friendbot would not fund ${address}`);
}

/** A wallet that signs whatever envelope it is given, as a browser wallet would after the buyer approves. */
function signer(keys: Keypair) {
  return async (unsigned: string) => {
    const tx = TransactionBuilder.fromXDR(unsigned, Networks.TESTNET);
    tx.sign(keys);
    return tx.toEnvelope().toXDR('base64');
  };
}

/** Grinds until the engine reports a find for hunt 1. */
function huntFind(engine: gaudy.Engine) {
  for (;;) {
    for (const find of engine.grind(4).finds) {
      if (find.hunt === 1) return find;
      engine.forget(find.handle);
    }
  }
}

/** The contract the wallet deploys with `salt`, by stellar-sdk. */
function deploysAt(salt: string) {
  const preimage = xdr.HashIdPreimage.envelopeTypeContractId(
    new xdr.HashIdPreimageContractId({
      networkId: hash(Buffer.from(Networks.TESTNET)),
      contractIdPreimage: xdr.ContractIdPreimage.contractIdPreimageFromAddress(
        new xdr.ContractIdPreimageFromAddress({
          address: Address.fromString(wallet).toScAddress(),
          salt: Buffer.from(salt, 'hex'),
        }),
      ),
    }),
  );
  return StrKey.encodeContract(hash(preimage.toXDR()));
}

async function paidTo(txHash: string, amount: number) {
  const ops = await horizon.operations().forTransaction(txHash).call();
  const payment = ops.records.find((op: any) => op.type === 'payment' && op.to === site.payTo);
  return payment && Math.round(Number(payment.amount) * 1e7) === amount;
}

const keys = Keypair.random();
const wallet = keys.publicKey();
await friendbot(wallet);
console.log(`wallet ${wallet}`);

// A G account.
const accounts = new gaudy.Engine('G');
accounts.setHunts([{ id: 1, prefix: 'GA', suffix: '' }]);
const g = huntFind(accounts);
const bought = await buyAccount({ gaudy, chain, engine: accounts, find: g, wallet, sign: signer(keys) });
check(bought.status === 'bought', `G ${g.address} bought for ${gaudy.formatXlm(g.price)} XLM`);
const account = await horizon.loadAccount(g.address);
check(account.signers.length === 2, 'the account has its master key and the wallet as signers');
check(account.signers.find((s) => s.key === g.address)?.weight === 0, 'master weight 0');
check(account.signers.find((s) => s.key === wallet)?.weight === 1, 'the wallet signs with weight 1');
const { low_threshold, med_threshold, high_threshold } = account.thresholds;
check([low_threshold, med_threshold, high_threshold].every((t) => t === 1), 'the thresholds are 1, which weight 0 never meets');
const gTx = await horizon.transactions().transaction(bought.hash!).call();
check(gTx.memo_type === 'hash' && Buffer.from(gTx.memo!, 'base64').equals(StrKey.decodeEd25519PublicKey(g.address)), 'the memo names the account');
check(await paidTo(bought.hash!, g.price), 'PAY_TO received the price');

// The same account again: on chain, so TAKEN before anything is signed.
const again = new gaudy.Engine('G');
const takenFind = { ...g, handle: 0 };
const taken = await buyAccount({ gaudy, chain, engine: again, find: takenFind, wallet, sign: signer(keys) });
check(taken.status === 'taken', 'an account already on chain shows TAKEN');

// A C address for the wallet as deployer.
const contracts = new gaudy.Engine('C', wallet);
contracts.setHunts([{ id: 1, prefix: 'CA', suffix: '' }]);
const escrows = memoryEscrows();
const c = huntFind(contracts);
const sold = await buyContract({ gaudy, chain, engine: contracts, find: c, wallet, deployer: wallet, sign: signer(keys), escrows });
check(sold.status === 'bought' && sold.salt, `C ${c.address} bought, salt ${sold.salt}`);
check(deploysAt(sold.salt!) === c.address, 'the salt deploys at the bought address (stellar-sdk)');
check(await paidTo(sold.hash!, c.price), 'PAY_TO received the price');
check((await escrows.all()).length === 1, 'the escrow stays until the buyer is done with the salt');
await escrows.delete(sold.hash!);

// A C sale whose tab closed right after sending: the send goes out, the page dies.
const d = huntFind(contracts);
const closing = {
  ...chain,
  send(envelope: Uint8Array) {
    rpc.call('sendTransaction', { transaction: Buffer.from(envelope).toString('base64') }).catch(() => {});
    throw Object.assign(new Error('the tab closed'), { name: 'closed' });
  },
};
const closed = await buyContract({ gaudy, chain: closing, engine: contracts, find: d, wallet, deployer: wallet, sign: signer(keys), escrows }).catch((e) => e);
const left = await escrows.all();
check(closed.name === 'closed' && left.length === 1, 'a tab closed mid-sale leaves its escrow');
// The second try may not sign: a signature would mean a second payment.
const retried = await buyContract({ gaudy, chain, engine: contracts, find: d, wallet, deployer: wallet, sign: () => Promise.reject(new Error('signed twice')), escrows });
check(retried.status === 'bought' && retried.hash === left[0].hash && retried.salt, 'a second try waits for the first payment and gets the salt');
check(await paidTo(retried.hash, d.price), 'PAY_TO received the price');
const [reopened] = await settlePending({ gaudy, chain, escrows });
check(reopened?.salt === retried.salt, 'the next visit opens the same salt from the record alone');
await escrows.delete(retried.hash);

// Found by their end.
accounts.setHunts([{ id: 1, prefix: '', suffix: 'QZ7' }]);
const gEnd = huntFind(accounts);
const boughtEnd = await buyAccount({ gaudy, chain, engine: accounts, find: gEnd, wallet, sign: signer(keys) });
check(boughtEnd.status === 'bought' && gEnd.address.endsWith('QZ7'), `G ${gEnd.address} bought by its end`);
const endAccount = await horizon.loadAccount(gEnd.address);
check(endAccount.signers.find((s) => s.key === gEnd.address)?.weight === 0, 'master weight 0');
check(endAccount.signers.find((s) => s.key === wallet)?.weight === 1, 'the wallet signs with weight 1');
check(await paidTo(boughtEnd.hash!, gEnd.price), 'PAY_TO received the price');
contracts.setHunts([{ id: 1, prefix: '', suffix: 'QZ7' }]);
const cEnd = huntFind(contracts);
const soldEnd = await buyContract({ gaudy, chain, engine: contracts, find: cEnd, wallet, deployer: wallet, sign: signer(keys), escrows });
check(soldEnd.status === 'bought' && cEnd.address.endsWith('QZ7'), `C ${cEnd.address} bought by its end`);
check(deploysAt(soldEnd.salt!) === cEnd.address, 'the salt deploys at the bought address (stellar-sdk)');
check(await paidTo(soldEnd.hash!, cEnd.price), 'PAY_TO received the price');
await escrows.delete(soldEnd.hash!);

// Purchases and a receipt.
const list = await purchases({ horizon: createHorizon(site.horizon), payTo: site.payTo, wallet });
check(list.length === 5 && [g, c, d, gEnd, cEnd].every((f) => list.some((p) => p.address === f.address)), 'purchases list the five sales');
const receipt = await receiptFor({ gaudy, rpc, sale: list.find((p) => p.address === g.address) });
check(receipt.eur && receipt.price + 0 === g.price, `receipt: ${gaudy.formatXlm(receipt.price)} XLM, €${(receipt.eur.price / 100).toFixed(2)} at ${receipt.eur.rate} (${receipt.eur.source})`);

console.log('smoke passed');
