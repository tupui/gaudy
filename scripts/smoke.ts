// End to end on testnet with throwaway plaintext keys: `make smoke`.
//
// Needs the stellar CLI for the C check, and friendbot. Writes a testnet .env at the repo root if none exists.
// Set SMOKE_WASM=/path/to/contract.wasm to also deploy the bought C address with its salt.

import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { Keypair, Networks, StrKey, Transaction, TransactionBuilder, Operation, Asset, rpc, xdr } from "@stellar/stellar-sdk";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const PASSPHRASE = Networks.TESTNET;
const RPC_URL = "https://soroban-testnet.stellar.org";
const FRIENDBOT = "https://friendbot.stellar.org";
const PORT = 8787;
const BASE = `http://127.0.0.1:${PORT}`;
const server = new rpc.Server(RPC_URL);
const XLM = 10_000_000n;

let failures = 0;
function check(name: string, ok: boolean, detail = "") {
  console.log(`${ok ? "PASS" : "FAIL"}  ${name}${detail ? `  (${detail})` : ""}`);
  if (!ok) failures++;
}
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const xlm = (stroops: bigint) => {
  const s = stroops.toString().padStart(8, "0");
  return `${s.slice(0, -7)}.${s.slice(-7)}`.replace(/\.?0+$/, "");
};

async function friendbot(address: string) {
  for (let i = 0; i < 5; i++) {
    const r = await fetch(`${FRIENDBOT}/?addr=${address}`);
    if (r.ok) return;
    await sleep(2000);
  }
  throw new Error(`friendbot would not fund ${address}`);
}

type Acct = { balance: bigint; signers: { key: string; weight: number }[]; thresholds: number[] };
async function account(address: string): Promise<Acct | null> {
  const key = xdr.LedgerKey.account(new xdr.LedgerKeyAccount({ accountId: Keypair.fromPublicKey(address).xdrAccountId() }));
  const res = await fetch(RPC_URL, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "getLedgerEntries", params: { keys: [key.toXDR("base64")], xdrFormat: "json" } }),
  });
  const entry = ((await res.json()) as any).result?.entries?.[0];
  if (!entry) return null;
  const a = entry.dataJson.account;
  return {
    balance: BigInt(a.balance),
    signers: a.signers.map((s: any) => ({ key: s.key, weight: s.weight })),
    thresholds: [...Buffer.from(a.thresholds, "hex")],
  };
}

/** The hash memo of a confirmed transaction, as hex, or null. */
async function memoHex(hash: string): Promise<string | null> {
  const res = await fetch(RPC_URL, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "getTransaction", params: { hash } }),
  });
  const { result } = (await res.json()) as any;
  if (result?.status !== "SUCCESS") return null;
  const memo = new Transaction(result.envelopeXdr, PASSPHRASE).memo;
  return memo.type === "hash" && memo.value ? Buffer.from(memo.value as Buffer).toString("hex") : null;
}

async function waitForTx(hash: string) {
  for (let i = 0; i < 40; i++) {
    const r = await server.getTransaction(hash);
    if (r.status === "SUCCESS") return;
    if (r.status === "FAILED") throw new Error(`tx ${hash} failed`);
    await sleep(1000);
  }
  throw new Error(`tx ${hash} not confirmed`);
}

// ---- the server's SSE feed, read by hand (no cookie jar in fetch) ----

type Ev = { event: string; data: any };
class Feed {
  events: Ev[] = [];
  sid = "";
  private abort = new AbortController();
  private waiters: (() => void)[] = [];
  static async open(path: string, cookie?: string): Promise<Feed> {
    const feed = new Feed();
    const res = await fetch(BASE + path, { headers: cookie ? { cookie } : {}, signal: feed.abort.signal });
    if (!res.ok) throw new Error(`${path}: HTTP ${res.status} ${await res.text()}`);
    feed.sid = /sid=([0-9a-f]{32})/.exec(res.headers.get("set-cookie") ?? "")?.[1] ?? cookie?.replace("sid=", "") ?? "";
    void feed.pump(res.body!);
    return feed;
  }
  private async pump(body: ReadableStream<Uint8Array>) {
    const reader = body.pipeThrough(new TextDecoderStream()).getReader();
    let buf = "";
    try {
      for (;;) {
        const { value, done } = await reader.read();
        if (done) break;
        buf += value;
        let i;
        while ((i = buf.indexOf("\n\n")) >= 0) {
          const block = buf.slice(0, i);
          buf = buf.slice(i + 2);
          const event = /^event: ?(.*)$/m.exec(block)?.[1];
          const data = /^data: ?(.*)$/m.exec(block)?.[1];
          if (event && data) {
            try {
              this.events.push({ event, data: JSON.parse(data) });
            } catch {}
            this.waiters.splice(0).forEach((w) => w());
          }
        }
      }
    } catch {}
  }
  async waitFor(pred: (e: Ev) => boolean, ms: number, from = 0): Promise<Ev> {
    const end = Date.now() + ms;
    for (;;) {
      const found = this.events.slice(from).find(pred);
      if (found) return found;
      const left = end - Date.now();
      if (left <= 0) throw new Error("timed out waiting for a feed event");
      await new Promise<void>((r) => {
        this.waiters.push(r);
        setTimeout(r, Math.min(left, 1000));
      });
    }
  }
  close() {
    this.abort.abort();
  }
}

async function post(path: string, body: unknown, sid: string) {
  const r = await fetch(BASE + path, {
    method: "POST",
    headers: { "content-type": "application/json", cookie: `sid=${sid}` },
    body: JSON.stringify(body),
  });
  return { status: r.status, body: (await r.json().catch(() => ({}))) as any };
}

const LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
const letter = () => LETTERS[Math.floor(Math.random() * 32)];

/** Hunts `kind` with a 12-bit pattern and waits for its hit on the given feed. */
async function hunt(feed: Feed, kind: "G" | "C"): Promise<string> {
  const prefix = `${kind}A${letter()}${letter()}`;
  const from = feed.events.length;
  for (let i = 0; i < 60; i++) {
    const r = await post("/hunt", { kind, prefix }, feed.sid);
    if (r.status === 200) {
      const ev = await feed.waitFor((e) => e.event === "hunt" && e.data.address.startsWith(prefix), 180_000, from);
      check(`hunt ${prefix} found`, ev.data.kind === kind, `${ev.data.address} score=${ev.data.score} price=${ev.data.price}`);
      return ev.data.address;
    }
    if (r.status !== 503) throw new Error(`hunt refused: ${r.status} ${JSON.stringify(r.body)}`);
    await sleep(1000);
  }
  throw new Error("the grinder never reported a rate");
}

function sign(xdrText: string, kp: Keypair, mutate?: (env: xdr.TransactionEnvelope) => void): string {
  const env = xdr.TransactionEnvelope.fromXDR(xdrText, "base64");
  mutate?.(env);
  const tx = new Transaction(env, PASSPHRASE);
  tx.sign(kp);
  return tx.toXDR();
}

function stellarCli(args: string[]) {
  return spawnSync("stellar", args, { encoding: "utf8" });
}

// ---- setup ----

function readEnv(path: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const line of readFileSync(path, "utf8").split("\n")) {
    const m = /^([A-Z_]+)=([^#\s]*)/.exec(line.trim());
    if (m) out[m[1]] = m[2];
  }
  return out;
}

async function main() {
  const envPath = join(root, ".env");
  const env = existsSync(envPath) ? readEnv(envPath) : {};
  if (env.NETWORK && env.NETWORK !== "testnet") throw new Error(".env is not a testnet env; refusing to run the smoke test");
  let payee = env.PAY_TO;
  if (payee) {
    console.log("payments go to PAY_TO from .env:", payee);
  } else {
    // A throwaway testnet account receives the payments; only its address is kept.
    payee = Keypair.random().publicKey();
    writeFileSync(envPath, `NETWORK=testnet\nPAY_TO=${payee}\n`);
    console.log("wrote a testnet .env with a throwaway PAY_TO:", payee);
  }
  if (!(await account(payee))) await friendbot(payee);
  const wallet = Keypair.random();
  await friendbot(wallet.publicKey());
  console.log("wallet:", wallet.publicKey());

  console.log("building the server (release)...");
  const build = spawnSync("cargo", ["build", "--release", "-p", "vanity-server"], { cwd: root, stdio: "inherit" });
  if (build.status !== 0) throw new Error("cargo build failed");
  const targetDir = resolve(root, process.env.CARGO_TARGET_DIR ?? "target");
  const work = mkdtempSync(join(tmpdir(), "vanity-smoke-"));
  const incidents = join(work, "incidents.jsonl");
  const proc = spawn(join(targetDir, "release", "vanity"), ["serve"], {
    cwd: root,
    stdio: ["ignore", "inherit", "inherit"],
    env: {
      ...process.env,
      PORT: String(PORT),
      DB_PATH: join(work, "orders.sqlite"),
      INCIDENTS_PATH: incidents,
      FEE_PER_OP: "10000",
    },
  });
  try {
    for (let i = 0; ; i++) {
      try {
        if ((await fetch(`${BASE}/config`)).ok) break;
      } catch {}
      if (i > 60) throw new Error("the server did not come up");
      await sleep(500);
    }
    const config = (await (await fetch(`${BASE}/config`)).json()) as any;
    check("GET /config", config.network === "testnet" && config.network_passphrase === PASSPHRASE, JSON.stringify(config));
    await run(payee, wallet, incidents);
  } finally {
    proc.kill("SIGINT");
    await sleep(300);
    rmSync(work, { recursive: true, force: true });
  }
}

async function run(payee: string, wallet: Keypair, incidents: string) {
  const feed = await Feed.open("/feed");
  check("feed sets an sid cookie", feed.sid.length === 32);
  const sid = feed.sid;
  const w = wallet.publicKey();

  // ---- G sale ----
  const payeeBefore = (await account(payee))!.balance;
  const walletBefore = (await account(w))!.balance;
  const address = await hunt(feed, "G");
  const grab = await post(`/grab/${address}`, { wallet: w }, sid);
  check("grab G", grab.status === 200 && !!grab.body.order, JSON.stringify({ ...grab.body, xdr: "..." }));
  const done = await post(`/orders/${grab.body.order}`, { signed_xdr: sign(grab.body.xdr, wallet) }, sid);
  check("order G delivered", done.status === 200 && done.body.address === address, `${done.status} ${done.body.tx_hash ?? JSON.stringify(done.body)}`);
  await waitForTx(done.body.tx_hash);

  check("the order carries EUR and VAT", /^\d+\.\d{2}$/.test(done.body.price_eur ?? "") && /^0\.\d{7}$/.test(done.body.eur_per_xlm ?? "") && done.body.rate_source === "Reflector" && done.body.vat_rate === "20" && !!done.body.vat_xlm, `${done.body.price_eur} EUR at ${done.body.eur_per_xlm}, VAT ${done.body.vat_xlm} XLM / ${done.body.vat_eur} EUR`);
  const vanity = (await account(address))!;
  const gmemo = await memoHex(done.body.tx_hash);
  check("the memo names the account bought", gmemo === Buffer.from(StrKey.decodeEd25519PublicKey(address)).toString("hex") && done.body.memo === gmemo, `memo ${gmemo}`);
  const price = BigInt(Math.round(Number(grab.body.price) * 1e7));
  const funding = BigInt(Math.round(Number(grab.body.funding) * 1e7));
  const payeeAfter = (await account(payee))!.balance;
  const walletAfter = (await account(w))!.balance;
  check("master weight is 0", vanity.thresholds[0] === 0, `thresholds ${vanity.thresholds}`);
  check("the wallet is the only signer", vanity.signers.length === 1 && vanity.signers[0].key === w && vanity.signers[0].weight === 1, JSON.stringify(vanity.signers));
  check("the wallet funded its account", funding > 0n && vanity.balance === funding, `${xlm(vanity.balance)} XLM, offered ${grab.body.funding}`);
  check("the price arrived at PAY_TO", payeeAfter - payeeBefore === price, `PAY_TO +${xlm(payeeAfter - payeeBefore)}, price ${grab.body.price}`);
  const paidFee = walletBefore - walletAfter - price - funding;
  check("the wallet paid price, funding and the network fee", paidFee >= 300n && paidFee <= 30000n, `fee ${paidFee} stroops`);

  // The wallet alone spends from the vanity account.
  {
    const acc = await server.getAccount(address);
    const tx = new TransactionBuilder(acc, { fee: "10000", networkPassphrase: PASSPHRASE })
      .addOperation(Operation.payment({ destination: payee, asset: Asset.native(), amount: "0.9" }))
      .setTimeout(60)
      .build();
    tx.sign(wallet);
    const sent = await server.sendTransaction(tx);
    await waitForTx(sent.hash);
    const after = (await account(address))!;
    check("the wallet alone sent a payment out of the vanity account", vanity.balance - after.balance - 9_000_000n >= 100n && vanity.balance - after.balance - 9_000_000n <= 10000n, `now ${xlm(after.balance)} XLM`);
  }

  // ---- C sale, the wallet being the deployer ----
  const cfeed = await Feed.open(`/feed?deployer=${w}&network=testnet`, `sid=${sid}`);
  const caddr = await hunt(cfeed, "C");
  const cgrab = await post(`/grab/${caddr}`, { wallet: w }, sid);
  check("grab C", cgrab.status === 200 && !!cgrab.body.order, JSON.stringify({ ...cgrab.body, xdr: "..." }));
  const cdone = await post(`/orders/${cgrab.body.order}`, { signed_xdr: sign(cgrab.body.xdr, wallet) }, sid);
  check("order C delivered with a salt", cdone.status === 200 && /^[0-9a-f]{64}$/.test(cdone.body.salt ?? ""), `${cdone.status} ${JSON.stringify(cdone.body.deploy ?? cdone.body)}`);
  if (cdone.body.tx_hash) {
    await waitForTx(cdone.body.tx_hash);
    const cmemo = await memoHex(cdone.body.tx_hash);
    check("the memo names the contract bought", cmemo === Buffer.from(StrKey.decodeContract(caddr)).toString("hex"), `memo ${cmemo}`);
  }
  if (cdone.body.salt) {
    const id = stellarCli(["contract", "id", "wasm", "--salt", cdone.body.salt, "--source-account", w, "--network", "testnet"]);
    check("stellar contract id wasm equals the bought address", id.stdout.trim() === caddr, `${id.stdout.trim()} ${id.stderr.trim().slice(0, 200)}`);
    const wasm = process.env.SMOKE_WASM;
    if (wasm) {
      const dep = stellarCli(["contract", "deploy", "--wasm", wasm, "--source-account", wallet.secret(), "--network", "testnet", "--salt", cdone.body.salt]);
      check("deploying with the salt lands on the bought address", dep.stdout.trim() === caddr, `${dep.stdout.trim()} ${dep.stderr.trim().slice(0, 200)}`);
    } else {
      console.log("SKIP  deploy with the salt: set SMOKE_WASM to a contract .wasm to run it");
    }
  }
  cfeed.close();

  // ---- negatives ----
  {
    const a = await hunt(feed, "G");
    const first = await post(`/grab/${a}`, { wallet: w }, sid);
    const again = await post(`/grab/${a}`, { wallet: w }, sid);
    check("the same wallet grabbing again gets the same offer", again.status === 200 && again.body.order === first.body.order, `${first.status}, ${again.status}`);
    const other = Keypair.random();
    await friendbot(other.publicKey());
    const second = await post(`/grab/${a}`, { wallet: other.publicKey() }, sid);
    check("another wallet is 409 sniped", first.status === 200 && second.status === 409 && second.body.error === "sniped", `${first.status}, ${second.status}`);

    const tampered = sign(first.body.xdr, wallet, (env) => { (env as any).v1.tx.fee = 999_999; });
    const t = await post(`/orders/${first.body.order}`, { signed_xdr: tampered }, sid);
    check("a tampered XDR is refused", t.status === 400 && t.body.error === "bad_signature", `${t.status} ${t.body.error}`);
  }
  {
    const a = await hunt(feed, "G");
    await friendbot(a); // someone else activates it first
    for (let i = 0; i < 20 && !(await account(a)); i++) await sleep(1000);
    const g = await post(`/grab/${a}`, { wallet: w }, sid);
    const log = existsSync(incidents) ? readFileSync(incidents, "utf8") : "";
    check("a pre-activated G is 410 taken", g.status === 410 && g.body.error === "taken", `${g.status} ${JSON.stringify(g.body)}`);
    check("and leaves an incident line", log.includes(a), log.trim().slice(0, 200));
  }
  feed.close();
}

main()
  .then(() => {
    console.log(failures === 0 ? "\nsmoke: all checks passed" : `\nsmoke: ${failures} check(s) FAILED`);
    process.exit(failures === 0 ? 0 : 1);
  })
  .catch((e) => {
    console.error("smoke: error:", e);
    process.exit(1);
  });
