// The campaign's server: what the page asks before and after a sale.
// - POST /session {nonce}: the session's seed, its luck for every card.
// - POST /claim {nonce, address, buyer, hunt?}: what the address's token
//   would be, whether it is still there and its name free; kept until paid.
//   For a G address whose name is free, `consent`: what the wallet signs.
// - POST /paid {address, hash, salt?, consent?}: the sale landed; the server
//   checks its payment on chain and delivers the placeholder, name and token.
//   `consent` is the wallet's signature of the claim's `consent`.
// - GET /sale/:address: what a paid sale got, or is still waiting for.
// A refusal answers `{error}` with a name the page tells apart.

import { StrKey, xdr } from "@stellar/stellar-sdk";
import { Hono, type Context } from "hono";
import { bodyLimit } from "hono/body-limit";
import { cors } from "hono/cors";

import { Refused, deploysAt, exists, latestLedger, payment, raw, read } from "./chain";
import { CONSENT_LEDGERS, CONSENT_SPARE, consentNonce, preimage, signedConsent } from "./consent";
import { campaign, claim, draw, tokenSeed, type Hunt, type Tier } from "./module";

export { Desk } from "./desk";

type App = { Bindings: Env };
const app = new Hono<App>();

const TIERS: Tier[] = ["plain", "cool", "legendary"];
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

const desk = (env: Env) => env.DESK.getByName("desk");
const refuse = (c: Context<App>, status: 400 | 403 | 404 | 409 | 429 | 503, error: string, detail?: string) =>
  c.json({ error, detail }, status);

/** A client is known by its IP, an IPv6 client by its /64. */
function client(c: Context<App>): string {
  const ip = c.req.header("cf-connecting-ip") ?? "local";
  if (!ip.includes(":")) return ip;
  const [head = "", tail] = ip.toLowerCase().split("::");
  const groups = head ? head.split(":") : [];
  while (tail !== undefined && groups.length < 4) groups.push("0");
  return groups.slice(0, 4).map((g) => parseInt(g, 16).toString(16)).join(":");
}

async function body(c: Context<App>): Promise<Record<string, unknown>> {
  const parsed: unknown = await c.req.json().catch(() => null);
  return parsed && typeof parsed === "object" ? (parsed as Record<string, unknown>) : {};
}

const text = (v: unknown) => (typeof v === "string" ? v : "");

app.post("/session", async (c) => {
  const nonce = text((await body(c)).nonce);
  if (!HEX32.test(nonce)) return refuse(c, 400, "input", "a nonce is 64 hex digits");
  const seed = await desk(c.env).open(nonce, client(c), Date.now());
  if (!seed) return refuse(c, 429, "sessions", "this client opened its sessions for the day");
  return c.json({ seed });
});

app.post("/claim", async (c) => {
  const b = await body(c);
  const [nonce, address, buyer] = [text(b.nonce), text(b.address), text(b.buyer)];
  if (!HEX32.test(nonce) || !StrKey.isValidEd25519PublicKey(buyer)) return refuse(c, 400, "input");
  if (!StrKey.isValidEd25519PublicKey(address) && !StrKey.isValidContract(address)) return refuse(c, 400, "input");
  const h = b.hunt as Record<string, unknown> | undefined;
  const hunt: Hunt | undefined = h ? { word: text(h.word), prefix: text(h.prefix), suffix: text(h.suffix) } : undefined;
  const session = await desk(c.env).session(nonce, Date.now());
  if (!session) return refuse(c, 409, "session", "the session is unknown or over");
  let claimed;
  let seed: string;
  try {
    claimed = claim(address, hunt);
    // The token's own seed: the session's luck for this address alone.
    seed = Buffer.from(tokenSeed(Buffer.from(session, "hex"), address)).toString("hex");
  } catch (error) {
    return refuse(c, 400, error instanceof Error ? error.name : "input", String(error));
  }
  let reads;
  try {
    reads = await Promise.all([
      read(campaign.nft, "next"),
      read(campaign.nft, "max"),
      read(campaign.nft, "token_of_word", [xdr.ScVal.scvString(claimed.word)]),
      read(campaign.nft, "manifest"),
      read(campaign.registry, "fetch_account_id", [xdr.ScVal.scvString(claimed.name)]).catch((error) => {
        if (error instanceof Refused) return null;
        throw error;
      }),
      exists(address),
      latestLedger(),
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
  const token = next < max && wordToken == null;
  const named = token && nameHolder === null && claimed.nameable;
  const due = claimed.price;
  const tier = TIERS.indexOf(claimed.tier);
  // The wallet's claim of the address again keeps the consent it offered, so a
  // signature of the first one still holds, unless that consent nears its end.
  const earlier = named && address.startsWith("G") ? await desk(c.env).claimOf(address, buyer) : null;
  const kept =
    earlier?.consent_nonce != null && earlier.consent_until != null && earlier.name === claimed.name && earlier.consent_until > ledger + CONSENT_SPARE
      ? { nonce: BigInt(earlier.consent_nonce), until: earlier.consent_until }
      : null;
  const consent = named && address.startsWith("G") ? (kept ?? { nonce: consentNonce(), until: ledger + CONSENT_LEDGERS }) : null;
  const stored = await desk(c.env).claim({
    address,
    buyer,
    nonce,
    seed,
    word: claimed.word,
    name: claimed.name,
    level: claimed.level,
    tier,
    due,
    claimed: Date.now(),
    consent_nonce: consent ? consent.nonce.toString() : null,
    consent_until: consent?.until ?? null,
  });
  if (!stored) return refuse(c, 409, "taken", "the address is sold");
  return c.json({
    word: claimed.word,
    name: claimed.name,
    level: claimed.level,
    levelName: campaign.levels[claimed.level],
    tier: claimed.tier,
    price: due,
    token,
    named,
    left: Math.max(0, max - next),
    draw: token ? draw(Buffer.from(seed, "hex"), address[0]!, claimed.level, claimed.tier) : null,
    consent: consent ? preimage(address, claimed.name, consent.nonce, consent.until) : null,
  });
});

app.post("/paid", async (c) => {
  const b = await body(c);
  const [address, hash, salt, consent] = [text(b.address), text(b.hash), text(b.salt), text(b.consent)];
  if (!HEX32.test(hash) || (!StrKey.isValidEd25519PublicKey(address) && !StrKey.isValidContract(address))) {
    return refuse(c, 400, "input");
  }
  let paid;
  try {
    paid = await payment(hash);
  } catch (error) {
    return refuse(c, 503, "chain", String(error));
  }
  if (!paid) return refuse(c, 404, "unpaid", "the chain holds no such sale, or it failed");
  if (paid.memo !== raw(address)) return refuse(c, 403, "mismatch", "the sale paid for another address");
  const claimed = await desk(c.env).claimOf(address, paid.buyer);
  if (!claimed) return refuse(c, 404, "unclaimed", "no claim of this address by the wallet that paid");
  if (paid.paid < claimed.due) return refuse(c, 403, "price", "the sale paid less than its claim");
  if (paid.time < claimed.claimed / 1000 - SKEW) return refuse(c, 403, "early", "the sale was paid before its claim");
  let created;
  try {
    created = address.startsWith("C") || (await exists(address));
  } catch (error) {
    return refuse(c, 503, "chain", String(error));
  }
  if (!created) return refuse(c, 409, "unsold", "the sale created no account");
  if (address.startsWith("C") && !(HEX32.test(salt) && deploysAt(campaign.nft, Buffer.from(salt, "hex")) === address)) {
    return refuse(c, 400, "salt", "the salt does not deploy at the address");
  }
  const offered = consent && claimed.consent_nonce !== null && claimed.consent_until !== null;
  const kept = offered
    ? await signedConsent(address, claimed.name, BigInt(claimed.consent_nonce!), claimed.consent_until!, paid.buyer, consent)
    : null;
  const queued = await desk(c.env).pay(address, paid.buyer, hash, salt || null, kept);
  if (!queued) return refuse(c, 409, "taken", "the address's sale was paid by another transaction");
  return c.json({ state: "paid", consent: kept !== null });
});

app.get("/sale/:address", async (c) => {
  const sale = await desk(c.env).sale(c.req.param("address"));
  if (!sale) return refuse(c, 404, "unpaid");
  const { state, token, named, note, word, name, level, tier, hash } = sale;
  return c.json({ state, token, named: named === 1, note, word, name, level, tier: TIERS[tier], hash });
});

export default app;
