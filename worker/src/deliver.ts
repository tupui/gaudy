// What a paid sale gets, in order, each step first asking the chain (or the
// desk) whether it already happened, so that a delivery tried again repeats
// nothing:
// 1. a C address: the placeholder;
// 2. a G address: the consent its wallet signed for the name, when it gave one;
// 3. when the card showed the NFT: its picture and metadata, rendered by the
//    module and pinned on IPFS, their ids kept by the desk;
// 4. the token, whose mint records the metadata's id and registers the name
//    when it is free, and for a G consented.
// A contract's final refusal (sold out, the word taken) is noted; anything
// else, a pause of the contract included, throws, for the desk to try again.

import { Address, nativeToScVal, xdr, type Keypair } from "@stellar/stellar-sdk";

import { Refused, exists, invoke, read } from "./chain";
import type { ClaimRow } from "./desk";
import { pin } from "./ipfs";
import { secret } from "./networks";
import { tokenFiles, TIERS, type Net } from "./module";

const str = (s: string) => nativeToScVal(s, { type: "string" });
const u32 = (n: number) => nativeToScVal(n, { type: "u32" });
const addr = (a: string) => Address.fromString(a).toScVal();
const bytes = (h: string) => xdr.ScVal.scvBytes(Buffer.from(h, "hex"));

/** The NFT contract's errors a mint ends with for good (contracts/nft/src/lib.rs). */
const MINT_REFUSALS: Record<number, string> = {
  4: "sold out",
  5: "the address holds a token",
  6: "the word's token is taken",
};

/** Nothing stands at the address: its account was merged since the sale, or the node answering lags. */
const NO_ACCOUNT = 8;
/** After this many tries an account still missing is gone, and its word and token go back. */
const GONE_TRIES = 5;

/** The NFT contract's errors a deploy ends with for good. */
const DEPLOY_REFUSALS: Record<number, string> = {
  14: "the salt does not deploy at the address",
};

export interface Delivered {
  token: number | null;
  named: boolean;
  note: string | null;
}

export async function deliver(
  net: Net,
  claim: ClaimRow,
  operator: Keypair,
  env: Env,
  pinned: (cids: { image: string; metadata: string }) => void,
): Promise<Delivered> {
  const op = operator.publicKey();
  const notes: string[] = [];
  if (claim.address.startsWith("C") && !(await exists(net, claim.address))) {
    try {
      await invoke(net, operator, net.nft, "deploy", [
        addr(op),
        bytes(claim.salt!),
        addr(claim.buyer),
        addr(claim.address),
      ]);
    } catch (error) {
      if (!(error instanceof Refused) || !DEPLOY_REFUSALS[error.code]) throw error;
      return { token: null, named: false, note: DEPLOY_REFUSALS[error.code]! };
    }
  }
  if (!claim.token_offered) return { token: null, named: false, note: "the address alone, without an NFT" };
  let token = (await read(net, net.nft, "token_of", [addr(claim.address)])) as number | null | undefined;
  if (token == null) {
    let metadata = claim.meta_cid;
    if (!metadata) {
      const files = tokenFiles(Buffer.from(claim.seed, "hex"), claim.address[0]!, claim.level, TIERS[claim.tier]!, claim.word, claim.address);
      const bucket = secret(env, "FILEBASE_TOKEN");
      await pin(bucket, files.imageCar, files.imageCid);
      await pin(bucket, files.metadataCar, files.metadataCid);
      pinned({ image: files.imageCid, metadata: files.metadataCid });
      metadata = files.metadataCid;
    }
    if (claim.consent) {
      const entry = xdr.SorobanAuthorizationEntry.fromXDR(claim.consent, "base64");
      try {
        await invoke(net, operator, net.registry, "preauthorize_account", [str(claim.name), addr(claim.address), addr(net.nft)], [entry]);
      } catch (error) {
        if (!(error instanceof Refused)) throw error;
        notes.push("the wallet's consent was refused");
      }
    }
    try {
      token = (await invoke(net, operator, net.nft, "mint", [
        addr(op),
        addr(claim.address),
        str(claim.word),
        u32(claim.level),
        u32(claim.tier),
        bytes(claim.origin),
        bytes(claim.seed),
        str(metadata),
      ])) as number;
    } catch (error) {
      if (!(error instanceof Refused)) throw error;
      if (error.code === NO_ACCOUNT && claim.tries >= GONE_TRIES && !(await exists(net, claim.address))) {
        return { token: null, named: false, note: "the account is gone" };
      }
      if (!MINT_REFUSALS[error.code]) throw error;
      // An earlier try's mint may have landed after it stopped waiting.
      token = (await read(net, net.nft, "token_of", [addr(claim.address)])) as number | null | undefined;
      if (token == null) {
        notes.push(MINT_REFUSALS[error.code]!);
        return { token: null, named: false, note: notes.join("; ") };
      }
    }
  }
  const held = (await read(net, net.nft, "token", [u32(token)])) as { named: boolean };
  if (!held.named) notes.push("no name");
  return { token, named: held.named, note: notes.join("; ") || null };
}
