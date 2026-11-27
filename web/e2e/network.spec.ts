// Network discipline: the drop grinds without calling the network, and with
// every RPC down a sale stops before the wallet is asked to sign.

import { expect, test } from '@playwright/test';
import { Wallet, consentAndBuy, enter, site, stubKit } from './helpers';

test('no call leaves the page before a grab', async ({ page, context }) => {
  // Every request of the context, the grind workers' included.
  const requests: string[] = [];
  context.on('request', (request) => requests.push(request.url()));
  await enter(page);
  await expect(page.locator('#feed .hit').first()).toBeVisible({ timeout: 10_000 });

  // The rule holds over time: the feed runs for 3 s with nothing clicked.
  await page.waitForTimeout(3_000);

  // The listener saw the page load its module, so an empty list means something.
  expect(requests.some((url) => url.endsWith('/pkg/gaudy_bg.wasm'))).toBe(true);
  // No RPC, Horizon or Kraken host, nor any other: everything stays on localhost.
  const origin = new URL(page.url()).origin;
  expect(requests.filter((url) => /^https?:/.test(url) && new URL(url).origin !== origin)).toEqual([]);
});

test('every RPC down: an error stamp and nothing signed', async ({ page, context }) => {
  // Never funded: the chain is never reached.
  const wallet = new Wallet();
  await stubKit(context, wallet);
  const rpc = new Set(site.rpc.map((url: string) => new URL(url).origin));
  let refused = 0;
  await context.route(
    (url) => rpc.has(url.origin),
    (route) => {
      refused++;
      return route.abort();
    },
  );

  // Pause the feed and grab a row.
  await enter(page);
  const row = page.locator('#feed .hit').first();
  await expect(row).toBeVisible({ timeout: 10_000 });
  await page.locator('#pause').click();
  await row.click();

  await page.locator('#act').click();
  await consentAndBuy(page);

  await expect(page.locator('#stamp')).toHaveText('NO SIGNAL', { timeout: 30_000 });
  await expect(page.locator('#stamp')).toHaveClass(/is-loss/);
  expect(refused).toBeGreaterThan(0);
  expect(wallet.signs).toBe(0);
});
