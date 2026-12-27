// A network's desk: sessions and their luck, claims, and the queue of paid
// sales it delivers. One object per network, named after it, because one
// operator account sends every call in turn: its sequence numbers would make parallel senders fail.
// Paid claims wait in SQLite until delivered; the alarm delivers one at a
// time, the one waiting longest first, and a sale that fails waits longer
// before its next try without holding up the others, so an outage, a pause
// of the contract or a restart loses nothing.

import { DurableObject } from "cloudflare:workers";

import { api } from "./api";
import { balance, landed, type Hold } from "./chain";
import { deliver } from "./deliver";
import type { Net } from "./module";
import { serves, settings } from "./networks";

/** A claim as the desk keeps it: one per address, wallet and session. */
export type ClaimRow = {
  address: string;
  buyer: string;
  /** The session whose card showed it: only that page knows it, so only it can say the sale is paid. */
  nonce: string;
  /** What the token stores of the session: the hash its luck was drawn from, never the nonce, which is the session's secret. */
  origin: string;
  seed: string;
  word: string;
  name: string;
  level: number;
  tier: number;
  /** Stroops the sale must pay: the address's price; its NFT comes with it. */
  due: number;
  /** Milliseconds. */
  claimed: number;
  /** `claimed`, `paid`, then `done`. */
  state: string;
  hash: string | null;
  salt: string | null;
  /** The consent's nonce (a 64-bit number, as text) and last ledger, when the claim offered one. */
  consent_nonce: string | null;
  consent_until: number | null;
  /** The signed consent, once paid. */
  consent: string | null;
  /** Whether the NFT comes with it: not when the card said so, nor when a C sale is delivered without its claim. */
  token_offered: number;
  /** The pinned picture and metadata, before the mint that records the metadata. */
  image_cid: string | null;
  meta_cid: string | null;
  token: number | null;
  named: number | null;
  /** What a delivered sale did not get, and why; or the last failure. */
  note: string | null;
  tries: number;
  /** Milliseconds: when the next delivery try may run. */
  next_at: number;
};

/** After a failed delivery, the next try waits this long, doubling to `RETRY_MAX`: it never gives up. */
const RETRY_MS = 15_000;
const RETRY_MAX = 15 * 60_000;
const HOUR_MS = 3_600_000;
const DAY_MS = 24 * HOUR_MS;
/** How long a claim nobody said was paid is kept. */
const CLAIM_DAYS = 30;
/** Below this, in stroops, the operator's balance is reported at every delivery. */
const LOW_BALANCE = 50_0000000;
/** The schema of the tables. A change adds a step in the constructor that keeps the paid sales. */
const SCHEMA = 1;

function hex(bytes: ArrayBuffer | Uint8Array): string {
  return Buffer.from(bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes)).toString("hex");
}

export class Desk extends DurableObject<Env> {
  private readonly sql: SqlStorage;
  private readonly net: Net;

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    this.sql = ctx.storage.sql;
    // A Durable Object may not set SQLite's user_version: the schema's lives in
    // a table, with the network, since an alarm may not be told the object's name.
    this.sql.exec("CREATE TABLE IF NOT EXISTS desk (network TEXT NOT NULL, schema INTEGER NOT NULL)");
    const kept = this.sql.exec<{ network: string }>("SELECT network FROM desk").toArray()[0]?.network;
    if (!kept && ctx.id.name) this.sql.exec("INSERT INTO desk (network, schema) VALUES (?, ?)", ctx.id.name, SCHEMA);
    const net = serves(env, kept ?? ctx.id.name);
    if (!net) throw new Error(`this server does not serve the desk's network, ${kept ?? ctx.id.name}`);
    this.net = net;
    this.sql.exec(`
      CREATE TABLE IF NOT EXISTS sessions (
        nonce TEXT PRIMARY KEY,
        origin TEXT NOT NULL,
        seed TEXT NOT NULL,
        client TEXT NOT NULL,
        opened INTEGER NOT NULL,
        -- 1: past its client's share, the client's latest luck again
        again INTEGER NOT NULL DEFAULT 0
      );
      CREATE INDEX IF NOT EXISTS sessions_by_client ON sessions (client, opened);
      CREATE TABLE IF NOT EXISTS claims (
        address TEXT NOT NULL,
        buyer TEXT NOT NULL,
        nonce TEXT NOT NULL,
        origin TEXT NOT NULL,
        seed TEXT NOT NULL,
        word TEXT NOT NULL,
        name TEXT NOT NULL,
        level INTEGER NOT NULL,
        tier INTEGER NOT NULL,
        due INTEGER NOT NULL,
        claimed INTEGER NOT NULL,
        state TEXT NOT NULL DEFAULT 'claimed',
        hash TEXT UNIQUE,
        salt TEXT,
        consent_nonce TEXT,
        consent_until INTEGER,
        consent TEXT,
        token_offered INTEGER NOT NULL DEFAULT 1,
        image_cid TEXT,
        meta_cid TEXT,
        token INTEGER,
        named INTEGER,
        note TEXT,
        tries INTEGER NOT NULL DEFAULT 0,
        next_at INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (address, buyer, nonce)
      );
      CREATE UNIQUE INDEX IF NOT EXISTS one_sale ON claims (address) WHERE state != 'claimed';
      CREATE INDEX IF NOT EXISTS claims_waiting ON claims (state, next_at);
      CREATE INDEX IF NOT EXISTS claims_by_word ON claims (word, state);
      -- the signed payments for a word (chain.ts, Hold)
      CREATE TABLE IF NOT EXISTS holds (
        hash TEXT PRIMARY KEY,
        word TEXT NOT NULL,
        address TEXT NOT NULL,
        due INTEGER NOT NULL,
        until INTEGER NOT NULL
      );
      CREATE INDEX IF NOT EXISTS holds_by_word ON holds (word);
    `);
  }

  /**
   * The seed of the session `nonce`, opened now if new: HMAC-SHA256, under the
   * luck key, of the nonce's hash, its origin. Tokens store the origin, so
   * the published key checks their luck while the nonce stays the page's
   * secret. Past its day's share, a client's new session gets its latest luck
   * again, origin included: no new draw, but a sale is never refused.
   */
  async open(nonce: string, client: string, now: number): Promise<string> {
    this.prune(now);
    const known = this.sql.exec<{ seed: string }>("SELECT seed FROM sessions WHERE nonce = ?", nonce).toArray()[0];
    if (known) return known.seed;
    const drawn = this.sql
      .exec<{ origin: string; seed: string }>(
        "SELECT origin, seed FROM sessions WHERE client = ? AND opened > ? AND again = 0 ORDER BY opened DESC",
        client,
        now - DAY_MS,
      )
      .toArray();
    const again = drawn.length >= Number(this.env.SESSIONS_PER_DAY) ? drawn[0] : undefined;
    const { origin, seed } = again ?? (await this.draw(nonce));
    this.sql.exec(
      "INSERT INTO sessions (nonce, origin, seed, client, opened, again) VALUES (?, ?, ?, ?, ?, ?)",
      nonce,
      origin,
      seed,
      client,
      now,
      again ? 1 : 0,
    );
    return seed;
  }

  private async draw(nonce: string): Promise<{ origin: string; seed: string }> {
    const origin = await crypto.subtle.digest("SHA-256", Buffer.from(nonce, "hex"));
    const key = await crypto.subtle.importKey("raw", Buffer.from(settings(this.env, this.net).luckKey, "hex"), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
    return { origin: hex(origin), seed: hex(await crypto.subtle.sign("HMAC", key, origin)) };
  }

  /**
   * Forgets what is no longer needed: sessions, and their client, once over
   * and counted; claims nobody said were paid after `CLAIM_DAYS`, by when a
   * page that closed before telling has had its visits to tell, and their
   * holds with them. Paid sales stay: they are the campaign's record.
   */
  private prune(now: number): void {
    const lasts = Number(this.env.SESSION_HOURS) * HOUR_MS;
    this.sql.exec("DELETE FROM sessions WHERE opened < ?", now - Math.max(lasts, DAY_MS));
    this.sql.exec("DELETE FROM claims WHERE state = 'claimed' AND claimed < ?", now - CLAIM_DAYS * DAY_MS);
    this.sql.exec("DELETE FROM holds WHERE address NOT IN (SELECT address FROM claims)");
  }

  /** A session still open, or null. A sale does not use it up: an address shows the same NFT all session. */
  session(nonce: string, now: number): { origin: string; seed: string } | null {
    const row = this.sql
      .exec<{ origin: string; seed: string; opened: number }>("SELECT origin, seed, opened FROM sessions WHERE nonce = ?", nonce)
      .toArray()[0];
    const lasts = Number(this.env.SESSION_HOURS) * HOUR_MS;
    return row && row.opened + lasts > now ? { origin: row.origin, seed: row.seed } : null;
  }

  /** Paid sales not yet delivered: whether one holds `word`, and how many there are. */
  pending(word: string): { word: boolean; count: number } {
    const held = this.sql
      .exec("SELECT 1 FROM claims WHERE word = ? AND state = 'paid' AND token_offered = 1", word)
      .toArray();
    const { n } = this.sql.exec<{ n: number }>("SELECT count(*) AS n FROM claims WHERE state = 'paid' AND token_offered = 1").one();
    return { word: held.length > 0, count: n };
  }

  /** The payments for `word` on another address than `address`. */
  private rivals(word: string, address: string): Hold[] {
    return this.sql.exec<Hold>("SELECT hash, address, due, until FROM holds WHERE word = ? AND address != ?", word, address).toArray();
  }

  /**
   * Whether `word` is another address's: a payment for it is in, or may still
   * land. One that never will is forgotten.
   */
  async bought(word: string, address: string): Promise<boolean> {
    for (const rival of this.rivals(word, address)) {
      if ((await landed(this.net, rival)) !== false) return true;
      this.sql.exec("DELETE FROM holds WHERE hash = ?", rival.hash);
    }
    return false;
  }

  /**
   * Holds a claim's word for its signed payment, about to be sent. The chain
   * ends the hold, not a clock of ours: once the payment is in the word is
   * sold, and once it cannot land the word is free. `false` if the word is
   * another's.
   */
  async hold({ word, address, due }: ClaimRow, hash: string, until: number): Promise<boolean> {
    // Asked again: another sale may have come while the chain answered.
    if ((await this.bought(word, address)) || this.rivals(word, address).length) return false;
    const latest = Math.floor(Date.now() / 1000) + this.net.validSecs;
    this.sql.exec("INSERT OR IGNORE INTO holds (hash, word, address, due, until) VALUES (?, ?, ?, ?, ?)", hash, word, address, due, Math.min(until, latest));
    return true;
  }

  /**
   * Keeps what a card showed until its sale pays, replacing the same
   * session's earlier claim of the address. False once the address is sold.
   */
  claim(
    c: Pick<
      ClaimRow,
      "address" | "buyer" | "nonce" | "origin" | "seed" | "word" | "name" | "level" | "tier" | "due" | "claimed" | "consent_nonce" | "consent_until" | "token_offered"
    >,
  ): boolean {
    const sold = this.sql.exec("SELECT 1 FROM claims WHERE address = ? AND state != 'claimed'", c.address).toArray();
    if (sold.length) return false;
    this.sql.exec(
      // The session's claim again keeps its first time: a payment it made since is not "early".
      `INSERT INTO claims (address, buyer, nonce, origin, seed, word, name, level, tier, due, claimed, consent_nonce, consent_until, token_offered)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
       ON CONFLICT (address, buyer, nonce) DO UPDATE SET
         origin = excluded.origin, seed = excluded.seed, word = excluded.word, name = excluded.name,
         level = excluded.level, tier = excluded.tier, due = excluded.due,
         claimed = MIN(claims.claimed, excluded.claimed),
         consent_nonce = excluded.consent_nonce, consent_until = excluded.consent_until,
         token_offered = excluded.token_offered`,
      c.address,
      c.buyer,
      c.nonce,
      c.origin,
      c.seed,
      c.word,
      c.name,
      c.level,
      c.tier,
      c.due,
      c.claimed,
      c.consent_nonce,
      c.consent_until,
      c.token_offered,
    );
    return true;
  }

  claimOf(address: string, buyer: string, nonce: string): ClaimRow | null {
    return (
      this.sql
        .exec<ClaimRow>("SELECT * FROM claims WHERE address = ? AND buyer = ? AND nonce = ?", address, buyer, nonce)
        .toArray()[0] ?? null
    );
  }

  /** The address's sale, once paid: what it got, or is still waiting for. */
  sale(address: string): ClaimRow | null {
    return this.sql.exec<ClaimRow>("SELECT * FROM claims WHERE address = ? AND state != 'claimed'", address).toArray()[0] ?? null;
  }

  /**
   * Records that the session's claim was paid by `hash`, and queues its
   * delivery. `false` if the claim is gone or another payment bought the
   * address. The same payment told again changes nothing.
   */
  async pay(address: string, buyer: string, nonce: string, hash: string, salt: string | null, consent: string | null): Promise<boolean> {
    const sold = this.sale(address);
    if (sold) return sold.hash === hash;
    const { rowsWritten } = this.sql.exec(
      "UPDATE claims SET state = 'paid', hash = ?, salt = ?, consent = ?, next_at = ? WHERE address = ? AND buyer = ? AND nonce = ?",
      hash,
      salt,
      consent,
      Date.now(),
      address,
      buyer,
      nonce,
    );
    if (!rowsWritten) return false;
    await this.wake();
    return true;
  }

  /**
   * Queues a paid C address for its placeholder alone: the payment and the
   * salt earn it, whatever became of the session's claim. `false` if another
   * payment bought the address.
   */
  async payAddress(
    c: Pick<ClaimRow, "address" | "buyer" | "nonce" | "word" | "name" | "level" | "tier" | "due">,
    hash: string,
    salt: string,
  ): Promise<boolean> {
    const sold = this.sale(c.address);
    if (sold) return sold.hash === hash;
    const now = Date.now();
    this.sql.exec(
      `INSERT OR REPLACE INTO claims (address, buyer, nonce, origin, seed, word, name, level, tier, due, claimed, state, hash, salt, token_offered, next_at)
       VALUES (?, ?, ?, '', '', ?, ?, ?, ?, ?, ?, 'paid', ?, ?, 0, ?)`,
      c.address,
      c.buyer,
      c.nonce,
      c.word,
      c.name,
      c.level,
      c.tier,
      c.due,
      now,
      hash,
      salt,
      now,
    );
    await this.wake();
    return true;
  }

  /** The alarm at the next waiting delivery, unless one is set sooner. */
  private async wake(): Promise<void> {
    const next = this.sql
      .exec<{ at: number | null }>("SELECT min(next_at) AS at FROM claims WHERE state = 'paid'")
      .one().at;
    if (next === null) return;
    const set = await this.ctx.storage.getAlarm();
    if (set === null || set > next) await this.ctx.storage.setAlarm(Math.max(next, Date.now()));
  }

  /** Answers the page's calls (api.ts). */
  override fetch(request: Request): Response | Promise<Response> {
    return api.fetch(request, { env: this.env, desk: this, net: this.net });
  }

  /** Delivers the sale waiting longest, then sets the alarm for the next one. */
  override async alarm(): Promise<void> {
    const now = Date.now();
    const claim = this.sql
      .exec<ClaimRow>("SELECT * FROM claims WHERE state = 'paid' AND next_at <= ? ORDER BY next_at LIMIT 1", now)
      .toArray()[0];
    if (claim) {
      const operator = settings(this.env, this.net).operator;
      const where = [claim.address, claim.buyer, claim.nonce] as const;
      try {
        const got = await deliver(this.net, claim, operator, this.env, (cids) =>
          this.sql.exec(
            "UPDATE claims SET image_cid = ?, meta_cid = ? WHERE address = ? AND buyer = ? AND nonce = ?",
            cids.image,
            cids.metadata,
            ...where,
          ),
        );
        this.sql.exec(
          "UPDATE claims SET state = 'done', token = ?, named = ?, note = ? WHERE address = ? AND buyer = ? AND nonce = ?",
          got.token,
          got.named ? 1 : 0,
          got.note,
          ...where,
        );
        // No token came of it: the word is free again.
        if (got.token === null) this.sql.exec("DELETE FROM holds WHERE hash = ?", claim.hash);
        console.log(JSON.stringify({ network: this.net.network, delivered: claim.address, ...got }));
      } catch (error) {
        const tries = claim.tries + 1;
        this.sql.exec(
          "UPDATE claims SET tries = ?, note = ?, next_at = ? WHERE address = ? AND buyer = ? AND nonce = ?",
          tries,
          String(error),
          now + Math.min(RETRY_MS * 2 ** (tries - 1), RETRY_MAX),
          ...where,
        );
        console.error(JSON.stringify({ network: this.net.network, undelivered: claim.address, tries, error: String(error) }));
      }
      const left = await balance(this.net, operator.publicKey()).catch(() => null);
      if (left !== null && left < LOW_BALANCE) console.error(JSON.stringify({ network: this.net.network, operatorLow: operator.publicKey(), stroops: left }));
    }
    await this.wake();
  }
}
