/**
 * The wallet, behind four calls. app.js imports it on the first CONNECT, so
 * the feed never waits on it: as dist/wallet.js, which `bun run build` bundles
 * with the Stellar Wallets Kit for the unbundled page, and in the site as a
 * file of its own (build.ts).
 */
import { StellarWalletsKit } from '@creit.tech/stellar-wallets-kit/sdk';
import { defaultModules } from '@creit.tech/stellar-wallets-kit/modules/utils';
import { SwkAppDarkTheme } from '@creit.tech/stellar-wallets-kit/types';

let started = false;

/**
 * The kit writes the connected address, the chosen wallet and the wallets used
 * before to localStorage. GAUDY never reads them back (a buyer connects on
 * every visit), so they go as soon as the kit has written them; the kit keeps
 * its state in memory. Privacy says so.
 */
function forget() {
  try {
    for (const key of Object.keys(localStorage)) if (key.startsWith('@StellarWalletsKit/')) localStorage.removeItem(key);
  } catch {}
}

function start(networkPassphrase) {
  if (started) return;
  StellarWalletsKit.init({
    modules: defaultModules(),
    network: networkPassphrase,
    theme: {
      ...SwkAppDarkTheme,
      background: '#050604',
      'background-secondary': '#10140B',
      'foreground-strong': '#EEF3E2',
      foreground: '#EEF3E2',
      'foreground-secondary': '#7C886F',
      primary: '#C6FF1A',
      'primary-foreground': '#050604',
      border: '#2A3320',
      danger: '#FF5A1F',
      'border-radius': '0',
      'font-family': "'Anonymous Pro', ui-monospace, Menlo, monospace",
    },
  });
  started = true;
  forget();
}

/** Opens the kit's wallet picker; resolves to the chosen G address. */
export async function connect(networkPassphrase) {
  start(networkPassphrase);
  try {
    const { address } = await StellarWalletsKit.authModal();
    return address;
  } finally {
    forget();
  }
}

/** Has the connected wallet sign `xdr`; resolves to the signed envelope. */
export async function sign(xdr, { networkPassphrase, address }) {
  start(networkPassphrase);
  try {
    const { signedTxXdr } = await StellarWalletsKit.signTransaction(xdr, { networkPassphrase, address });
    return signedTxXdr;
  } finally {
    forget();
  }
}

/**
 * Has the connected wallet sign a Soroban authorization's preimage (base64),
 * for the campaign's name; resolves to the signature as the wallet gives it.
 * Throws when the wallet cannot or will not: the sale then goes on without it.
 */
export async function signAuthEntry(preimage, { networkPassphrase, address }) {
  start(networkPassphrase);
  try {
    const { signedAuthEntry } = await StellarWalletsKit.signAuthEntry(preimage, { networkPassphrase, address });
    const signature = text(signedAuthEntry);
    if (typeof signedAuthEntry !== 'string') console.info('The wallet signed the name as', Object.prototype.toString.call(signedAuthEntry), signedAuthEntry?.length);
    if (!signature) throw new Error('The wallet gave no signature.');
    return signature;
  } finally {
    forget();
  }
}

/** A signature as text: wallets give base64, or bytes (a Buffer that crossed a message comes as `{ data }`). */
function text(signature) {
  if (typeof signature === 'string') return signature;
  const bytes = signature?.data ?? signature;
  if (!bytes || typeof bytes.length !== 'number' || bytes.length !== 64) return '';
  return btoa(String.fromCharCode(...Uint8Array.from(bytes)));
}

export async function disconnect() {
  if (started) await StellarWalletsKit.disconnect();
  forget();
}
