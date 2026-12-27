// What the server reads from the chain, and the operator's calls.
//
// A call is simulated with only the operator's own authorization: whatever
// else it needs (a wallet's consent) comes in `auth`, so simulation can never
// record an authorization nobody gives (campaigns/dripped/PLAN.md, The server).

import {
  Account,
  Address,
  Asset,
  FeeBumpTransaction,
  Keypair,
  Operation,
  StrKey,
  TransactionBuilder,
  hash,
  rpc,
  scValToNative,
  xdr,
  type Transaction,
} from "@stellar/stellar-sdk";

import type { Net } from "./module";

/**
 * Each network's RPC endpoints, one client each per isolate (they hold no
 * request's state). Calls go to the one that last answered; one that fails
 * to answer at all hands the call to the next.
 */
const endpoints = new Map<string, { servers: rpc.Server[]; current: number }>();
function endpointsOf(net: Net) {
  let known = endpoints.get(net.network);
  if (!known) endpoints.set(net.network, (known = { servers: net.rpc.map((url) => new rpc.Server(url)), current: 0 }));
  return known;
}

/** `ask` of the network's current endpoint, then of each other in turn while they fail to answer. */
async function failover<T>(net: Net, ask: (server: rpc.Server) => Promise<T>): Promise<T> {
  const known = endpointsOf(net);
  const { servers } = known;
  const first = known.current;
  let last: unknown;
  for (let k = 0; k < servers.length; k++) {
    const at = (first + k) % servers.length;
    try {
      const answer = await ask(servers[at]!);
      known.current = at;
      return answer;
    } catch (error) {
      // A contract's or the network's answer is an answer: only silence moves
      // on, or a node's own error, which the SDK throws as the object it got.
      if (!(error instanceof Error)) {
        last = new Error(`the node failed: ${(error as { message?: string })?.message}`);
        continue;
      }
      if (error instanceof Refused || !isUnreachable(error)) throw error;
      last = error;
    }
  }
  throw last;
}

function isUnreachable(error: Error): boolean {
  return /fetch failed|network error|ECONN|ETIMEDOUT|timed? ?out|socket hang up|aborted|status code (5\d\d|429)/i.test(String(error));
}

/** The contract refused the call, with its error number, or 0 for an authorization: final. */
export class Refused extends Error {
  constructor(readonly code: number, message: string) {
    super(message);
    this.name = "refused";
  }
}

/** Throws `Refused` for a contract's error, a plain Error for anything else. */
function refusal(message: string): never {
  const code = message.match(/Error\(Contract, #(\d+)\)/)?.[1];
  if (code) throw new Refused(Number(code), message);
  // A signature that does not verify, expired or was used: it never will.
  if (/Error\(Auth, /.test(message)) throw new Refused(0, message);
  throw new Error(message);
}

const FEE = "1000000";

async function build(net: Net, source: string, op: xdr.Operation, sequence?: string): Promise<Transaction> {
  const account = sequence === undefined ? await failover(net, (s) => s.getAccount(source)) : new Account(source, sequence);
  return new TransactionBuilder(account, { fee: FEE, networkPassphrase: net.passphrase })
    .addOperation(op)
    .setTimeout(120)
    .build();
}

/** What `method` of `contract` answers, by simulation. */
export async function read(net: Net, contract: string, method: string, args: xdr.ScVal[] = []): Promise<unknown> {
  const tx = await build(net, net.payTo, Operation.invokeContractFunction({ contract, function: method, args }), "0");
  const sim = await failover(net, (s) => s.simulateTransaction(tx));
  if (rpc.Api.isSimulationError(sim)) refusal(sim.error);
  return sim.result ? scValToNative(sim.result.retval) : undefined;
}

/**
 * Calls `method` as `operator`, who signs as the transaction's source and
 * pays its fee; returns the call's value once it applied.
 */
export async function invoke(
  net: Net,
  operator: Keypair,
  contract: string,
  method: string,
  args: xdr.ScVal[],
  auth?: xdr.SorobanAuthorizationEntry[],
): Promise<unknown> {
  const source = operator.publicKey();
  const op = (entries: xdr.SorobanAuthorizationEntry[]) =>
    Operation.invokeContractFunction({ contract, function: method, args, auth: entries });
  if (!auth) {
    const draft = await build(net, source, op([]), "0");
    const recorded = await failover(net, (s) => s.simulateTransaction(draft));
    if (rpc.Api.isSimulationError(recorded)) refusal(recorded.error);
    auth = (recorded.result?.auth ?? []).filter(
      (entry) => entry.credentials.type === "sorobanCredentialsSourceAccount",
    );
  }
  let tx: Transaction;
  try {
    const unprepared = await build(net, source, op(auth!));
    tx = await failover(net, (s) => s.prepareTransaction(unprepared));
  } catch (error) {
    refusal(error instanceof Error ? error.message : String(error));
  }
  tx.sign(operator);
  const sent = await failover(net, (s) => s.sendTransaction(tx));
  if (sent.status === "ERROR") throw new Error(`the network refused ${sent.hash}`);
  for (let k = 0; k < 60; k++) {
    const got = await failover(net, (s) => s.getTransaction(sent.hash));
    if (got.status === rpc.Api.GetTransactionStatus.SUCCESS) {
      return got.returnValue ? scValToNative(got.returnValue) : undefined;
    }
    if (got.status === rpc.Api.GetTransactionStatus.FAILED) throw new Error(`${sent.hash} failed`);
    await new Promise((done) => setTimeout(done, 1000));
  }
  throw new Error(`no answer for ${sent.hash}`);
}

export async function latestLedger(net: Net): Promise<number> {
  return (await failover(net, (s) => s.getLatestLedger())).sequence;
}

/** An account's XLM, in stroops. */
export async function balance(net: Net, account: string): Promise<number> {
  const got = await failover(net, (s) => s.getAccountEntry(account));
  return Number(got.balance.toString());
}

/** Whether a `G` account or a `C` contract instance is on chain. */
export async function exists(net: Net, address: string): Promise<boolean> {
  const key = address.startsWith("G")
    ? xdr.LedgerKey.account(new xdr.LedgerKeyAccount({ accountId: Keypair.fromPublicKey(address).xdrAccountId() }))
    : xdr.LedgerKey.contractData(
        new xdr.LedgerKeyContractData({
          contract: Address.fromString(address).toScAddress(),
          key: xdr.ScVal.scvLedgerKeyContractInstance(),
          durability: xdr.ContractDataDurability.persistent,
        }),
      );
  return (await failover(net, (s) => s.getLedgerEntries(key))).entries.length > 0;
}

/** What a sale's transaction paid, as the chain holds it. */
export interface Payment {
  /** The wallet that signed and paid. */
  buyer: string;
  /** Its hash memo, which names the address it pays for: 64 hex digits. */
  memo: string;
  /** Stroops paid to PAY_TO, in XLM. */
  paid: number;
  /** When its ledger closed, Unix seconds. */
  time: number;
}

/** How long a node may lag behind the one that saw a sale land, and how often to ask meanwhile. */
const LAG_MS = 12_000;
const LAG_POLL_MS = 2_000;

/**
 * The sale `txHash` if it landed: its source, its memo and what it paid
 * PAY_TO. `null` while the chain has no answer, or for a
 * transaction that failed or is no sale. A fee bump is looked through.
 */
export async function payment(net: Net, txHash: string): Promise<Payment | null> {
  let got = await failover(net, (s) => s.getTransaction(txHash));
  for (let waited = 0; got.status === rpc.Api.GetTransactionStatus.NOT_FOUND && waited < LAG_MS; waited += LAG_POLL_MS) {
    await new Promise((done) => setTimeout(done, LAG_POLL_MS));
    got = await failover(net, (s) => s.getTransaction(txHash));
  }
  return paidBy(net, txHash, got);
}

/** What the sale `txHash` paid, from a node's answer, or from Horizon when the node has none. */
async function paidBy(net: Net, txHash: string, got: rpc.Api.GetTransactionResponse): Promise<Payment | null> {
  if (got.status === rpc.Api.GetTransactionStatus.NOT_FOUND) return older(net, txHash);
  if (got.status !== rpc.Api.GetTransactionStatus.SUCCESS) return null;
  return sale(net, TransactionBuilder.fromXDR(got.envelopeXdr, net.passphrase), Number(got.createdAt));
}

/** A signed payment for an address: its transaction, the stroops due and its time limit, Unix seconds. */
export type Hold = { hash: string; address: string; due: number; until: number };

/**
 * Whether a payment is in. `false` once it never will be: it failed, it buys
 * something else, or a ledger closed after its time limit without it. `null`
 * while it may still land.
 */
export async function landed(net: Net, { hash, address, due, until }: Hold): Promise<boolean | null> {
  const got = await failover(net, (s) => s.getTransaction(hash));
  if (got.status === rpc.Api.GetTransactionStatus.NOT_FOUND && got.latestLedgerCloseTime <= until) return null;
  const paid = await paidBy(net, hash, got);
  return paid !== null && paid.memo === raw(address) && paid.paid >= due;
}

/**
 * A sale older than RPC keeps (days), from Horizon, which keeps every
 * transaction: a page that sends its payment late still gets its token.
 */
async function older(net: Net, txHash: string): Promise<Payment | null> {
  const response = await fetch(`${net.horizon}/transactions/${txHash}`, { signal: AbortSignal.timeout(15_000) });
  if (response.status === 404) return null;
  if (!response.ok) throw new Error(`Horizon answered ${response.status} for ${txHash}`);
  const tx = (await response.json()) as { successful: boolean; envelope_xdr: string; created_at: string };
  if (!tx.successful) return null;
  return sale(net, TransactionBuilder.fromXDR(tx.envelope_xdr, net.passphrase), Date.parse(tx.created_at) / 1000);
}

function sale(net: Net, envelope: Transaction | FeeBumpTransaction, time: number): Payment | null {
  let tx = envelope;
  if (tx instanceof FeeBumpTransaction) tx = tx.innerTransaction;
  if (tx.memo.type !== "hash" || !(tx.memo.value instanceof Uint8Array)) return null;
  let paid = 0;
  for (const op of tx.operations) {
    if (op.type !== "payment" || (op.source ?? tx.source) !== tx.source) continue;
    if (op.destination === net.payTo && op.asset.equals(Asset.native())) {
      paid += Math.round(Number(op.amount) * 1e7);
    }
  }
  return { buyer: tx.source, memo: Buffer.from(tx.memo.value).toString("hex"), paid, time };
}

/** The 32 bytes an address stands for, as a sale's memo holds them: hex. */
export function raw(address: string): string {
  const bytes = address.startsWith("G") ? StrKey.decodeEd25519PublicKey(address) : StrKey.decodeContract(address);
  return Buffer.from(bytes).toString("hex");
}

/** The contract the campaign's NFT contract deploys with `salt`. */
export function deploysAt(net: Net, salt: Uint8Array): string {
  const preimage = xdr.HashIdPreimage.envelopeTypeContractId(
    new xdr.HashIdPreimageContractId({
      networkId: hash(Buffer.from(net.passphrase)),
      contractIdPreimage: xdr.ContractIdPreimage.contractIdPreimageFromAddress(
        new xdr.ContractIdPreimageFromAddress({
          address: Address.fromString(net.nft).toScAddress(),
          salt: Buffer.from(salt),
        }),
      ),
    }),
  );
  return StrKey.encodeContract(hash(preimage.toXDR()));
}
