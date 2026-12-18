// The page's own module (web/pkg, `make wasm`), so that a claim, a price and
// a draw are what the card showed: the same code, the same build.

import wasm from "../../web/pkg/gaudy_bg.wasm";
import * as gaudy from "../../web/pkg/gaudy.js";

gaudy.initSync({ module: wasm });

export type Tier = "plain" | "cool" | "legendary";

export interface Site {
  network: string;
  passphrase: string;
  payTo: string;
  rpc: string[];
}

export interface Campaign {
  name: string;
  supply: number;
  levels: string[];
  nft: string;
  registry: string;
  prefix: string;
  manifestHash: string;
}

export interface Claim {
  word: string;
  letters: number;
  tier: Tier;
  /** Stroops: the address's price, which the NFT comes with. */
  price: number;
  level: number;
  name: string;
  /** Whether the registry takes the name at all (`nft::nameable`). */
  nameable: boolean;
}

export interface Hunt {
  word: string;
  prefix: string;
  suffix: string;
}

export interface Draw {
  crew: string;
  level: number;
  background: string;
  traits: [string, string][];
  /** The slots shown through another trait. */
  follows: string[];
  /** Paths in the campaign folder, bottom first; null is the word's patch. */
  layers: (string | null)[];
}

export const site = gaudy.site() as Site;

const running = gaudy.campaign() as Campaign | null;
if (!running) throw new Error("no campaign runs in this build of the module");
export const campaign: Campaign = running;

/** What the token of `address` records; throws an Error named by the module. */
export function claim(address: string, hunt: Hunt | undefined): Claim {
  return gaudy.claim(address, hunt) as Claim;
}

/** The seed of `address`'s token in a session: each address its own luck. */
export function tokenSeed(session: Uint8Array, address: string): Uint8Array {
  return gaudy.tokenSeed(session, address) as Uint8Array;
}

export function draw(seed: Uint8Array, kind: string, level: number, tier: Tier): Draw {
  return gaudy.drawToken(seed, kind, level, tier) as Draw;
}
