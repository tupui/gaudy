// The networks this server serves. One server serves every network the campaign
// runs on (campaign.toml) that it holds the keys of: `<NETWORK>_OPERATOR_SECRET`
// and `<NETWORK>_LUCK_KEY`, so testnet's keys never touch mainnet. An operator
// that is not the one `<NETWORK>_OPERATOR_PUBLIC` declares is refused.

import { createHmac, pbkdf2Sync } from "node:crypto";
import { Keypair } from "@stellar/stellar-sdk";

import { networks, type Net } from "./module";

export interface Settings {
  /** An operator of the network's NFT contract, which pays its calls' fees. */
  operator: Keypair;
  /** 64 hex digits: a session's seed is HMAC-SHA256 of its origin under it. */
  luckKey: string;
}

/** A setting or secret of the server, empty when it was never set. */
export const secret = (env: Env, name: string): string => {
  const value: unknown = Reflect.get(env, name);
  return typeof value === "string" ? value.trim() : "";
};

const known = new Map<string, Keypair>();

/**
 * The keypair of a secret key, or of a seed phrase's first account (SEP-5,
 * `m/44'/148'/0'`), as the Stellar CLI derives it: its secure store gives a
 * mainnet key only as its phrase. Derived once per isolate.
 */
function keypair(text: string): Keypair {
  const words = text.split(/\s+/);
  if (words.length === 1) return Keypair.fromSecret(text);
  const phrase = words.join(" ").normalize("NFKD");
  let keys = known.get(phrase);
  if (!keys) {
    let node = createHmac("sha512", "ed25519 seed").update(pbkdf2Sync(phrase, "mnemonic", 2048, 64, "sha512")).digest();
    for (const index of [44, 148, 0]) {
      const hardened = Buffer.alloc(4);
      hardened.writeUInt32BE(index + 0x80000000);
      node = createHmac("sha512", node.subarray(32))
        .update(Buffer.concat([Buffer.alloc(1), node.subarray(0, 32), hardened]))
        .digest();
    }
    known.set(phrase, (keys = Keypair.fromRawEd25519Seed(node.subarray(0, 32))));
  }
  return keys;
}

/** The network's secrets as they are kept, or null when one is missing. */
function secretsOf(env: Env, net: Net): { operatorSecret: string; luckKey: string } | null {
  const prefix = net.network.toUpperCase();
  const [operatorSecret, luckKey] = [secret(env, `${prefix}_OPERATOR_SECRET`), secret(env, `${prefix}_LUCK_KEY`)];
  return operatorSecret && /^[0-9a-f]{64}$/.test(luckKey) ? { operatorSecret, luckKey } : null;
}

/** The network's keys, or null when one is missing, or is not the key declared. */
function keysOf(env: Env, net: Net): Settings | null {
  const kept = secretsOf(env, net);
  if (!kept) return null;
  const { operatorSecret, luckKey } = kept;
  const prefix = net.network.toUpperCase();
  let operator: Keypair;
  try {
    operator = keypair(operatorSecret);
  } catch {
    console.error(JSON.stringify({ network: net.network, error: `${prefix}_OPERATOR_SECRET is no secret key nor seed phrase` }));
    return null;
  }
  if (operator.publicKey() !== secret(env, `${prefix}_OPERATOR_PUBLIC`)) {
    console.error(JSON.stringify({ network: net.network, error: `${prefix}_OPERATOR_SECRET is not ${prefix}_OPERATOR_PUBLIC's` }));
    return null;
  }
  return { operator, luckKey };
}

export function settings(env: Env, net: Net): Settings {
  const keys = keysOf(env, net);
  if (!keys) throw new Error(`no keys for ${net.network}`);
  return keys;
}

/**
 * The network `name`, if this server holds secrets for it: all the Worker checks
 * before it asks the network's desk, since deriving a key from its phrase takes
 * more CPU than a Worker's request has.
 */
export function named(env: Env, name: string | undefined): Net | null {
  const net = networks.find((n) => n.network === name);
  return net && secretsOf(env, net) ? net : null;
}

/** The network `name`, if this server serves it: its keys are the ones declared. */
export function serves(env: Env, name: string | undefined): Net | null {
  const net = networks.find((n) => n.network === name);
  return net && keysOf(env, net) ? net : null;
}
