// A buyer on testnet with one friendbot wallet: a G account and a C salt
// bought through the page, then both on the BOUGHT shelf with a receipt.
// The tests run in order: each sale moves the wallet's sequence number.

import { expect, test } from '@playwright/test';
import { Wallet, consentAndBuy, contractId, enter, horizon, huntAndGrab, line, short, site, stroops, stubKit } from './helpers';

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
  const shown = await page.locator('#price .amount').textContent();
  const price = stroops(shown!.match(/^([\d.]+)\s*XLM/)![1]);

  await funded;
  const download = page.waitForEvent('download', { timeout: 30_000 });
  await consentAndBuy(page);
  await expect(page.locator('#stamp')).toHaveText('YOURS', { timeout: 30_000 });

  // The order confirmation saves itself to the device.
  expect((await download).suggestedFilename()).toMatch(/^gaudy-/);

  // On chain: the wallet is the only signer, with weight 1; the master key weighs 0.
  const account = await horizon(`/accounts/${address}`);
  expect(account.signers.filter((s: any) => s.weight > 0)).toEqual([expect.objectContaining({ key: buyer.address, weight: 1 })]);
  expect(account.signers.find((s: any) => s.key === address)?.weight).toBe(0);

  // PAY_TO was paid the price shown, in the transaction YOURS links to.
  const tx = (await page.locator('#yours a[href*="/tx/"]').getAttribute('href'))!.split('/tx/')[1];
  const ops = await horizon(`/transactions/${tx}/operations`);
  const paid = ops._embedded.records.filter((op: any) => op.type === 'payment' && op.to === site.payTo);
  expect(paid.map((op: any) => stroops(op.amount))).toEqual([price]);

  bought.g = address;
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
  await expect(line(page, '#yours', 'CONTRACT')).toHaveText(address);
  const salt = (await line(page, '#yours', 'SALT').textContent())!;
  expect(contractId(buyer.address, salt)).toBe(address);

  // Reloaded at YOURS: the salt comes back from the browser's own record.
  await page.reload();
  await enter(page);
  await expect(page.locator('#stamp')).toHaveText('YOURS', { timeout: 10_000 });
  await expect(line(page, '#yours', 'SALT')).toHaveText(salt);
  // Closed, the record is done with: the next load opens on the feed.
  await page.locator('#stage-back').click();
  await page.reload();
  await enter(page);
  await expect(page.locator('#feed .hit').first()).toBeVisible({ timeout: 10_000 });
  await expect(page.locator('#stage')).toBeHidden();

  bought.c = address;
});

test('BOUGHT lists both sales and RECEIPT prints in EUR', async ({ page }) => {
  // The shelf reads Horizon, which lags the RPC the sales went through:
  // wait until Horizon holds both payments to PAY_TO.
  await expect
    .poll(
      async () => {
        const body = await horizon(`/accounts/${buyer.address}/payments?order=desc&limit=20`);
        return body._embedded.records.filter((r: any) => r.type === 'payment' && r.to === site.payTo).length;
      },
      { timeout: 30_000 },
    )
    .toBe(2);

  await enter(page);
  // Connected, the wallet chip opens BOUGHT.
  await page.locator('#connect').click();
  await expect(page.locator('#connect')).toHaveText(short(buyer.address));
  await page.locator('#connect').click();

  const rows = page.locator('#shelf-list .shelf-row');
  await expect(rows).toHaveCount(2);
  const g = rows.filter({ hasText: bought.g });
  await expect(g.locator('.shelf-kind')).toHaveText('G');
  await expect(rows.filter({ hasText: bought.c }).locator('.shelf-kind')).toHaveText('C');

  // RECEIPT fills the receipt for its row, priced in EUR, and prints it.
  await g.getByRole('button', { name: 'RECEIPT' }).click();
  await expect.poll(() => page.evaluate(() => (window as any).e2ePrints)).toBe(1);
  await expect(line(page, '#rc-lines', 'Account')).toHaveText(bought.g);
  await expect(line(page, '#rc-lines', 'Price')).toHaveText(/ XLM.*\d\.\d{2} EUR$/);
  await expect(line(page, '#rc-lines', 'VAT included')).toHaveText(/ XLM.*\d\.\d{2} EUR$/);
});
