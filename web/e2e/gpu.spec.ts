// The GPU's finds, sold on testnet. At `?grind=gpu` the page starts no other
// worker, so a find can only be the GPU's: without a real GPU these tests
// fail, they are not skipped. Then a GPU the page must not use: the others
// go on without it.

import { expect, test } from '@playwright/test';
import { AT, Wallet, consentAndBuy, enter, expectOwned, huntAndGrab, short, stubKit } from './helpers';

test.describe.configure({ mode: 'serial' });

const buyer = new Wallet();
let funded: Promise<void>;
test.beforeAll(() => {
  funded = buyer.fund();
  funded.catch(() => {});
});

for (const { where, word, at, shape } of [
  { where: 'start', word: 'DEGEN', at: AT.top, shape: /^GDEGEN/ },
  { where: 'end', word: 'QZ7A', at: AT.end, shape: /^G.*QZ7A$/ },
]) {
  test(`buy a G account the GPU found by its ${where}`, async ({ page, context }) => {
    await stubKit(context, buyer);
    await enter(page, '&grind=gpu');
    await expect(page.locator('html')).toHaveAttribute('data-gpu', 'on', { timeout: 30_000 });
    await page.locator('#connect').click();
    await expect(page.locator('#connect')).toHaveText(short(buyer.address));
    const address = await huntAndGrab(page, word, at);
    expect(address).toMatch(shape);
    await funded;
    await consentAndBuy(page);
    await expect(page.locator('#stamp')).toHaveText('YOURS', { timeout: 30_000 });
    await expectOwned(address, buyer);
  });
}

for (const { what, broken, why } of [
  { what: 'computes wrongly', broken: ['608u', '607u'], why: /failed its probe/ },
  { what: 'skips keys', broken: ['if (!wanted && !tails)', 'if ((!wanted && !tails) || position % 64u == 5u)'], why: /failed its probe/ },
  { what: 'cannot compile the shader', broken: ['@compute', '@computer'], why: /Grinding without the GPU/ },
]) {
  test(`a GPU that ${what} is left out, and the page grinds on`, async ({ page }) => {
    // The shader is in the workers' bundle.
    await page.route(/\/worker-[^/]+\.js$/, async (route) => {
      const response = await route.fetch();
      const source = await response.text();
      expect(source).toContain(broken[0]);
      await route.fulfill({ response, body: source.replaceAll(broken[0], broken[1]) });
    });
    const said = page.waitForEvent('console', { predicate: (m) => why.test(m.text()), timeout: 30_000 });
    await enter(page);
    await said;
    await expect(page.locator('html')).toHaveAttribute('data-gpu', 'off');
    await expect(page.locator('#feed .hit').first()).toBeVisible({ timeout: 10_000 });
  });
}
