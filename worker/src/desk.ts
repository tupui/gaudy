// The campaign's one desk: sessions and their luck, claims, and the queue of
// paid sales it delivers. One object, because one operator account sends
// every call in turn: its sequence numbers would make parallel senders fail.
// Paid claims wait in SQLite until delivered; the alarm delivers them in
// order and tries again later after a failure, so an outage or a restart
// loses nothing.

import { DurableObject } from "cloudflare:workers";
import { Keypair } from "@stellar/stellar-sdk";

import { deliver } from "./deliver";

/** A claim as the desk keeps it. */
export type ClaimRow = {
  address: string;
  buyer: string;
  nonce: string;
  seed: string;
  word: string;
  name: string;
  level: number;
  tier: number;
  /** Stroops the sale must pay: the address's price; its NFT comes with it. */
  due: number;
  /** Milliseconds. */
  claimed: number;
  /** `claimed`, `paid`, then `done`, or `stuck` after `MAX_TRIES` failures. */
  state: string;
  hash: string | null;
  salt: string | null;
  /** The consent's nonce (a 64-bit number, as text) and last ledger, when the claim offered one. */
  consent_nonce: string | null;
  consent_until: number | null;
  /** The signed consent, once paid. */
  consent: string | null;
  token: number | null;
  named: number | null;
  /** What a delivered sale did not get, and why. */
  note: string | null;
  tries: number;
};

/** After a failed delivery, the next try waits this long, doubling to `RETRY_MAX`. */
const RETRY_MS = 15_000;
const RETRY_MAX = 15 * 60_000;
const DAY_MS = 86_400_000;
/** A sale that failed this often is set aside as `stuck`, for the operator, so that it holds up no other. */
const MAX_TRIES = 8;

function hex(bytes: ArrayBuffer | Uint8Array): string {
  return Buffer.from(bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes)).toString("hex");
}

export class Desk extends DurableObject<Env> {
  private readonly sql: SqlStorage;

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    this.sql = ctx.storage.sql;
    this.sql.exec(`
      CREATE TABLE IF NOT EXISTS sessions (
        nonce TEXT PRIMARY KEY,
        seed TEXT NOT NULL,
        client TEXT NOT NULL,
        opened INTEGER NOT NULL,
        used INTEGER NOT NULL DEFAULT 0
      );
      CREATE INDEX IF NOT EXISTS sessions_by_client ON sessions (client, opened);
      CREATE TABLE IF NOT EXISTS claims (
        address TEXT NOT NULL,
        buyer TEXT NOT NULL,
        nonce TEXT NOT NULL,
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
        consent TEXT,
        token INTEGER,
        named INTEGER,
        note TEXT,
        tries INTEGER NOT NULL DEFAULT 0,
        PRIMARY KEY (address, buyer)
      );
      CREATE UNIQUE INDEX IF NOT EXISTS one_sale ON claims (address) WHERE state != 'claimed';
    `);
    // Columns added since the table was first made.
    const columns = new Set(this.sql.exec<{ name: string }>("PRAGMA table_info(claims)").toArray().map((c) => c.name));
    if (!columns.has("consent_nonce")) this.sql.exec("ALTER TABLE claims ADD COLUMN consent_nonce TEXT");
    if (!columns.has("consent_until")) this.sql.exec("ALTER TABLE claims ADD COLUMN consent_until INTEGER");
  }

  /**
   * The seed of the session `nonce`, opened now if new: HMAC-SHA256 of the
   * nonce under the luck key. `null` when `client` has opened its day's share.
   */
  async open(nonce: string, client: string, now: number): Promise<string | null> {
    const known = this.sql.exec<{ seed: string }>("SELECT seed FROM sessions WHERE nonce = ?", nonce).toArray()[0];
    if (known) return known.seed;
    const { n } = this.sql
      .exec<{ n: number }>("SELECT count(*) AS n FROM sessions WHERE client = ? AND opened > ?", client, now - DAY_MS)
      .one();
    if (n >= Number(this.env.SESSIONS_PER_DAY)) return null;
    const key = await crypto.subtle.importKey(
      "raw",
      Buffer.from(this.env.LUCK_KEY, "hex"),
      { name: "HMAC", hash: "SHA-256" },
      false,
      ["sign"],
    );
    const seed = hex(await crypto.subtle.sign("HMAC", key, Buffer.from(nonce, "hex")));
    this.sql.exec("INSERT INTO sessions (nonce, seed, client, opened) VALUES (?, ?, ?, ?)", nonce, seed, client, now);
    return seed;
  }

  /** The seed of a session still open, or null. A sale does not use it up: an address shows the same NFT all session. */
  session(nonce: string, now: number): string | null {
    const row = this.sql
      .exec<{ seed: string; opened: number }>("SELECT seed, opened FROM sessions WHERE nonce = ?", nonce)
      .toArray()[0];
    const lasts = Number(this.env.SESSION_HOURS) * 3_600_000;
    return row && row.opened + lasts > now ? row.seed : null;
  }

  /**
   * Keeps what a card showed until its sale pays, replacing the buyer's
   * earlier claim of the address. False once the address is sold.
   */
  claim(c: Omit<ClaimRow, "state" | "hash" | "salt" | "consent" | "token" | "named" | "note" | "tries">): boolean {
    const sold = this.sql.exec("SELECT 1 FROM claims WHERE address = ? AND state != 'claimed'", c.address).toArray();
    if (sold.length) return false;
    this.sql.exec(
      // A wallet's claim again keeps its first time: a payment it made since is not "early".
      `INSERT INTO claims (address, buyer, nonce, seed, word, name, level, tier, due, claimed, consent_nonce, consent_until)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
       ON CONFLICT (address, buyer) DO UPDATE SET
         nonce = excluded.nonce, seed = excluded.seed, word = excluded.word, name = excluded.name,
         level = excluded.level, tier = excluded.tier, due = excluded.due,
         claimed = MIN(claims.claimed, excluded.claimed),
         consent_nonce = excluded.consent_nonce, consent_until = excluded.consent_until`,
      c.address,
      c.buyer,
      c.nonce,
      c.seed,
      c.word,
      c.name,
      c.level,
      c.tier,
      c.due,
      c.claimed,
      c.consent_nonce,
      c.consent_until,
    );
    return true;
  }

  claimOf(address: string, buyer: string): ClaimRow | null {
    return this.sql.exec<ClaimRow>("SELECT * FROM claims WHERE address = ? AND buyer = ?", address, buyer).toArray()[0] ?? null;
  }

  /** The address's sale, once paid: what it got, or is still waiting for. */
  sale(address: string): ClaimRow | null {
    return this.sql.exec<ClaimRow>("SELECT * FROM claims WHERE address = ? AND state != 'claimed'", address).toArray()[0] ?? null;
  }

  /**
   * Records that the claim was paid by `hash`, and queues its delivery.
   * `false` if the claim is gone or the hash paid for another.
   */
  async pay(address: string, buyer: string, hash: string, salt: string | null, consent: string | null): Promise<boolean> {
    const other = this.sql.exec("SELECT 1 FROM claims WHERE hash = ? AND address != ?", hash, address).toArray();
    if (other.length) return false;
    const claim = this.claimOf(address, buyer);
    if (!claim) return false;
    if (claim.state === "claimed") {
      this.sql.exec(
        "UPDATE claims SET state = 'paid', hash = ?, salt = ?, consent = ? WHERE address = ? AND buyer = ?",
        hash,
        salt,
        consent,
        address,
        buyer,
      );
    } else if (claim.hash !== hash) {
      return false;
    }
    await this.ctx.storage.setAlarm(Date.now());
    return true;
  }

  /** Delivers every paid sale, oldest first, until one fails. */
  override async alarm(): Promise<void> {
    const operator = Keypair.fromSecret(this.env.OPERATOR_SECRET);
    const waiting = this.sql.exec<ClaimRow>("SELECT * FROM claims WHERE state = 'paid' ORDER BY rowid").toArray();
    for (const claim of waiting) {
      try {
        const got = await deliver(claim, operator);
        this.sql.exec(
          "UPDATE claims SET state = 'done', token = ?, named = ?, note = ? WHERE address = ? AND buyer = ?",
          got.token,
          got.named ? 1 : 0,
          got.note,
          claim.address,
          claim.buyer,
        );
        console.log(JSON.stringify({ delivered: claim.address, ...got }));
      } catch (error) {
        const tries = claim.tries + 1;
        const stuck = tries >= MAX_TRIES;
        this.sql.exec(
          "UPDATE claims SET tries = ?, state = ?, note = ? WHERE address = ? AND buyer = ?",
          tries,
          stuck ? "stuck" : "paid",
          String(error),
          claim.address,
          claim.buyer,
        );
        console.error(JSON.stringify({ undelivered: claim.address, tries, stuck, error: String(error) }));
        if (stuck) continue;
        await this.ctx.storage.setAlarm(Date.now() + Math.min(RETRY_MS * 2 ** (tries - 1), RETRY_MAX));
        return;
      }
    }
  }
}
