// The name's consent for a G sale: the vanity account preauthorizes its name
// in the registry, owned by the NFT contract. The server builds what the
// wallet signs, so the page needs no XDR of its own: at the claim, the
// preimage; once paid, the wallet's signature, which it checks against the
// buying wallet before it assembles the authorization the call carries.
// The wallet signs for an account that does not exist yet: an authorization
// has no sequence number, and is checked when it runs, after the sale.

import { Address, Keypair, authorizeEntry, hash, nativeToScVal, xdr } from "@stellar/stellar-sdk";

import type { Net } from "./module";

/** Ledgers a consent must still have before the server offers it again: about a day. */
export const CONSENT_SPARE = 17_280;

/** How long a consent stays valid, in ledgers: about six days, far longer than a delivery takes. */
export const CONSENT_LEDGERS = 100_000;

function entry(net: Net, address: string, name: string, nonce: bigint): xdr.SorobanAuthorizationEntry {
  return new xdr.SorobanAuthorizationEntry({
    credentials: xdr.SorobanCredentials.sorobanCredentialsAddress(
      new xdr.SorobanAddressCredentials({
        address: Address.fromString(address).toScAddress(),
        nonce,
        signatureExpirationLedger: 0,
        signature: xdr.ScVal.scvVoid(),
      }),
    ),
    rootInvocation: new xdr.SorobanAuthorizedInvocation({
      function: xdr.SorobanAuthorizedFunction.sorobanAuthorizedFunctionTypeContractFn(
        new xdr.InvokeContractArgs({
          contractAddress: Address.fromString(net.registry).toScAddress(),
          functionName: "preauthorize_account",
          args: [
            nativeToScVal(name, { type: "string" }),
            Address.fromString(address).toScVal(),
            Address.fromString(net.nft).toScVal(),
          ],
        }),
      ),
      subInvocations: [],
    }),
  });
}

/** A fresh nonce for a consent: any 64-bit number nobody used before. */
export function consentNonce(): bigint {
  return new DataView(crypto.getRandomValues(new Uint8Array(8)).buffer).getBigInt64(0);
}

/** What the wallet signs (its `signAuthEntry`): the preimage, in base64. */
export function preimage(net: Net, address: string, name: string, nonce: bigint, until: number): string {
  return xdr.HashIdPreimage.envelopeTypeSorobanAuthorization(
    new xdr.HashIdPreimageSorobanAuthorization({
      networkId: hash(Buffer.from(net.passphrase)),
      nonce,
      signatureExpirationLedger: until,
      invocation: entry(net, address, name, nonce).rootInvocation,
    }),
  ).toXDR("base64");
}

/** The wallet's signature, as wallets give it: base64 or hex of its 64 bytes. */
function signatureBytes(text: string): Buffer | null {
  const bytes = /^[0-9a-f]{128}$/i.test(text) ? Buffer.from(text, "hex") : Buffer.from(text, "base64");
  return bytes.length === 64 ? bytes : null;
}

/**
 * The consent as the registry's call carries it, signed by `wallet`, in
 * base64; `null` unless `signature` is the wallet's over this very preimage.
 */
export async function signedConsent(
  net: Net,
  address: string,
  name: string,
  nonce: bigint,
  until: number,
  wallet: string,
  signature: string,
): Promise<string | null> {
  const bytes = signatureBytes(signature);
  if (!bytes) return null;
  const payload = hash(Buffer.from(preimage(net, address, name, nonce, until), "base64"));
  if (!Keypair.fromPublicKey(wallet).verify(payload, bytes)) return null;
  const signed = await authorizeEntry(
    entry(net, address, name, nonce),
    async () => ({ signature: bytes, publicKey: wallet }),
    until,
    net.passphrase,
  );
  return signed.toXDR("base64");
}
