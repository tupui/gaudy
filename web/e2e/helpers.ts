// What the specs share: the build's own network settings, a throwaway testnet
// wallet behind a stub of the wallet kit, and the few steps every flow takes.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { devices, expect, type BrowserContext, type Page } from '@playwright/test';
import { Address, Keypair, StrKey, TransactionBuilder, hash, xdr } from '@stellar/stellar-sdk';

import { initSync, site as siteOf } from '../pkg/gaudy.js';

// Hosts, PAY_TO and passphrase come from the module the page runs, as in scripts/smoke.ts.
initSync({ module: readFileSync(fileURLToPath(new URL('../pkg/gaudy_bg.wasm', import.meta.url))) });
export const site = siteOf();
if (site.network !== 'testnet') throw new Error(`the e2e suite buys on testnet, web/pkg is built for ${site.network}`);

/** A wallet the test process holds: the stub kit connects it, and every sign lands here. */
export class Wallet {
  keys = Keypair.random();
  signs = 0;
  /** Authorizations signed: a name's consent. */
  authSigns = 0;
  /** Why it refuses to sign the next time, if it does. */
  refusal = '';

  get address() {
    return this.keys.publicKey();
  }

  sign(unsigned: string) {
    const { refusal } = this;
    this.refusal = '';
    if (refusal) throw new Error(refusal);
    this.signs++;
    const tx = TransactionBuilder.fromXDR(unsigned, site.passphrase);
    tx.sign(this.keys);
    return tx.toEnvelope().toXDR('base64');
  }

  /** What the wallet kit's signAuthEntry gives: the signature of the preimage's hash, in base64. */
  signAuth(preimage: string) {
    const { refusal } = this;
    this.refusal = '';
    if (refusal) throw new Error(refusal);
    this.authSigns++;
    // sign gives a Uint8Array, whose toString ignores 'base64'.
    return Buffer.from(this.keys.sign(hash(Buffer.from(preimage, 'base64')))).toString('base64');
  }

  async fund() {
    const response = await fetch(`https://friendbot.stellar.org?addr=${this.address}`, { signal: AbortSignal.timeout(30_000) });
    if (!response.ok) throw new Error(`friendbot would not fund ${this.address}: HTTP ${response.status}`);
  }
}

/**
 * Serves a stub in place of the wallet kit (web/wallet.js, built or as the
 * unbundled page loads it) on every tab of `context`, with the same four
 * exports, and stubs window.print to count its calls and navigator.share to
 * keep what it was given.
 *
 * It signs as a wallet that opens a window does (xBull, Albedo, GHOSTSIG): a
 * browser lets the page open one only while it handles a press, Safari in the
 * press's own task, and one per press (playwright.config.ts leaves Chromium's
 * popup blocker on). On a phone it covers the page, which rests meanwhile.
 */
export async function stubKit(context: BrowserContext, wallet: Wallet) {
  await context.exposeFunction('e2eSign', (unsigned: string) => wallet.sign(unsigned));
  await context.exposeFunction('e2eSignAuth', (preimage: string) => wallet.signAuth(preimage));
  await context.route(/\/(dist\/wallet|wallet-[^/]+)\.js$/, (route) =>
    route.fulfill({
      contentType: 'text/javascript',
      body: `let pressed = false;
addEventListener('click', () => { pressed = true; setTimeout(() => { pressed = false; }); }, true);
function cover(hidden) {
  Object.defineProperty(document, 'hidden', { value: hidden, configurable: true });
  document.dispatchEvent(new Event('visibilitychange'));
}
async function inWindow(sign) {
  const wallet = pressed && window.open('', '', 'popup,width=420,height=680');
  if (!wallet) throw new Error('The browser blocked the wallet window.');
  cover(true);
  try { return await sign(); } finally { wallet.close(); cover(false); }
}
export async function connect() { return ${JSON.stringify(wallet.address)}; }
export async function sign(xdr) { return inWindow(() => window.e2eSign(xdr)); }
export async function signAuthEntry(preimage) { return inWindow(() => window.e2eSignAuth(preimage)); }
export async function disconnect() {}`,
    }),
  );
  await context.addInitScript(() => {
    window.print = () => {
      (window as any).e2ePrints = ((window as any).e2ePrints ?? 0) + 1;
    };
    Object.defineProperty(navigator, 'share', { value: async ({ text }: ShareData) => { (window as any).e2eShared = text; } });
  });
}

/** The smallest phone a sale has to fit: an iPhone SE, under Safari's bars. */
export const PHONE = { viewport: { width: 375, height: 553 }, userAgent: devices['iPhone SE'].userAgent, isMobile: true, hasTouch: true };

/** Nothing inside `selector` sticks out of it or has to be scrolled to. */
export async function expectFits(page: Page, selector: string) {
  await expect
    .poll(() => page.locator(selector).evaluate((n) => [n.scrollWidth - n.clientWidth, n.scrollHeight - n.clientHeight]))
    .toEqual([0, 0]);
}

/** The page on testnet, where the stories buy. */
export const TESTNET = '/?network=testnet';

/** Loads the page on testnet, with more of a `query` if any, and leaves the splash for the drop. */
export async function enter(page: Page, query = '') {
  await page.goto(`${TESTNET}${query}`);
  await page.getByRole('button', { name: 'ENTER' }).click();
  await expect(page.locator('.splash')).toHaveCount(0);
}

/** The placements of a word the page offers, in order. */
export const AT = { top: 0, second: 1, end: 2 };

/**
 * Hunts `word` at a placement and opens the first find's card. The find costs
 * at least what its chip said, as it may show a pricier word too, and its
 * card says what it costs. Returns the find's address.
 */
export async function huntAndGrab(page: Page, word: string, at = AT.top) {
  await page.locator('#word').fill(word);
  const chip = page.locator('#chips .chip').nth(at);
  const quoted = (await chip.locator('b').textContent())!;
  await chip.click();
  const found = page.locator('#found-addr');
  await expect(found).toHaveAttribute('data-address', /.{56}/, { timeout: 30_000 });
  const address = (await found.getAttribute('data-address'))!;
  // No worker says it stopped, as one given a hunt of the other kind would.
  await expect(page.locator('#feed-down')).toBeHidden();
  const price = (await page.locator('#found-price').textContent())!;
  expect(stroops(price)).toBeGreaterThanOrEqual(stroops(quoted));
  await page.locator('#found-grab').click();
  await expect(page.locator('#price .amount')).toHaveText(`${price}XLM`);
  return address;
}

/** Presses BUY NOW, which first asks for the consent, then ticks it: the card makes the sale ready. */
export async function consent(page: Page) {
  const act = page.locator('#act');
  // A campaign's card first waits for its server, for as long as the page does (net/campaign.js).
  await expect(act).toHaveText('BUY NOW', { timeout: 15_000 });
  await expect(act).toHaveAttribute('aria-disabled', 'true');
  // aria-disabled, not disabled: a user can press it, which Playwright only does when forced.
  await act.click({ force: true });
  await expect(page.locator('#consent-box')).toBeFocused();
  await page.locator('#consent-box').check();
}

/** Consents and buys: a press signs the name, when one comes with the address, and the next one pays. */
export async function consentAndBuy(page: Page) {
  await consent(page);
  const act = page.locator('#act');
  await expect(act).toHaveText(/^(SIGN THE NAME|BUY NOW)$/, { timeout: 20_000 });
  if ((await act.textContent()) === 'SIGN THE NAME') {
    await act.click();
    await expect(act).toHaveText('BUY NOW', { timeout: 20_000 });
  }
  await act.click();
}

/** Closes a salt's card once it was up long enough to be read: its record goes with it. */
export async function closeSalt(page: Page) {
  await page.waitForTimeout(1_100);
  await page.locator('#stage-back').click();
}

/** The value of a `<dt>term</dt><dd>…</dd>` line in the list `dl` (#yours, #rc-lines). */
export function line(page: Page, dl: string, term: string) {
  return page.locator(`${dl} > div`).filter({ has: page.locator('dt', { hasText: new RegExp(`^${term}$`) }) }).locator('dd');
}

/** The account is the buyer's alone: the wallet its only signer, the master key at 0, below every threshold. */
export async function expectOwned(address: string, buyer: Wallet) {
  const account = await horizon(`/accounts/${address}`);
  expect(account.signers.filter((s: any) => s.weight > 0)).toEqual([expect.objectContaining({ key: buyer.address, weight: 1 })]);
  expect(account.signers.find((s: any) => s.key === address)?.weight).toBe(0);
  expect(account.thresholds).toEqual({ low_threshold: 1, med_threshold: 1, high_threshold: 1 });
}

/** An address as the page shortens it. */
export const short = (a: string) => `${a.slice(0, 4)}…${a.slice(-4)}`;

/** Stroops of a decimal XLM amount such as "30" or "25.5000000", exactly. */
export function stroops(amount: string) {
  const [whole, frac = ''] = amount.split('.');
  return Number(whole) * 1e7 + Number(frac.padEnd(7, '0').slice(0, 7));
}

/** A Horizon resource, polled until Horizon has ingested it. */
export async function horizon(path: string) {
  let body: any;
  await expect
    .poll(
      async () => {
        const response = await fetch(`${site.horizon}${path}`);
        if (response.ok) body = await response.json();
        return response.status;
      },
      { timeout: 30_000, intervals: [500, 1000] },
    )
    .toBe(200);
  return body;
}

/** The contract id `deployer` gets with `salt` (hex), computed by stellar-sdk as in scripts/smoke.ts. */
export function contractId(deployer: string, salt: string) {
  const preimage = xdr.HashIdPreimage.envelopeTypeContractId(
    new xdr.HashIdPreimageContractId({
      networkId: hash(Buffer.from(site.passphrase)),
      contractIdPreimage: xdr.ContractIdPreimage.contractIdPreimageFromAddress(
        new xdr.ContractIdPreimageFromAddress({
          address: Address.fromString(deployer).toScAddress(),
          salt: Buffer.from(salt, 'hex'),
        }),
      ),
    }),
  );
  return StrKey.encodeContract(hash(preimage.toXDR()));
}
