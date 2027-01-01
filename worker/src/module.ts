// The page's own module, built for the server (worker/pkg, `make worker-wasm`):
// the same code as the page's, so that a claim, a price and a draw are what
// the card showed, plus a token's picture and metadata from the art compiled
// in. Claims, prices and draws are the same on every network; what differs is in
// `networks`.

import wasm from "../pkg/gaudy_bg.wasm";
import * as gaudy from "../pkg/gaudy.js";

gaudy.initSync({ module: wasm });

export type Tier = "plain" | "cool" | "legendary";
export const TIERS: Tier[] = ["plain", "cool", "legendary"];

/** A network the campaign runs on: `?network=` names it. */
export interface Net {
  network: string;
  passphrase: string;
  payTo: string;
  rpc: string[];
  horizon: string;
  /** The campaign's NFT contract, also the deployer of its C addresses. */
  nft: string;
  registry: string;
  /** Seconds a sale's transaction can still land, from when it is built. */
  validSecs: number;
}

export interface Campaign {
  name: string;
  supply: number;
  levels: string[];
  prefix: string;
  manifestHash: string;
  gateway: string;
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
  /** One draw in how many gives each slot its piece. */
  odds: Record<string, number>;
  /** The slots whose piece takes work or a word. */
  rare: string[];
  /** The slots shown through another trait. */
  follows: string[];
  /** Paths in the campaign folder, bottom first; null is the word's patch. */
  layers: (string | null)[];
}

export const networks = gaudy.networks() as Net[];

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

/** A token's files to pin: its picture and metadata, each with its IPFS id and as a one-block CAR. */
export interface TokenFiles {
  image: Uint8Array;
  imageCid: string;
  imageCar: Uint8Array;
  metadata: Uint8Array;
  metadataCid: string;
  metadataCar: Uint8Array;
}

export function tokenFiles(seed: Uint8Array, kind: string, level: number, tier: Tier, word: string, address: string): TokenFiles {
  return gaudy.tokenFiles(seed, kind, level, tier, word, address) as TokenFiles;
}
