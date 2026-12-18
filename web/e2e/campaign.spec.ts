// The running campaign through the page, on testnet: a card shows the NFT
// before paying, the wallet signs the name's consent, and the campaign's
// server (make campaign-dev, run on :8645) delivers the token. A build
// without a campaign skips these.

import { expect, test, type Page } from '@playwright/test';

import { campaign as campaignOf } from '../pkg/gaudy.js';
import { AT, Wallet, consentAndBuy, enter, huntAndGrab, short, stubKit } from './helpers';

const campaign = campaignOf() as { supply: number } | null;
test.skip(!campaign, 'no campaign runs in this build');
test.describe.configure({ mode: 'serial', timeout: 240_000 });

const buyer = new Wallet();
let funded: Promise<void>;
test.beforeAll(() => {
  funded = buyer.fund();
  funded.catch(() => {});
});

test.beforeEach(async ({ context }) => {
  await stubKit(context, buyer);
});

/** A word nobody has hunted, so its NFT and its name are free: a letter, then three of the address alphabet. */
function fresh() {
  const [a, ...rest] = crypto.getRandomValues(new Uint8Array(4));
  const letters = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';
  return letters[a! % 26] + rest.map((b) => `${letters}234567`[b % 32]).join('');
}

/**
 * Hunts `word` (a fresh one unless given), opens its find, connects, and waits
 * for the server's answer on the card. Returns the word.
 */
async function openFresh(page: Page, word = fresh()) {
  await huntAndGrab(page, word);
  await expect(page.locator('#nft-art')).toBeVisible();
  await expect(page.locator('#nft-traits')).not.toBeEmpty({ timeout: 15_000 });
  // Before any wallet, the registry says whether its name is free.
  await expect(page.locator('#nft-state span', { hasText: /^(NAME|NO NAME:) / })).toBeVisible({ timeout: 15_000 });
  await page.locator('#act').click();
  await expect(page.locator('#stage-wallet')).toHaveText(`WALLET ${short(buyer.address)}`);
  await expect(page.locator('#nft-state')).toContainText(`OF ${campaign!.supply} LEFT`, { timeout: 20_000 });
  return word;
}

/** The name the card says the sale takes. */
async function shownName(page: Page) {
  const line = page.locator('#nft-state span', { hasText: /^NAME \S+/ });
  await expect(line).toBeVisible();
  return (await line.textContent())!.match(/^NAME (\S+)/)![1];
}

/** Waits for the server's delivery on the card. */
async function delivered(page: Page) {
  await expect(page.locator('#stamp')).toHaveText('YOURS', { timeout: 60_000 });
  await expect(page.locator('#nft-state')).toContainText(/TOKEN #\d+ DELIVERED/, { timeout: 180_000 });
}

/** The member the hunt's current find shows, as pixels, once it is painted for that find. */
async function findsMember(page: Page) {
  const address = (await page.locator('#found-addr').getAttribute('data-address'))!;
  const art = page.locator('#found-art');
  await expect(art).toHaveAttribute('data-address', address, { timeout: 15_000 });
  return { address, pixels: await art.evaluate((c: HTMLCanvasElement) => c.toDataURL()) };
}

test('each find of a hunt shows its own NFT, and the same one when it comes back', async ({ page }) => {
  await enter(page);
  await page.locator('#word').fill(fresh());
  await page.locator('#chips .chip').nth(AT.second).click();
  await expect(page.locator('#found-count')).toHaveText(/^1\/([4-9]|\d\d)/, { timeout: 60_000 });
  // The oldest first: the pager keeps each find where it is while new ones come.
  const seen = [];
  for (let i = 0; i < 4; i++) {
    seen.push(await findsMember(page));
    if (i < 3) await page.locator('#found-next').click();
  }
  // Another address, another draw: four finds of one hunt are not all one NFT.
  expect(new Set(seen.map((m) => m.pixels)).size).toBeGreaterThan(1);
  // The same address, the same draw: back on the first find, its NFT again.
  for (let i = 0; i < 3; i++) await page.locator('#found-prev').click();
  const again = await findsMember(page);
  expect(again.address).toBe(seen[0]!.address);
  expect(again.pixels).toBe(seen[0]!.pixels);
});

test('a campaign G sale delivers the NFT its card showed, with the name it said', async ({ page, context }) => {
  await enter(page);
  const word = await openFresh(page);
  const name = await shownName(page);
  const traits = await page.locator('#nft-traits').textContent();
  await funded;
  await consentAndBuy(page);
  await delivered(page);
  await expect(page.locator('#nft-state')).toContainText(`NAMED ${name}`);
  // The luck the card showed is the token's.
  await expect(page.locator('#nft-traits')).toHaveText(traits!);
  // Its name is taken now: another visitor's card of the word says so before any wallet.
  const other = await context.newPage();
  await enter(other);
  await huntAndGrab(other, word);
  await expect(other.locator('#nft-state span', { hasText: `NO NAME: ${name} IS TAKEN` })).toBeVisible({ timeout: 15_000 });
});

test('a campaign C sale needs no deployer and delivers its NFT, named', async ({ page }) => {
  await enter(page);
  await page.locator('.mode [data-mode="C"]').click();
  // The campaign's contract deploys every C address: no field asks for a deployer.
  await expect(page.locator('#deployer')).toBeHidden();
  await openFresh(page);
  const name = await shownName(page);
  await funded;
  await consentAndBuy(page);
  await delivered(page);
  await expect(page.locator('#nft-state')).toContainText(`NAMED ${name}`);
  // No consent is asked of a C buyer: its placeholder gives it.
  expect(buyer.refusal).toBe('');
});

test('a wallet that will not sign the name buys the address and its NFT without it', async ({ page }) => {
  await enter(page);
  await openFresh(page);
  const signs = buyer.signs;
  buyer.refusal = 'The user rejected this request.';
  await funded;
  await consentAndBuy(page);
  await expect(page.locator('#nft-state')).toContainText('NO NAME: NOT SIGNED', { timeout: 20_000 });
  // Nothing was paid: the sale itself waits for another press.
  expect(buyer.signs).toBe(signs);
  await expect(page.locator('#act')).toHaveText('BUY NOW');
  await page.locator('#act').click();
  await delivered(page);
  await expect(page.locator('#nft-state')).toContainText('NO NAME');
});
