// A buyer on testnet with one friendbot wallet: a G account and a C salt, each
// found by its start and then by its end, bought through the page, the last
// two on a small phone, then all four in YOURS, and a receipt, on a
// phone and off one. No GPU here: Playwright's headless
// shell has none, so the CPU workers find everything (gpu.spec.ts has one).
// The tests run in order: each sale moves the wallet's sequence number.

// It is the shop without a campaign: `make e2e` builds it so.
// A build that runs one sells through its campaign (campaign.spec.ts).

import { expect, test } from '@playwright/test';

import { campaign } from '../pkg/gaudy.js';
import { AT, PHONE, Wallet, closeSalt, consent, consentAndBuy, contractId, enter, expectFits, expectOwned, horizon, huntAndGrab, line, short, site, stroops, stubKit } from './helpers';

test.skip(!!campaign(), 'a campaign runs in this build: its sales are campaign.spec.ts');
test.describe.configure({ mode: 'serial' });

const buyer = new Wallet();
const bought = { g: '', c: '' };

// Friendbot takes seconds: it funds the wallet while the first page loads and
// hunts, and each sale awaits it before BUY NOW.
let funded: Promise<void>;
test.beforeAll(() => {
  funded = buyer.fund();
  funded.catch(() => {});
});

test.beforeEach(async ({ context }) => {
  await stubKit(context, buyer);
});

test('buy a G account', async ({ page }) => {
  await enter(page);
  // The feed rains rows within a few seconds.
  await expect(page.locator('#feed .hit').first()).toBeVisible({ timeout: 10_000 });

  const address = await huntAndGrab(page, 'DEGEN');
  expect(address).toMatch(/^GDEGEN/);

  // The card's CONNECT goes through the stub wallet.
  await expect(page.locator('#act')).toHaveText('CONNECT');
  await page.locator('#act').click();
  await expect(page.locator('#stage-wallet')).toHaveText(`WALLET ${short(buyer.address)}`);

  // The price shown: the XLM amount, the EUR beside it once its rate is in.
  await expect(page.locator('#price .eur')).toHaveText(/^≈ €\d+\.\d{2}$/, { timeout: 15_000 });
  const shown = await page.locator('#price .amount').textContent();
  const price = stroops(shown!.match(/^([\d.]+)\s*XLM/)![1]);

  // Refused in the wallet, the sale can be tried again.
  await funded;
  buyer.refusal = 'The user rejected this request.';
  await consentAndBuy(page);
  await expect(page.locator('#status')).toHaveText('Not signed: The user rejected this request.', { timeout: 15_000 });
  expect(buyer.signs).toBe(0);
  await page.locator('#act').click();
  await expect(page.locator('#stamp')).toHaveText('YOURS', { timeout: 30_000 });

  await expectOwned(address, buyer);

  // PAY_TO was paid the price shown, in the transaction the card links to.
  const tx = (await page.locator('#tx').getAttribute('href'))!.split('/tx/')[1];
  const ops = await horizon(`/transactions/${tx}/operations`);
  const paid = ops._embedded.records.filter((op: any) => op.type === 'payment' && op.to === site.payTo);
  expect(paid.map((op: any) => stroops(op.amount))).toEqual([price]);

  // The card opens the account on Skychart with its words, all of it after the #.
  const watch = new URL((await page.locator('#watch').getAttribute('href'))!);
  expect(watch.origin + watch.pathname + watch.search).toBe('https://skychart.dev/');
  const link = new URLSearchParams(watch.hash.slice(1));
  expect(link.getAll('add')).toEqual([address]);
  expect(link.getAll('word')).toContain('DEGEN');
  for (const word of link.getAll('word')) expect(address).toContain(word);

  bought.g = address;
});

test.describe('on a small phone', () => {
  test.use(PHONE);

  test('buy a G account by its end', async ({ page }) => {
    await enter(page);
    await page.locator('#connect').click();
    await expect(page.locator('#connect')).toHaveText(short(buyer.address));
    const address = await huntAndGrab(page, 'QZ7A', AT.end);
    expect(address).toMatch(/^G.*QZ7A$/);
    await expectFits(page, '#stage');
    await funded;
    // Minutes later, the wallet is not asked to sign an offer about to expire:
    // the press makes a new one, and the next opens the wallet.
    await consent(page);
    const act = page.locator('#act');
    await expect(act).toBeEnabled({ timeout: 15_000 });
    await page.evaluate(() => {
      const now = Date.now.bind(Date);
      Date.now = () => now() + 4 * 60_000;
    });
    const { signs } = buyer;
    await act.click();
    await expect(page.locator('#status')).not.toBeEmpty({ timeout: 15_000 });
    expect(buyer.signs).toBe(signs);
    await act.click();
    await expect(page.locator('#stamp')).toHaveText('YOURS', { timeout: 30_000 });
    await expectFits(page, '#stage');
    await expectOwned(address, buyer);
  });

  test('buy a C address by its end, and share its receipt', async ({ page }) => {
    await enter(page);
    await page.locator('#connect').click();
    await expect(page.locator('#connect')).toHaveText(short(buyer.address));
    await page.locator('.mode [data-mode="C"]').click();
    await page.locator('#use-wallet').click();
    const address = await huntAndGrab(page, 'QZ7A', AT.end);
    expect(address).toMatch(/^C.*QZ7A$/);
    await funded;
    await consentAndBuy(page);
    await expect(page.locator('#stamp')).toHaveText('YOURS', { timeout: 30_000 });
    // What was paid for is in view, whatever else needs a scroll.
    await expect(line(page, '#yours', 'SALT')).toBeInViewport({ ratio: 1 });
    const salt = (await line(page, '#yours', 'SALT').textContent())!;
    expect(contractId(buyer.address, salt)).toBe(address);

    // A phone shows the receipt, which goes out on a tap of its own.
    await page.waitForTimeout(1_100);
    await page.locator('#print').click();
    await expect(page.locator('#receipt')).toBeVisible({ timeout: 15_000 });
    await expect(line(page, '#rc-lines', 'Salt')).toHaveText(salt);
    await page.locator('#receipt-out').click();
    const shared = await page.evaluate(() => (window as any).e2eShared);
    expect(shared).toContain(address);
    expect(shared).toContain(salt);
    expect(await page.evaluate(() => (window as any).e2ePrints)).toBeUndefined();

    // FEED is where BACK was: a second tap closes the card, but deletes no salt.
    await page.locator('#receipt-back').click();
    await page.locator('#stage-back').click();
    await expect(page.locator('#stage')).toBeHidden();
    await page.reload();
    await enter(page);
    await expect(line(page, '#yours', 'SALT')).toHaveText(salt, { timeout: 10_000 });
    // Its record goes with its card, or the next page would open on it.
    await closeSalt(page);
  });
});

test('buy a C address', async ({ page }) => {
  await enter(page);
  await page.locator('#connect').click();
  await expect(page.locator('#connect')).toHaveText(short(buyer.address));

  // C, with the wallet as the deployer the salts are ground for.
  await page.locator('.mode [data-mode="C"]').click();
  await page.locator('#use-wallet').click();
  await expect(page.locator('#deployer-msg')).toHaveText(`Grinding for ${short(buyer.address)}.`);

  const address = await huntAndGrab(page, 'DEGEN');
  expect(address).toMatch(/^CDEGEN/);
  await funded;
  await consentAndBuy(page);
  await expect(page.locator('#stamp')).toHaveText('YOURS', { timeout: 30_000 });

  // The salt shown deploys at the bought address (stellar-sdk, not our code).
  await expect(page.locator('#hero')).toHaveAttribute('aria-label', address);
  const salt = (await line(page, '#yours', 'SALT').textContent())!;
  expect(contractId(buyer.address, salt)).toBe(address);

  // Reloaded at YOURS, and closed the moment it shows, before anyone could read it.
  await page.reload();
  await page.getByRole('button', { name: 'ENTER' }).click();
  await page.locator('#stage-back').click();
  // The salt comes back from the browser's own record on the next load.
  await page.reload();
  await enter(page);
  await expect(page.locator('#stamp')).toHaveText('YOURS', { timeout: 10_000 });
  await expect(line(page, '#yours', 'SALT')).toHaveText(salt, { timeout: 10_000 });
  // Closed, the record is done with: the next load opens on the feed.
  await closeSalt(page);
  await page.reload();
  await enter(page);
  await expect(page.locator('#feed .hit').first()).toBeVisible({ timeout: 10_000 });
  await expect(page.locator('#stage')).toBeHidden();

  bought.c = address;
});

test('YOURS lists the sales, and the receipt of one prints in EUR', async ({ page }) => {
  // YOURS reads Horizon, which lags the RPC the sales went through:
  // wait until Horizon holds the four payments to PAY_TO.
  await expect
    .poll(
      async () => {
        const body = await horizon(`/accounts/${buyer.address}/payments?order=desc&limit=20`);
        return body._embedded.records.filter((r: any) => r.type === 'payment' && r.to === site.payTo).length;
      },
      { timeout: 30_000 },
    )
    .toBe(4);

  await enter(page);
  await page.locator('#connect').click();
  await expect(page.locator('#connect')).toHaveText(short(buyer.address));
  await page.locator('.nav [data-to="yours"]').click();

  // One tile a sale, without a picture outside a campaign; a tap opens its card.
  const tiles = page.locator('#yours-list .tile');
  await expect(tiles).toHaveCount(4);
  const open = async (kind: string, address: string) => {
    await tiles.filter({ has: page.locator('.tile-kind', { hasText: kind }) }).filter({ hasText: 'DEGEN' }).click();
    await expect(page.locator('#stamp')).toHaveText('YOURS');
    await expect(page.locator('#hero')).toHaveAttribute('aria-label', address);
  };
  await open('C', bought.c);
  await page.locator('#stage-back').click();
  await open('G', bought.g);

  // Its receipt is priced in EUR, and prints.
  await page.locator('#print').click();
  await expect.poll(() => page.evaluate(() => (window as any).e2ePrints)).toBe(1);
  await expect(line(page, '#rc-lines', 'Account')).toHaveText(bought.g);
  await expect(line(page, '#rc-lines', 'Price')).toHaveText(/ XLM.*\d\.\d{2} EUR$/);
  await expect(line(page, '#rc-lines', 'VAT included')).toHaveText(/ XLM.*\d\.\d{2} EUR$/);
  // Kraken would cover for a broken oracle: a sale this fresh is Reflector's.
  await expect(line(page, '#rc-lines', 'Rate source')).toHaveText(/^Reflector/);

  // The address top right lets the wallet go, and its sales with it.
  await page.locator('#stage-back').click();
  await page.locator('#connect').click();
  await page.locator('#disconnect').click();
  await expect(page.locator('#connect')).toHaveText('CONNECT');
  await expect(tiles).toHaveCount(0);
});
