// What a sale does with every answer the chain can give, on a scripted RPC:
// when it reports a sale, and when it keeps or deletes a C escrow. The rule
// under test: money that may have moved is never reported as "nothing moved",
// and an escrow goes only on a definitive answer, or once its salt is shown.
//
//   cd web && bun test src

import { expect, test } from 'bun:test';

import { offline } from '../net/rpc.js';
import { createStellar } from '../net/stellar.js';
import { buyAccount } from './account.js';
import { buyContract, settlePending } from './contract.js';
import { memoryEscrows } from './escrows.js';

const T0 = 1_700_000_000;
const HASH = 'ab'.repeat(32);
const ADDRESS = 'CVANITY';
const SALT = new Uint8Array(32).fill(7);
const B64 = { ok: 'AQ==', failed: 'AA==', taken: 'AAE=' };
/** The envelope the wallet signed, and the one the chain reports: the same inside a fee bump. */
const SIGNED = [3];
const BUMPED = 'RQ==';

const sent = (status, errorResultXdr) => ({ status, hash: HASH, errorResultXdr, latestLedger: 100 });
/** A send that fails on one endpoint, which may have sent it, and gets `answer` from the next. */
const failover = (answer) => ({ failover: true, answer });
const found = (status = 'SUCCESS') => ({ status, envelopeXdr: BUMPED, resultXdr: status === 'SUCCESS' ? B64.ok : B64.failed, createdAt: String(T0 + 5) });
/** NOT_FOUND from a node whose latest ledger closed at `latest` and whose history starts at `oldest`. */
const missing = (latest, oldest = T0 - 86_400) => ({
  status: 'NOT_FOUND',
  latestLedger: 100 + Math.floor((latest - T0) / 5),
  latestLedgerCloseTime: String(latest),
  oldestLedgerCloseTime: String(oldest),
});
/** The ledger of the send: nothing is settled yet. */
const same = missing(T0);
const before = missing(T0 + 10);
const after = missing(T0 + 400);

/** The module, reduced to what the flows ask of it. A byte 1 is a success. */
const gaudy = {
  outcome(bytes) {
    if (!bytes.length) throw Object.assign(new Error('unreadable'), { name: 'xdr' });
    return bytes[1] === 1 ? 'taken' : 'failed';
  },
  checkSigned() {},
  finalizeAccount: (tx) => tx,
  releaseContract(escrow, envelope) {
    if (escrow[0] !== 1) throw Object.assign(new Error('the escrow does not open'), { name: 'escrow' });
    if (envelope[0] !== SIGNED[0]) throw Object.assign(new Error('not the transaction offered'), { name: 'badsig' });
    return SALT;
  },
};

/** A chain on `script`: per RPC method, the answers in order (the last repeats), a function's from the calls so far; an Error is thrown. */
function world(script, { horizon = null } = {}) {
  let t = T0 * 1000;
  const calls = {};
  const rpc = {
    async call(method, _params, onFailover) {
      const list = script[method] ?? [];
      const k = (calls[method] = (calls[method] ?? 0) + 1) - 1;
      let answer = list[Math.min(k, list.length - 1)];
      if (typeof answer === 'function') answer = answer(calls);
      if (answer.failover) {
        onFailover();
        answer = answer.answer;
      }
      if (answer instanceof Error) throw answer;
      return answer;
    },
  };
  const now = () => t;
  const sleep = async (ms) => {
    t += ms;
  };
  const stellar = createStellar({ gaudy, rpc, horizon: { transaction: async () => horizon }, now, sleep });
  const chain = { ...stellar, baseReserve: async () => 5_000_000, account: async () => ({ seq: 41n, spendable: () => 1_000_000_000n }), exists: async () => false };
  return { chain, calls, now };
}

function engine(escrowByte = 1) {
  const offer = { tx: new Uint8Array([2]), hash: HASH, unsigned: new Uint8Array(SIGNED), price: 50_000_000, maxTime: T0 + 300 };
  return {
    forgotten: 0,
    sellContract: () => ({ ...offer, escrow: new Uint8Array([escrowByte]) }),
    sellAccount: () => ({ ...offer, vanity: 'GVANITY', vanitySignature: new Uint8Array(64), funding: 25_000_000 }),
    forget() {
      this.forgotten++;
    },
  };
}

async function buyC({ script, escrows = memoryEscrows(), escrowByte, horizon }) {
  const { chain, calls, now } = world(script, { horizon });
  let signs = 0;
  const sign = async (unsigned) => (signs++, unsigned);
  const find = { handle: 1, address: ADDRESS, price: 50_000_000 };
  const args = { gaudy, chain, engine: engine(escrowByte), find, wallet: 'GBUYER', deployer: 'GBUYER', sign, escrows, now };
  const result = await buyContract(args).catch((error) => ({ thrown: error.name }));
  const [record] = await escrows.all();
  return { result, record, signs, sends: calls.sendTransaction ?? 0 };
}

const rows = [
  { name: 'it lands', script: { sendTransaction: [sent('PENDING')], getTransaction: [before, found()] }, status: 'bought', escrow: 'landed' },
  { name: 'the send fails, but it landed', script: { sendTransaction: [offline()], getTransaction: [found()] }, status: 'bought', escrow: 'landed' },
  { name: 'the network is down for the send, and gets it once it is back', script: { sendTransaction: [offline(), offline(), sent('PENDING')], getTransaction: [offline(), (calls) => (calls.sendTransaction > 2 ? found() : before)] }, status: 'bought', escrow: 'landed' },
  { name: 'refused, but the wallet sent it too', script: { sendTransaction: [sent('ERROR', B64.failed)], getTransaction: [same, found()] }, status: 'bought', escrow: 'landed' },
  { name: 'refused, and a later ledger does not have it', script: { sendTransaction: [sent('ERROR', B64.failed)], getTransaction: [same, before] }, status: 'failed', escrow: 'gone' },
  { name: 'refused without a reason', script: { sendTransaction: [sent('ERROR')], getTransaction: [before] }, status: 'failed', escrow: 'gone' },
  { name: 'refused too late', script: { sendTransaction: [sent('ERROR', B64.failed)], getTransaction: [after] }, status: 'expired', escrow: 'gone' },
  { name: 'refused after a failover, and another endpoint sent it', script: { sendTransaction: [failover(sent('ERROR', B64.failed))], getTransaction: [before, before, found()] }, status: 'bought', escrow: 'landed' },
  { name: 'a busy node, then accepted', script: { sendTransaction: [sent('TRY_AGAIN_LATER'), sent('PENDING')], getTransaction: [found()] }, status: 'bought', escrow: 'landed' },
  { name: 'RPC down mid-wait', script: { sendTransaction: [sent('PENDING')], getTransaction: [before, offline(), offline(), found()] }, status: 'bought', escrow: 'landed' },
  { name: 'failed on chain', script: { sendTransaction: [sent('PENDING')], getTransaction: [found('FAILED')] }, status: 'failed', escrow: 'gone' },
  { name: 'past its max time, nowhere', script: { sendTransaction: [sent('PENDING')], getTransaction: [before, after] }, status: 'expired', escrow: 'gone' },
  { name: 'past its max time, older than the node, unknown to Horizon', script: { sendTransaction: [sent('PENDING')], getTransaction: [missing(T0 + 400, T0 + 100)] }, status: 'expired', escrow: 'gone' },
  { name: 'a broken answer, then a good one', script: { sendTransaction: [sent('PENDING')], getTransaction: [{ status: 'SUCCESS' }, found()] }, status: 'bought', escrow: 'landed' },
  { name: 'no answer at all', script: { sendTransaction: [offline()], getTransaction: [offline()] }, thrown: 'unknown', escrow: 'pending' },
  { name: 'a close time missing', script: { sendTransaction: [sent('PENDING')], getTransaction: [{ status: 'NOT_FOUND' }] }, thrown: 'unknown', escrow: 'pending' },
  { name: 'the escrow does not open', escrowByte: 0, script: { sendTransaction: [sent('PENDING')], getTransaction: [found()] }, thrown: 'sealed', escrow: 'pending' },
];

for (const row of rows) {
  test(`C: ${row.name}`, async () => {
    const { result, record } = await buyC(row);
    if (row.thrown) expect(result.thrown).toBe(row.thrown);
    else expect(result.status).toBe(row.status);
    if (row.status === 'bought') expect(result.salt).toBe('07'.repeat(32));
    const kept = { gone: undefined, pending: false, landed: true }[row.escrow];
    expect(record === undefined ? undefined : !!record.landed).toBe(kept);
  });
}

test('C: a second try waits for the first payment, and pays nothing', async () => {
  const escrows = memoryEscrows();
  await escrows.put({ hash: HASH, escrow: new Uint8Array([1]), signed: new Uint8Array(SIGNED), from: T0, until: T0 + 300, address: ADDRESS, price: 50_000_000, wallet: 'GBUYER', deployer: 'GBUYER' });
  const { result, signs, sends } = await buyC({ escrows, script: { getTransaction: [before, found()] } });
  expect([result.status, result.hash, signs, sends]).toEqual(['bought', HASH, 0, 0]);
});

test('C: the next visit opens landed salts without the network, and keeps the unanswered', async () => {
  const escrows = memoryEscrows();
  const base = { escrow: new Uint8Array([1]), from: T0, until: T0 + 300, price: 50_000_000, wallet: 'GBUYER', deployer: 'GBUYER' };
  await escrows.put({ ...base, hash: 'landed', address: 'C1', landed: { envelope: new Uint8Array(SIGNED), result: new Uint8Array([1]), time: T0 + 5 } });
  await escrows.put({ ...base, hash: 'unanswered', address: 'C2' });
  const { chain, calls } = world({ getTransaction: [offline()] });
  const salts = await settlePending({ gaudy, chain, escrows });
  expect(salts.map((s) => s.hash)).toEqual(['landed']);
  expect(calls.getTransaction).toBe(1);
  expect((await escrows.all()).map((r) => r.hash).sort()).toEqual(['landed', 'unanswered']);
});

test('C: a sale older than RPC history is read from Horizon', async () => {
  const escrows = memoryEscrows();
  await escrows.put({ hash: HASH, escrow: new Uint8Array([1]), signed: new Uint8Array(SIGNED), from: T0, until: T0 + 300, address: ADDRESS, price: 50_000_000, wallet: 'GBUYER', deployer: 'GBUYER' });
  const horizon = { successful: true, envelope: 'RQ==', result: B64.ok, time: T0 + 5 };
  const { chain } = world({ getTransaction: [missing(T0 + 900_000, T0 + 800_000)] }, { horizon });
  const [sale] = await settlePending({ gaudy, chain, escrows });
  expect([sale.status, sale.time]).toEqual(['bought', T0 + 5]);
});

const gRows = [
  { name: 'the send fails, but it landed', script: { sendTransaction: [offline()], getTransaction: [found()] }, status: 'bought' },
  { name: 'refused as taken, nowhere', script: { sendTransaction: [sent('ERROR', B64.taken)], getTransaction: [before] }, status: 'taken' },
  { name: 'no answer at all', script: { sendTransaction: [offline()], getTransaction: [offline()] }, thrown: 'unknown' },
];

for (const row of gRows) {
  test(`G: ${row.name}`, async () => {
    const { chain, now } = world(row.script);
    const find = { handle: 1, address: 'GVANITY', price: 50_000_000 };
    const result = await buyAccount({ gaudy, chain, engine: engine(), find, wallet: 'GBUYER', sign: async (u) => u, now }).catch((error) => ({ thrown: error.name }));
    if (row.thrown) expect(result.thrown).toBe(row.thrown);
    else expect(result.status).toBe(row.status);
    if (row.status === 'bought') expect(result.time).toBe(T0 + 5);
  });
}
