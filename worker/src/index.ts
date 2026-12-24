// The campaign's server: what the page asks before and after a sale.
// - POST /session {nonce}: the session's seed, its luck for every card.
// - POST /claim {nonce, nft, address, buyer, hunt?}: what the address's token
//   and its name would be, kept until paid. A word whose token or name is
//   taken is refused: each sells once.
//   `nft`: the contract the page sells for. A C address deploys from that one
//   alone, so a page built for another contract is refused before it pays.
//   For a G address whose name is free, `consent`: what the wallet signs.
// - POST /paid {nonce, address, hash, salt?, consent?, hunt?}: the sale
//   landed; the server checks its payment on chain and delivers.
//   - A C address: the payment and the salt are enough, and the contract
//     deployed there is the payer's. No claim can stand in its way.
//   - The token and its name: what the session's claim showed. Only that page
//     knows the session's nonce (the token stores its hash), so nobody else
//     can say the sale is paid first. `consent` is the wallet's signature of
//     the claim's `consent`.
// - GET /sale/:address: what a paid sale got, or is still waiting for.
// - GET /about: the network, the contract, the art's manifest and the hash of
//   the luck key, published so that every seed can be checked once the key is.
// Every call names its network, `?network=testnet` or `?network=mainnet`: each
// has its own contracts, keys and desk (networks.ts).
// A refusal answers `{error}` with a name the page tells apart.

import { StrKey, xdr } from "@stellar/stellar-sdk";
import { Hono, type Context } from "hono";
import { bodyLimit } from "hono/body-limit";
import { cors } from "hono/cors";

import { Refused, deploysAt, exists, latestLedger, payment, raw, read } from "./chain";
import { CONSENT_LEDGERS, CONSENT_SPARE, consentNonce, preimage, signedConsent } from "./consent";
import { TIERS, campaign, claim, draw, tokenSeed, type Hunt, type Net } from "./module";
import { serves, settings } from "./networks";

export { Desk } from "./desk";

type App = { Bindings: Env; Variables: { net: Net } };
const app = new Hono<App>();

const HEX32 = /^[0-9a-f]{64}$/;
/** A ledger's clock and ours may differ this much, in seconds. */
const SKEW = 60;

app.use(
  "*",
  cors({
    origin: (origin, c: Context<App>) => (c.env.APP_ORIGINS.split(",").includes(origin) ? origin : null),
    allowMethods: ["GET", "POST"],
    allowHeaders: ["content-type"],
  }),
);
app.use("*", bodyLimit({ maxSize: 8 * 1024 }));
app.use("*", async (c, next) => {
  const net = serves(c.env, c.req.query("network"));
  if (!net) return refuse(c, 400, "network", "?network= names a network the campaign runs on");
  c.set("net", net);
  await next();
});
// Each client a share of calls a minute: the chain reads each call makes stay bounded.
app.use("*", async (c, next) => {
  if (c.req.method === "POST" && c.env.RATE && !(await c.env.RATE.limit({ key: client(c) })).success) {
    return refuse(c, 429, "busy", "too many calls from this client; try again in a minute");
  }
  await next();
});

/** The network's own desk: no sale, session or delivery of one network is in another's. */
const desk = (c: Context<App>) => c.env.DESK.getByName(c.var.net.network);
const refuse = (c: Context<App>, status: 400 | 403 | 404 | 409 | 410 | 429 | 503, error: string, detail?: string) =>
  c.json({ error, detail }, status);

/** A client is known by its IP, an IPv6 client by its /56, what one household gets. */
function client(c: Context<App>): string {
  const ip = c.req.header("cf-connecting-ip") ?? "local";
  if (!ip.includes(":")) return ip;
  const [head = "", tail] = ip.toLowerCase().split("::");
  const groups = head ? head.split(":") : [];
  while (tail !== undefined && groups.length < 4) groups.push("0");
  return groups.slice(0, 4).map((g, i) => (parseInt(g, 16) & (i === 3 ? 0xff00 : 0xffff)).toString(16)).join(":");
}

async function body(c: Context<App>): Promise<Record<string, unknown>> {
  const parsed: unknown = await c.req.json().catch(() => null);
  return parsed && typeof parsed === "object" ? (parsed as Record<string, unknown>) : {};
}

const text = (v: unknown) => (typeof v === "string" ? v : "");

function huntOf(v: unknown): Hunt | undefined {
  if (!v || typeof v !== "object") return undefined;
  const h = v as Record<string, unknown>;
  return { word: text(h.word), prefix: text(h.prefix), suffix: text(h.suffix) };
}

app.post("/session", async (c) => {
  const nonce = text((await body(c)).nonce);
  if (!HEX32.test(nonce)) return refuse(c, 400, "input", "a nonce is 64 hex digits");
  const seed = await desk(c).open(nonce, client(c), Date.now());
  return c.json({ seed });
});

app.post("/claim", async (c) => {
  const net = c.var.net;
  const b = await body(c);
  const [nonce, address, buyer] = [text(b.nonce), text(b.address), text(b.buyer)];
  if (!HEX32.test(nonce) || !StrKey.isValidEd25519PublicKey(buyer)) return refuse(c, 400, "input");
  if (!StrKey.isValidEd25519PublicKey(address) && !StrKey.isValidContract(address)) return refuse(c, 400, "input");
  // A page of before 2026-12-24 names none: it sells for this same contract.
  if (b.nft !== undefined && b.nft !== net.nft) return refuse(c, 409, "release", "the page sells for another NFT contract");
  const session = await desk(c).session(nonce, Date.now());
  if (!session) return refuse(c, 409, "session", "the session is unknown or over");
  let claimed;
  let seed: string;
  try {
    claimed = claim(address, huntOf(b.hunt));
    // The token's own seed: the session's luck for this address alone.
    seed = Buffer.from(tokenSeed(Buffer.from(session.seed, "hex"), address)).toString("hex");
  } catch (error) {
    return refuse(c, 400, error instanceof Error ? error.name : "input", String(error));
  }
  let reads;
  try {
    reads = await Promise.all([
      read(net, net.nft, "next"),
      read(net, net.nft, "max"),
      read(net, net.nft, "token_of_word", [xdr.ScVal.scvString(claimed.word)]),
      read(net, net.nft, "manifest"),
      // The registry names accounts and contracts apart.
      read(net, net.registry, address.startsWith("C") ? "fetch_contract_id" : "fetch_account_id", [xdr.ScVal.scvString(claimed.name)]).catch((error) => {
        if (error instanceof Refused) return null;
        throw error;
      }),
      exists(net, address),
      latestLedger(net),
    ]);
  } catch (error) {
    return refuse(c, 503, "chain", String(error));
  }
  const [next, max, wordToken, manifest, nameHolder, taken, ledger] = reads as [
    number,
    number,
    number | null,
    Uint8Array | null,
    string | null,
    boolean,
    number,
  ];
  if (!manifest || Buffer.from(manifest).toString("hex") !== campaign.manifestHash) {
    return refuse(c, 503, "art", "the contract keeps other art than this build draws");
  }
  if (taken) return refuse(c, 409, "taken", "the address is on chain already");
  if (next >= max) return refuse(c, 410, "over", "every token is minted: the campaign is over");
  // Paid sales not yet minted hold their word and their token already.
  const pending = await desk(c).pending(claimed.word);
  const left = Math.max(0, max - next - pending.count);
  if (left === 0) return refuse(c, 410, "over", "every token is minted or paid for: the campaign is over");
  // A word sells once, with its token and its name: once either is another's, it no longer does.
  const named = claimed.nameable;
  if (wordToken != null || pending.word || (named && nameHolder !== null)) return refuse(c, 409, "word", "the word is taken");
  const due = claimed.price;
  const tier = TIERS.indexOf(claimed.tier);
  // The wallet's claim of the address again keeps the consent it offered, so a
  // signature of the first one still holds, unless that consent nears its end.
  const earlier = named && address.startsWith("G") ? await desk(c).claimOf(address, buyer, nonce) : null;
  const kept =
    earlier?.consent_nonce != null && earlier.consent_until != null && earlier.name === claimed.name && earlier.consent_until > ledger + CONSENT_SPARE
      ? { nonce: BigInt(earlier.consent_nonce), until: earlier.consent_until }
      : null;
  const consent = named && address.startsWith("G") ? (kept ?? { nonce: consentNonce(), until: ledger + CONSENT_LEDGERS }) : null;
  const stored = await desk(c).claim({
    address,
    buyer,
    nonce,
    origin: session.origin,
    seed,
    word: claimed.word,
    name: claimed.name,
    level: claimed.level,
    tier,
    due,
    claimed: Date.now(),
    consent_nonce: consent ? consent.nonce.toString() : null,
    consent_until: consent?.until ?? null,
    token_offered: 1,
  });
  if (!stored) return refuse(c, 409, "taken", "the address is sold");
  return c.json({
    word: claimed.word,
    name: claimed.name,
    level: claimed.level,
    tier: claimed.tier,
    price: due,
    // For pages of before 2026-12-24, which sold without a token too.
    token: true,
    named,
    left,
    draw: draw(Buffer.from(seed, "hex"), address[0]!, claimed.level, claimed.tier),
    consent: consent ? preimage(net, address, claimed.name, consent.nonce, consent.until) : null,
    consentNonce: consent ? consent.nonce.toString() : null,
    consentUntil: consent?.until ?? null,
  });
});

app.post("/paid", async (c) => {
  const net = c.var.net;
  const b = await body(c);
  const [nonce, address, hash, salt, consent] = [text(b.nonce), text(b.address), text(b.hash), text(b.salt), text(b.consent)];
  if (!HEX32.test(nonce) || !HEX32.test(hash) || (!StrKey.isValidEd25519PublicKey(address) && !StrKey.isValidContract(address))) {
    return refuse(c, 400, "input");
  }
  let paid;
  try {
    paid = await payment(net, hash);
  } catch (error) {
    return refuse(c, 503, "chain", String(error));
  }
  if (!paid) return refuse(c, 404, "unpaid", "the chain holds no such sale, or it failed");
  if (paid.memo !== raw(address)) return refuse(c, 403, "mismatch", "the sale paid for another address");
  const contract = address.startsWith("C");
  if (contract && !(HEX32.test(salt) && deploysAt(net, Buffer.from(salt, "hex")) === address)) {
    return refuse(c, 400, "salt", "the salt does not deploy at the address");
  }
  const claimed = await desk(c).claimOf(address, paid.buyer, nonce);
  const refused = !claimed
    ? { error: "unclaimed", detail: "no claim of this address by this session and the wallet that paid" }
    : paid.paid < claimed.due
      ? { error: "price", detail: "the sale paid less than its claim" }
      : paid.time < claimed.claimed / 1000 - SKEW
        ? { error: "early", detail: "the sale was paid before its claim" }
        : null;
  if (!claimed || refused) {
    if (!contract) return refuse(c, claimed ? 403 : 404, refused!.error, refused!.detail);
    // The payer of a C address owns it whatever became of the claim, at the
    // address's price: a salt ground elsewhere buys no cheaper deploy.
    let own;
    try {
      own = claim(address, huntOf(b.hunt));
    } catch (error) {
      return refuse(c, 400, error instanceof Error ? error.name : "input", String(error));
    }
    if (paid.paid < own.price) return refuse(c, 403, "price", "the sale paid less than the address's price");
    const { word, name, level, price: due } = own;
    const queued = await desk(c).payAddress({ address, buyer: paid.buyer, nonce, word, name, level, tier: TIERS.indexOf(own.tier), due }, hash, salt);
    if (!queued) return refuse(c, 409, "taken", "the address's sale was paid by another transaction");
    return c.json({ state: "paid", consent: false });
  }
  try {
    if (!contract && !(await exists(net, address))) return refuse(c, 409, "unsold", "the sale created no account");
  } catch (error) {
    return refuse(c, 503, "chain", String(error));
  }
  const offered = consent && claimed.consent_nonce !== null && claimed.consent_until !== null;
  const kept = offered
    ? await signedConsent(net, address, claimed.name, BigInt(claimed.consent_nonce!), claimed.consent_until!, paid.buyer, consent)
    : null;
  const queued = await desk(c).pay(address, paid.buyer, nonce, hash, salt || null, kept);
  if (!queued) return refuse(c, 409, "taken", "the address's sale was paid by another transaction");
  return c.json({ state: "paid", consent: kept !== null });
});

app.get("/sale/:address", async (c) => {
  const sale = await desk(c).sale(c.req.param("address"));
  if (!sale) return refuse(c, 404, "unpaid");
  const { state, token, named, note, tries, word, name, level, tier, hash, image_cid, meta_cid } = sale;
  return c.json({
    state,
    token,
    named: named === 1,
    note,
    tries,
    word,
    name,
    level,
    tier: TIERS[tier],
    hash,
    image: image_cid && campaign.gateway + image_cid,
    metadata: meta_cid && campaign.gateway + meta_cid,
  });
});

app.get("/about", async (c) => {
  const net = c.var.net;
  const luck = await crypto.subtle.digest("SHA-256", Buffer.from(settings(c.env, net).luckKey, "hex"));
  return c.json({
    network: net.network,
    nft: net.nft,
    registry: net.registry,
    manifest: campaign.manifestHash,
    luckKeyHash: Buffer.from(luck).toString("hex"),
  });
});

export default app;
