// What a paid sale gets, in order, each step first asking the chain whether
// it already happened, so that a delivery tried again repeats nothing:
// 1. a C address: the placeholder, which consents to its own name;
// 2. a G address: the consent its wallet signed for the name, when it gave one;
// 3. the token, whose mint registers the name when it is free and consented.
// A contract's refusal is final, and noted; anything else throws, for the
// desk to try again.

import { Address, nativeToScVal, xdr, type Keypair } from "@stellar/stellar-sdk";

import { Refused, exists, invoke, read } from "./chain";
import type { ClaimRow } from "./desk";
import { campaign } from "./module";

const str = (s: string) => nativeToScVal(s, { type: "string" });
const u32 = (n: number) => nativeToScVal(n, { type: "u32" });
const addr = (a: string) => Address.fromString(a).toScVal();
const bytes = (h: string) => xdr.ScVal.scvBytes(Buffer.from(h, "hex"));

/** The NFT contract's errors a mint can end with (contracts/nft/src/lib.rs). */
const MINT_REFUSALS: Record<number, string> = {
  2: "paused",
  4: "sold out",
  5: "the address holds a token",
  6: "the word's token is taken",
  8: "the account does not exist",
};

/** The NFT contract's errors a deploy can end with. */
const DEPLOY_REFUSALS: Record<number, string> = {
  2: "paused",
  14: "the salt does not deploy at the address",
};

export interface Delivered {
  token: number | null;
  named: boolean;
  note: string | null;
}

export async function deliver(claim: ClaimRow, operator: Keypair): Promise<Delivered> {
  const op = operator.publicKey();
  const notes: string[] = [];
  if (claim.address.startsWith("C") && !(await exists(claim.address))) {
    try {
      await invoke(operator, campaign.nft, "deploy", [
        addr(op),
        bytes(claim.salt!),
        addr(claim.buyer),
        str(claim.word),
        addr(claim.address),
      ]);
    } catch (error) {
      if (!(error instanceof Refused) || !DEPLOY_REFUSALS[error.code]) throw error;
      return { token: null, named: false, note: DEPLOY_REFUSALS[error.code]! };
    }
  }
  let token = (await read(campaign.nft, "token_of", [addr(claim.address)])) as number | null | undefined;
  if (token == null) {
    if (claim.consent) {
      const entry = xdr.SorobanAuthorizationEntry.fromXDR(claim.consent, "base64");
      try {
        await invoke(operator, campaign.registry, "preauthorize_account", [str(claim.name), addr(claim.address), addr(campaign.nft)], [entry]);
      } catch (error) {
        if (!(error instanceof Refused)) throw error;
        notes.push("the wallet's consent was refused");
      }
    }
    try {
      token = (await invoke(operator, campaign.nft, "mint", [
        addr(op),
        addr(claim.address),
        str(claim.word),
        u32(claim.level),
        u32(claim.tier),
        bytes(claim.nonce),
        bytes(claim.seed),
        str(""),
      ])) as number;
    } catch (error) {
      if (!(error instanceof Refused) || !MINT_REFUSALS[error.code]) throw error;
      // An earlier try's mint may have landed after it stopped waiting.
      token = (await read(campaign.nft, "token_of", [addr(claim.address)])) as number | null | undefined;
      if (token == null) {
        notes.push(MINT_REFUSALS[error.code]!);
        return { token: null, named: false, note: notes.join("; ") };
      }
    }
  }
  const held = (await read(campaign.nft, "token", [u32(token)])) as { named: boolean };
  if (!held.named) notes.push("no name");
  return { token, named: held.named, note: notes.join("; ") || null };
}
