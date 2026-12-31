// The site as it is served: nothing its CSP refuses, no network call while the
// drop grinds, and the real wallet kit. With every RPC down, a sale stops
// before the wallet is asked to sign.

import { expect, test } from '@playwright/test';
import { campaign } from '../pkg/gaudy.js';
import { AT, TESTNET, Wallet, consent, enter, expectFits, site, stubKit } from './helpers';

test('no call leaves the page before a grab', async ({ page, context }) => {
  // Every request of the context, the grind workers' included.
  const requests: string[] = [];
  context.on('request', (request) => requests.push(request.url()));
  const errors: string[] = [];
  page.on('console', (message) => message.type() === 'error' && errors.push(message.text()));
  page.on('pageerror', (error) => errors.push(error.message));
  await enter(page);
  await expect(page.locator('#feed .hit').first()).toBeVisible({ timeout: 10_000 });

  // The rule holds over time: the feed runs for 3 s with nothing clicked.
  await page.waitForTimeout(3_000);

  // The listener saw the page load its module, so an empty list means something.
  expect(requests.some((url) => /\/pkg\/gaudy_bg[^/]*\.wasm$/.test(url))).toBe(true);
  // No RPC, Horizon or Kraken host, nor any other. While a campaign runs, one
  // read alone: whether its last NFT is out.
  const origin = new URL(page.url()).origin;
  const calls = requests.filter((url) => /^https?:/.test(url) && new URL(url).origin !== origin);
  expect(calls).toEqual(campaign() ? [new URL(site.rpc[0]).href] : []);
  expect(errors).toEqual([]);
});

test('the splash rests the grinders on its find, and ENTER sets them going again', async ({ page }) => {
  await page.goto(TESTNET);
  // The splash's poster is the first find, which it can be grabbed by (before, it shows keys being tried); the feed behind it stops there.
  await expect(page.locator('.painter-hit')).toBeEnabled({ timeout: 15_000 });
  await page.waitForTimeout(1_000);
  const rows = page.locator('#feed .hit');
  const resting = await rows.count();
  await page.waitForTimeout(5_000);
  expect(await rows.count()).toBe(resting);
  await page.getByRole('button', { name: 'ENTER' }).click();
  await expect.poll(() => rows.count(), { timeout: 15_000 }).toBeGreaterThan(resting);
});

test('a hidden page rests the grinders, and a hunt goes on once it shows again', async ({ page }) => {
  await enter(page);
  const show = (visible: boolean) =>
    page.evaluate((hidden) => {
      Object.defineProperty(document, 'hidden', { value: hidden, configurable: true });
      document.dispatchEvent(new Event('visibilitychange'));
    }, !visible);
  // Found about once a second, so that the page hides in the middle of its hunt.
  await page.locator('#word').fill('QZ7QZ');
  await page.locator('#chips .chip').nth(AT.second).click();
  const finds = () => page.locator('#hunting-eta b').textContent().then(Number);
  await expect.poll(finds, { timeout: 30_000 }).toBeGreaterThan(0);
  await show(false);
  // What the workers had found reaches the page, the last row as its window of a second ends.
  await page.waitForTimeout(2_000);
  const [rows, found] = [await page.locator('#feed .hit').count(), await finds()];
  expect(found).toBeLessThan(20);
  await page.waitForTimeout(4_000);
  expect([await page.locator('#feed .hit').count(), await finds()]).toEqual([rows, found]);
  await show(true);
  await expect(page.locator('#found-count')).toHaveText(/\/20$/, { timeout: 30_000 });
  await expect.poll(() => page.locator('#feed .hit').count(), { timeout: 10_000 }).toBeGreaterThan(rows);
});

test('the feed holds still under a card, and goes on however the card closes', async ({ page }) => {
  await enter(page);
  const first = page.locator('#feed .hit').first();
  for (const close of [() => page.locator('#stage-back').click(), () => page.keyboard.press('Escape'), () => page.goBack()]) {
    await expect(first).toBeVisible({ timeout: 10_000 });
    await first.click();
    await expect(page.locator('#stage')).toBeVisible();
    // The find of the window it opened in still lands.
    await page.waitForTimeout(1_500);
    const row = await first.textContent();
    await page.waitForTimeout(3_000);
    await expect(first).toHaveText(row!);
    await close();
    await expect(page.locator('#stage')).toBeHidden();
    await expect(first).not.toHaveText(row!, { timeout: 10_000 });
  }
});

test('CONNECT opens the real wallet picker', async ({ page }) => {
  await enter(page);
  await page.locator('#connect').click();
  await expect(page.getByText('Connect Wallet', { exact: true })).toBeVisible({ timeout: 15_000 });
  await expect(page.getByText('xBull', { exact: true })).toBeVisible();
  await expect(page.locator('#connect')).toHaveText('CONNECTING…');
  // Its longest label fits it on the narrowest phone.
  await page.setViewportSize({ width: 320, height: 568 });
  await expectFits(page, '#connect');
});

test('every RPC down: an error stamp and nothing signed', async ({ page, context }) => {
  // Never funded: the chain is never reached.
  const wallet = new Wallet();
  await stubKit(context, wallet);
  const rpc = new Set(site.rpc.map((url: string) => new URL(url).origin));
  let refused = 0;
  let down = true;
  await context.route(
    (url) => rpc.has(url.origin),
    (route) => {
      if (!down) return route.continue();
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
  await consent(page);

  await expect(page.locator('#stamp')).toHaveText('NO SIGNAL', { timeout: 30_000 });
  await expect(page.locator('#stamp')).toHaveClass(/is-loss/);
  expect(refused).toBeGreaterThan(0);

  // Back a moment later, TRY AGAIN asks it at once: this wallet has no account.
  down = false;
  await page.locator('#lost-retry').click();
  await expect(page.locator('#stamp')).toHaveText('NO FUNDS', { timeout: 30_000 });
  expect(wallet.signs).toBe(0);
});

test('a sale that failed keeps its address, though a new release waits to reload the page', async ({ browser }) => {
  test.setTimeout(75_000);
  const wallet = new Wallet();
  const funded = wallet.fund();
  funded.catch(() => {});
  // With the site's service worker, which brings its releases.
  const context = await browser.newContext({ serviceWorkers: 'allow' });
  await stubKit(context, wallet);
  const rpc = new Set(site.rpc.map((url: string) => new URL(url).origin));
  // The wallet's account cannot be read. The ledger can: its failure would hold for a minute (net/cache.js).
  let down = true;
  await context.route(
    (url) => rpc.has(url.origin),
    (route) => (down && route.request().postData()?.includes('getLedgerEntries') ? route.abort() : route.continue()),
  );

  const page = await context.newPage();
  await enter(page);
  await page.waitForFunction(() => !!navigator.serviceWorker.controller);
  await page.locator('#feed .hit').first().click({ timeout: 10_000 });
  const address = (await page.locator('#hero').getAttribute('aria-label'))!;
  // A release is a new worker: the same one under another address is one too.
  await page.evaluate(async () => {
    const taken = new Promise((resolve) => navigator.serviceWorker.addEventListener('controllerchange', resolve, { once: true }));
    await navigator.serviceWorker.register('./sw.js?next');
    await taken;
  });

  // The network does not answer: the card closes, and its address stays to be tried again.
  const act = page.locator('#act');
  await act.click();
  await consent(page);
  await expect(page.locator('#stamp')).toHaveText('NO SIGNAL', { timeout: 30_000 });
  const kept = async () => {
    await page.waitForTimeout(1_500);
    await expect(page.locator('.splash')).toHaveCount(0);
    await expect(page.locator('#found-addr')).toHaveAttribute('data-address', address);
  };
  await page.locator('#lost-back').click();
  await kept();

  // It sells once the network answers, and stays too when the wallet does not sign.
  down = false;
  await funded;
  await page.locator('#found-grab').click();
  await page.locator('#consent-box').check();
  await expect(act).toHaveText(/^(SIGN THE NAME|BUY NOW)$/, { timeout: 30_000 });
  if ((await act.textContent()) === 'SIGN THE NAME') {
    await act.click();
    await expect(act).toHaveText('BUY NOW', { timeout: 20_000 });
  }
  wallet.refusal = 'The user rejected this request.';
  await act.click();
  await expect(page.locator('#status')).toHaveText('Not signed: The user rejected this request.', { timeout: 15_000 });
  await page.locator('#stage-back').click();
  await kept();

  // Dismissed, it holds the release no longer.
  await page.locator('#found-x').click();
  await expect(page.locator('.splash')).toBeVisible({ timeout: 10_000 });
  await context.close();
});
