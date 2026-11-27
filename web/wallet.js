/**
 * The wallet, behind three calls. app.js imports it on the first CONNECT, so
 * the feed never waits on it: as dist/wallet.js, which `bun run build` bundles
 * with the Stellar Wallets Kit for the unbundled page, and in the site as a
 * file of its own (build.ts).
 */
import { StellarWalletsKit } from '@creit.tech/stellar-wallets-kit/sdk';
import { defaultModules } from '@creit.tech/stellar-wallets-kit/modules/utils';
import { SwkAppDarkTheme } from '@creit.tech/stellar-wallets-kit/types';

let started = false;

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
}

/** Opens the kit's wallet picker; resolves to the chosen G address. */
export async function connect(networkPassphrase) {
  start(networkPassphrase);
  const { address } = await StellarWalletsKit.authModal();
  return address;
}

/** Has the connected wallet sign `xdr`; resolves to the signed envelope. */
export async function sign(xdr, { networkPassphrase, address }) {
  start(networkPassphrase);
  const { signedTxXdr } = await StellarWalletsKit.signTransaction(xdr, { networkPassphrase, address });
  return signedTxXdr;
}

export async function disconnect() {
  if (started) await StellarWalletsKit.disconnect();
}
