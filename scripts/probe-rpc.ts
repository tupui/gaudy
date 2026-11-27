// Every RPC, Horizon and Kraken endpoint the page calls, before a deploy: `make probe`.
// `bun scripts/probe-rpc.ts [testnet|mainnet]` (default both). Read-only: the one
// sendTransaction is a deliberately invalid envelope. Exits 1 if any check fails.

import config from "../config/gaudy.toml";
import { Account, Asset, Contract, Keypair, TransactionBuilder, scValToNative, xdr } from "@stellar/stellar-sdk";

const ORIGIN = "https://example.com"; // not our domain: CORS must be open to any origin
const TIMEOUT_MS = 10_000;
const MAX_PRICE_AGE_S = 3600;

type Net = { passphrase: string; pay_to: string; rpc: string[]; horizon: string; oracle_xlm: string; oracle_fx: string };
type Check = [name: string, run: () => Promise<string | void>];
const networks = config.network as Record<string, Net>;

const get = (url: string, init: RequestInit = {}) =>
  fetch(url, { ...init, headers: { origin: ORIGIN, ...init.headers }, signal: AbortSignal.timeout(TIMEOUT_MS) });

function needCors(res: Response) {
  const acao = res.headers.get("access-control-allow-origin");
  if (acao !== "*" && acao !== ORIGIN) throw new Error(`access-control-allow-origin is ${acao ?? "missing"}`);
}
async function json(res: Response) {
  if (res.status >= 500) throw new Error(`HTTP ${res.status}`);
  needCors(res);
  return res.json();
}
async function call(url: string, method: string, params: unknown = {}) {
  const res = await get(url, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }),
  });
  return json(res);
}
async function result(url: string, method: string, params?: unknown) {
  const body = await call(url, method, params);
  if (body.error) throw new Error(`${method}: ${JSON.stringify(body.error).slice(0, 120)}`);
  return body.result;
}
const must = (cond: unknown, msg: string) => {
  if (!cond) throw new Error(msg);
};
const has = (list: string | null, want: string) => !!list && (list.includes("*") || list.toLowerCase().includes(want));

async function cors(url: string) {
  const res = await get(url, {
    method: "OPTIONS",
    headers: { "access-control-request-method": "POST", "access-control-request-headers": "content-type" },
  });
  must(res.status < 300, `preflight HTTP ${res.status}`);
  needCors(res);
  must(has(res.headers.get("access-control-allow-methods"), "post"), "preflight does not allow POST");
  must(has(res.headers.get("access-control-allow-headers"), "content-type"), "preflight does not allow content-type");
  return "preflight ok";
}
async function health(url: string) {
  const h = await result(url, "getHealth");
  must(h.status === "healthy", `status ${h.status}`);
  const window = h.ledgerRetentionWindow ? `, retention ${h.ledgerRetentionWindow} ledgers` : "";
  return `ledger ${h.latestLedger}${window}`;
}
async function ledgerEntries(url: string, payTo: string) {
  const key = xdr.LedgerKey.account(new xdr.LedgerKeyAccount({ accountId: Keypair.fromPublicKey(payTo).xdrPublicKey() }));
  const r = await result(url, "getLedgerEntries", { keys: [key.toXDR("base64")] });
  must(r.entries?.length === 1, "pay_to account not found");
  return payTo.slice(0, 6) + "…";
}
async function price(url: string, net: Net, contract: string, symbol: string) {
  const source = net.pay_to;
  const asset = xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("Other"), xdr.ScVal.scvSymbol(symbol)]);
  const tx = new TransactionBuilder(new Account(source, "0"), { fee: "100", networkPassphrase: net.passphrase })
    .addOperation(new Contract(contract).call("lastprice", asset))
    .setTimeout(30)
    .build();
  const r = await result(url, "simulateTransaction", { transaction: tx.toXDR() });
  must(!r.error, `simulation: ${String(r.error).slice(0, 120)}`);
  const v = scValToNative(xdr.ScVal.fromXDR(r.results[0].xdr, "base64"));
  must(v?.price !== undefined, `no price for ${symbol}`);
  let ts = Number(v.timestamp);
  if (ts > 1e12) ts /= 1000; // some Reflector versions report milliseconds
  const age = Math.round(Date.now() / 1000 - ts);
  must(age < MAX_PRICE_AGE_S, `${symbol} price is ${age}s old`);
  return `${symbol} ${v.price} (${age}s old)`;
}
async function nativeTransfers(url: string, net: Net) {
  const { sequence } = await result(url, "getLatestLedger");
  const transfer = xdr.ScVal.scvSymbol("transfer").toXDR("base64");
  const r = await result(url, "getEvents", {
    startLedger: sequence - 1000,
    filters: [{ type: "contract", contractIds: [Asset.native().contractId(net.passphrase)], topics: [[transfer, "**"]] }],
    pagination: { limit: 1 },
  });
  must(r.events?.length > 0, "no native transfer events in the last 1000 ledgers");
  return `ledger ${r.events[0].ledger}`;
}
async function notFound(url: string) {
  const hash = Buffer.from(crypto.getRandomValues(new Uint8Array(32))).toString("hex");
  const r = await result(url, "getTransaction", { hash });
  must(r.status === "NOT_FOUND", `status ${r.status}`);
  // A pending sale is settled as expired only from these two close times.
  const latest = Number(r.latestLedgerCloseTime);
  const oldest = Number(r.oldestLedgerCloseTime);
  must(latest > 0 && oldest > 0 && oldest < latest, "no ledger close times");
  return `history ${((latest - oldest) / 3600).toFixed(1)} h`;
}
async function invalidSend(url: string) {
  const body = await call(url, "sendTransaction", { transaction: "AAAAAA==" });
  if (body.error) {
    must(body.error.code !== -32029, "rate limited");
    return `rpc error ${body.error.code}`;
  }
  must(body.result?.status === "ERROR", `status ${body.result?.status}`);
  return "status ERROR";
}
async function horizon(net: Net) {
  const account = net.pay_to;
  const res = await get(`${net.horizon}/accounts/${account}/payments?join=transactions&limit=1&order=desc`);
  const body = await json(res);
  must(res.ok && Array.isArray(body._embedded?.records), `HTTP ${res.status}`);
  return `${body._embedded.records.length} payment${net.pay_to ? "" : " (SDF account, no pay_to)"}`;
}
async function kraken() {
  const since = (BigInt(Date.now() - 86_400_000) * 1_000_000n).toString();
  const body = await json(await get(`https://api.kraken.com/0/public/Trades?pair=XLMEUR&since=${since}&count=1`));
  must(!body.error?.length, `kraken: ${body.error}`);
  const key = Object.keys(body.result).find((k) => k !== "last");
  must(key && body.result[key].length > 0, "no trade in the last day");
  return `${key} ${body.result[key][0][0]}`;
}

function rpcChecks(url: string, net: Net): Check[] {
  return [
    ["cors", () => cors(url)],
    ["getHealth", () => health(url)],
    ["getNetwork", async () => {
      const r = await result(url, "getNetwork");
      must(r.passphrase === net.passphrase, `passphrase is "${r.passphrase}"`);
    }],
    ["getLatestLedger", async () => {
      const r = await result(url, "getLatestLedger");
      must(r.headerXdr, "no headerXdr");
      return `sequence ${r.sequence}`;
    }],
    ["getLedgerEntries", async () => (net.pay_to ? ledgerEntries(url, net.pay_to) : "skipped, pay_to is empty")],
    ["lastprice XLM", () => price(url, net, net.oracle_xlm, "XLM")],
    ["lastprice EUR", () => price(url, net, net.oracle_fx, "EUR")],
    ["getEvents transfer", () => nativeTransfers(url, net)],
    ["getTransaction", () => notFound(url)],
    ["sendTransaction invalid", () => invalidSend(url)],
  ];
}

let failed = 0;
// Sequential: public endpoints rate-limit a burst, and the page makes these calls one by one.
async function run(target: string, checks: Check[]) {
  const lines: string[] = [];
  for (const [name, fn] of checks) {
    lines.push(await (async () => {
      try {
        const note = await fn();
        return `  ✓ ${name}${note ? `  ${note}` : ""}`;
      } catch (e) {
        failed++;
        const err = e as Error;
        return `  ✗ ${name}  ${err.name === "TimeoutError" ? `timeout after ${TIMEOUT_MS / 1000}s` : err.message}`;
      }
    })());
  }
  console.log(`${target}\n${lines.join("\n")}`);
}

const arg = process.argv[2];
const wanted = arg ? [arg] : Object.keys(networks);
for (const name of wanted) {
  const net = networks[name];
  if (!net) throw new Error(`unknown network "${name}", use testnet or mainnet`);
  console.log(`== ${name}`);
  for (const url of net.rpc) await run(url, rpcChecks(url, net));
  await run(net.horizon, [["payments", () => horizon(net)]]);
}
console.log("== kraken");
await run("https://api.kraken.com", [["trades", kraken]]);
process.exit(failed ? 1 : 0);
