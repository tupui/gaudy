// Every screen of the design canvas, brought up in the built site on testnet
// against the deployed campaign server: a hunt, a G and a C sale with a stub
// wallet, the sales that stop, YOURS, the gallery and Help. Each goes to
// design-out/shots/<board>.png, as it looks on mainnet, without the TESTNET strip.

import { readFileSync } from 'node:fs';
import { expect, test, type BrowserContext, type Page } from '@playwright/test';

import { campaign as campaignOf, tokenKey } from '../../pkg/gaudy.js';
import { AT, TESTNET, Wallet, consent, enter, stubKit } from '../helpers';
import { BOARDS } from './screens';

const campaign = campaignOf() as { supply: number; end: string } | null;
if (!campaign) throw new Error('the canvas shows the page with its campaign, and this build has none');

test.describe.configure({ mode: 'serial' });

const buyer = new Wallet();
const stranger = new Wallet();
const sold = { G: '', C: '' };

const DESKTOP = { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 };
const PHONE = { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true };
test.use(DESKTOP);

test.beforeAll(() => Promise.all([buyer.fund(), stranger.fund()]));

const names = new Set(BOARDS.map((b) => b.name));

/** The page as it is now, or all of `whole` when it scrolls, or the full page, saved as board `name`. */
async function shot(page: Page, name: string, whole?: string | { fullPage: true }) {
  if (!names.has(name)) throw new Error(`no board is called ${name}`);
  const root = page.locator('html');
  await root.evaluate((d) => { d.dataset.network = 'mainnet'; });
  const view = page.viewportSize()!;
  if (typeof whole === 'string') {
    const height = await page.locator(whole).evaluate((n) => Math.max(n.scrollHeight, document.documentElement.clientHeight));
    await page.setViewportSize({ width: view.width, height });
  }
  // Stamps slam, drips run and pictures load.
  await page.waitForTimeout(2_500);
  await page.screenshot({ path: `design-out/shots/${name}.png`, fullPage: typeof whole === 'object' });
  if (typeof whole === 'string') await page.setViewportSize(view);
  await root.evaluate((d) => { d.dataset.network = 'testnet'; });
}

/** The words this run may hunt: cool and legendary ones of four letters, in no order. A G or C could stand for the address's own. */
const words = ['cool', 'legendary']
  .flatMap((list) => readFileSync(new URL(`../../../words/${list}.txt`, import.meta.url), 'utf8').split('\n'))
  .filter((w) => /^[ABD-FH-Z][A-Z]{3}$/.test(w))
  .sort(() => Math.random() - 0.5);

/** Hunts words until one is free on testnet, where each sells once too, and shows its first finds. */
async function hunt(page: Page, kind: 'G' | 'C' = 'G') {
  await page.locator(`.mode [data-mode="${kind}"]`).click();
  for (;;) {
    const word = words.pop();
    if (!word) throw new Error('every word is taken on testnet');
    await page.locator('#word').fill('');
    await page.locator('#word').fill(word);
    await page.locator('#chips .chip').nth(AT.top).click();
    await page.waitForTimeout(6_000);
    if (/taken/.test((await page.locator('#hunt-msg').textContent())!)) continue;
    await expect(page.locator('#found-addr')).toHaveAttribute('data-address', /.{56}/, { timeout: 60_000 });
    await expect(page.locator('#found-art')).toBeVisible({ timeout: 15_000 });
    return word;
  }
}

/** Opens the current find's card, once its NFT and its name are known. */
async function grab(page: Page) {
  await page.locator('#found-grab').click();
  await expect(page.locator('#nft-art')).toBeVisible();
  await expect(page.locator('#nft-state span', { hasText: /^(NAME|NO NAME:) / })).toBeVisible({ timeout: 15_000 });
  await expect(page.locator('#price .eur')).toHaveText(/€/, { timeout: 15_000 });
}

/** The card's CONNECT, unless the wallet already is, then what the campaign's server says of it. */
async function connect(page: Page) {
  const act = page.locator('#act');
  await expect(act).toHaveText(/^(CONNECT|BUY NOW)$/, { timeout: 20_000 });
  if ((await act.textContent()) === 'CONNECT') await act.click();
  await expect(page.locator('#nft-state')).toContainText('LEFT', { timeout: 20_000 });
  await expect(act).toHaveText('BUY NOW', { timeout: 20_000 });
}

/** Consent ticked and the name signed: the next press pays. */
async function ready(page: Page) {
  await consent(page);
  const act = page.locator('#act');
  await expect(act).toHaveText(/^(SIGN THE NAME|BUY NOW)$/, { timeout: 20_000 });
  if ((await act.textContent()) === 'SIGN THE NAME') await act.click();
  await expect(act).toHaveText('BUY NOW', { timeout: 20_000 });
}

async function delivered(page: Page) {
  await expect(page.locator('#stamp')).toHaveText('YOURS', { timeout: 60_000 });
  await expect(page.locator('#nft-state')).toContainText(/NFT #\d+ DELIVERED/, { timeout: 180_000 });
}

/** A page of its own on a phone, with the same wallet. */
async function onPhone(context: BrowserContext, wallet: Wallet, run: (page: Page) => Promise<void>) {
  const phone = await context.browser()!.newContext({ ...PHONE, baseURL: test.info().project.use.baseURL, serviceWorkers: 'block' });
  await stubKit(phone, wallet);
  await run(await phone.newPage());
  await phone.close();
}

test('arrive', async ({ page, context }) => {
  const splash = async (p: Page) => {
    await p.goto(TESTNET);
    await expect(p.getByRole('button', { name: 'ENTER' })).toBeVisible();
    // The painter melts once, on load.
    await p.waitForTimeout(20_000);
  };
  await splash(page);
  await shot(page, 'Splash');
  await onPhone(context, stranger, async (phone) => {
    await splash(phone);
    await shot(phone, 'SplashPhone');
  });

  // The chain says the last NFT is out: the first one's entry, under the last one's key.
  const [first, last] = [0, campaign!.supply - 1].map((id) => Buffer.from(tokenKey(id)));
  await page.route(/rpc|soroban/, async (route) => {
    const body = route.request().postData();
    if (!body?.includes(last!.toString('base64'))) return route.continue();
    const response = await route.fetch({ postData: body.replace(last!.toString('base64'), first!.toString('base64')) });
    const json = await response.json();
    const entry = Buffer.from(json.result.entries[0].xdr, 'base64');
    last!.copy(entry, entry.indexOf(first!.subarray(40)), 40);
    json.result.entries[0].xdr = entry.toString('base64');
    return route.fulfill({ response, json });
  });
  await page.goto(TESTNET);
  await expect(page.locator('.splash-line')).toHaveText(campaign!.end, { timeout: 15_000 });
  await page.waitForTimeout(20_000);
  await shot(page, 'SplashEnd');
});

// The picture a shared link shows, as it ships: assets/card.png.
test('the social card', async ({ page }) => {
  await page.setViewportSize({ width: 1200, height: 630 });
  await page.goto('/?card');
  await expect(page.locator('.is-molten .splash-member').first()).toBeVisible({ timeout: 15_000 });
  await shot(page, 'SocialCard');
  await page.screenshot({ path: '../assets/card.png', scale: 'css' });
});

test('find an address, and what cannot be bought', async ({ page, context }) => {
  await stubKit(context, stranger);
  await enter(page);
  await page.waitForTimeout(12_000);
  await shot(page, 'Feed');
  await page.locator('#word').fill('DRIPPING');
  await shot(page, 'HuntPlaces');
  await page.locator('#chips .chip').first().click();
  await expect(page.locator('#hunting')).toBeVisible();
  await shot(page, 'HuntRunning');
  await page.locator('#hunt-stop').click();

  // YOURS without a wallet, then with one that bought nothing.
  await page.locator('.nav [data-to="yours"]').click();
  await shot(page, 'YoursNoWallet');
  await page.locator('#yours-connect').click();
  await expect(page.locator('#yours-msg')).toContainText('Nothing bought', { timeout: 20_000 });
  await page.locator('#connect').click();
  await expect(page.locator('#disconnect')).toBeVisible();
  await shot(page, 'YoursEmpty');
  await page.locator('#disconnect').click();
  await expect(page.locator('#connect')).toHaveText('CONNECT');
  await page.locator('.nav [data-to="feed"]').click();

  // Refused in the wallet, then the network goes silent, then the wallet is short of XLM.
  await hunt(page);
  await grab(page);
  await connect(page);
  await ready(page);
  stranger.refusal = 'The user rejected this request.';
  await page.locator('#act').click();
  await expect(page.locator('#status')).toContainText('Not signed');
  await shot(page, 'Refused');
  await page.locator('#stage-back').click();

  const silent = (route: any) => route.abort();
  await hunt(page);
  await grab(page);
  await connect(page);
  await page.route(/rpc|soroban/, silent);
  await consent(page);
  await expect(page.locator('#stamp')).toHaveText('NO SIGNAL', { timeout: 60_000 });
  await shot(page, 'NoSignal');
  await page.unroute(/rpc|soroban/, silent);
});

test('buy a G account', async ({ page, context }) => {
  await stubKit(context, buyer);
  await enter(page);
  sold.G = await hunt(page);
  await shot(page, 'HuntFound');
  await grab(page);
  await shot(page, 'Card');
  await connect(page);
  await shot(page, 'CardWallet');
  await consent(page);
  await expect(page.locator('#act')).toHaveText('SIGN THE NAME', { timeout: 20_000 });
  await shot(page, 'CardName');
  await page.locator('#act').click();
  await expect(page.locator('#act')).toHaveText('BUY NOW', { timeout: 20_000 });
  await shot(page, 'CardReady');
  // The payment goes out, and the chain's word on it waits for the picture.
  let answer = () => {};
  const waiting = new Promise<void>((resolve) => { answer = resolve; });
  await page.route(/rpc|soroban/, async (route) => {
    if (route.request().postData()?.includes('"getTransaction"')) await waiting;
    await route.continue();
  });
  await page.locator('#act').click();
  await expect(page.locator('#act')).toHaveText(/SENDING/, { timeout: 30_000 });
  await shot(page, 'CardSending');
  answer();
  await delivered(page);
  await shot(page, 'Bought');

  // Another visitor hunts the word that just sold.
  const late = await context.newPage();
  await enter(late);
  await late.locator('#word').fill(sold.G);
  await late.locator('#chips .chip').nth(AT.second).click();
  await expect(late.locator('#hunt-msg')).toContainText('taken', { timeout: 20_000 });
  await shot(late, 'HuntTaken');
});

test('buy a C contract, and come back to both', async ({ page, context }) => {
  await stubKit(context, buyer);
  await enter(page);
  sold.C = await hunt(page, 'C');
  await grab(page);
  await connect(page);
  await shot(page, 'CardContract');
  await ready(page);
  await page.locator('#act').click();
  await delivered(page);
  await shot(page, 'BoughtContract');
  await page.locator('#stage-back').click();

  await page.locator('.nav [data-to="yours"]').click();
  await expect(page.locator('#yours-list .tile')).toHaveCount(2, { timeout: 20_000 });
  await shot(page, 'Yours');
  await page.locator('#yours-list .tile', { hasText: sold.G }).click();
  await shot(page, 'YoursCard');
  await page.locator('#stage-back').click();
});

test('look around the gallery, and get help', async ({ page }) => {
  await enter(page);
  await page.locator('.nav [data-to="gallery"]').click();
  await expect(page.locator('#gallery-list .tile').nth(2)).toBeVisible({ timeout: 20_000 });
  await shot(page, 'Gallery');
  await page.locator('#gallery-lore').click();
  // The whole way down in one picture, each stop painted as it is passed. It is
  // sized by the window, so the window stays and the page grows.
  for (const stop of await page.locator('#descent .stop').all()) {
    await stop.scrollIntoViewIfNeeded();
    await page.waitForTimeout(300);
  }
  const lore = page.locator('#lore');
  await lore.evaluate((n) => n.scrollTo(0, 0));
  await lore.evaluate((n) => Object.assign(n.style, { position: 'absolute', inset: '0 0 auto', height: 'auto', overflow: 'visible' }));
  await shot(page, 'Lore', { fullPage: true });
  await lore.evaluate((n) => Object.assign(n.style, { position: '', inset: '', height: '', overflow: '' }));
  await page.locator('#lore-back').click();
  await page.locator('#gallery-crews .crew').first().click();
  await shot(page, 'GalleryFilter');
  await page.locator('#gallery-list .tile', { hasText: sold.G }).click();
  await shot(page, 'GalleryCard');
  await page.locator('#stage-back').click();
  await page.locator('#nav-help').click();
  await shot(page, 'Help', '#help');
});

test('on a phone', async ({ context }) => {
  await onPhone(context, buyer, async (page) => {
    await enter(page);
    await page.waitForTimeout(12_000);
    await shot(page, 'FeedPhone');
    await page.locator('#word').fill('DRIPPING');
    await shot(page, 'HuntPlacesPhone');
    await hunt(page);
    await shot(page, 'HuntFoundPhone');
    await grab(page);
    await connect(page);
    await shot(page, 'CardPhone');
    await page.locator('#stage-back').click();
    await page.locator('.nav [data-to="yours"]').click();
    await expect(page.locator('#yours-list .tile')).toHaveCount(2, { timeout: 20_000 });
    await shot(page, 'YoursPhone');
    await page.locator('#yours-list .tile', { hasText: sold.G }).click();
    await shot(page, 'BoughtPhone');
    await page.locator('#print').click();
    await expect(page.locator('#rc-lines')).toContainText('#', { timeout: 30_000 });
    await shot(page, 'ReceiptPhone');
    await page.locator('#receipt-back').click();
    await page.locator('#stage-back').click();
    await page.locator('.nav [data-to="gallery"]').click();
    await expect(page.locator('#gallery-list .tile').nth(2)).toBeVisible({ timeout: 20_000 });
    await shot(page, 'GalleryPhone');
    await page.locator('#nav-help').click();
    await shot(page, 'HelpPhone', '#help');
  });
});
