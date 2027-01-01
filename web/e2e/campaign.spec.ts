// The running campaign through the page, on testnet: a card shows the NFT
// before paying, the wallet signs the name's consent, and the campaign's
// server (make campaign-dev, run on :8645) delivers the token. A build
// without a campaign skips these.

import { expect, test, type Page, type Route } from '@playwright/test';

import { campaign as campaignOf, tokenKey } from '../pkg/gaudy.js';
import { AT, TESTNET, Wallet, consent, consentAndBuy, enter, horizon, huntAndGrab, line, short, stubKit } from './helpers';

const campaign = campaignOf() as { supply: number; server: string; end: string } | null;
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

/**
 * A word nobody has hunted, so its NFT and its name are free: a letter, then
 * three of the address alphabet.
 */
function fresh() {
  const [a, ...rest] = crypto.getRandomValues(new Uint8Array(4));
  const letters = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';
  return letters[a! % letters.length]! + rest.map((b) => `${letters}234567`[b % 32]).join('');
}

/**
 * Hunts `word` (a fresh one unless given), opens its find, connects, and waits
 * for the server's answer on the card. Returns the word.
 */
async function openFresh(page: Page, word = fresh(), wallet = buyer) {
  await huntAndGrab(page, word);
  await expect(page.locator('#nft-art')).toBeVisible();
  await expect(page.locator('#nft-traits')).not.toBeEmpty({ timeout: 15_000 });
  // Before any wallet, the registry says whether its name is free.
  await expect(page.locator('#nft-state span', { hasText: /^(NAME|NO NAME:) / })).toBeVisible({ timeout: 15_000 });
  await page.locator('#act').click();
  await expect(page.locator('#stage-wallet')).toHaveText(`WALLET ${short(wallet.address)}`);
  await expect(page.locator('#nft-state')).toContainText(`OF ${campaign!.supply.toLocaleString('en-US')} LEFT`, { timeout: 20_000 });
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
  await expect(page.locator('#nft-state')).toContainText(/NFT #\d+ DELIVERED/, { timeout: 180_000 });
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
  // Back out of its card, and out of Help over it: the finds are still there.
  await page.locator('#found-grab').click();
  await page.locator('#stage-help').click();
  await page.goBack();
  await expect(page.locator('#help')).toBeHidden();
  await expect(page.locator('#stage')).toBeVisible();
  await page.goBack();
  await expect(page.locator('#stage')).toBeHidden();
  expect((await findsMember(page)).address).toBe(seen[0]!.address);
});

test('a wallet short of XLM is told what it takes and what it has, and is asked for nothing', async ({ page }) => {
  await funded;
  // The chain's answer for the buyer's account, with 2 XLM on it.
  await page.route(/rpc|soroban/, async (route) => {
    if (!route.request().postData()?.includes('getLedgerEntries')) return route.continue();
    const response = await route.fetch();
    const body = await response.json();
    for (const entry of body.result?.entries ?? []) {
      const data = Buffer.from(entry.xdr, 'base64');
      if (data.readUInt32BE(0) !== 0) continue;
      data.writeBigInt64BE(20_000_000n, 40);
      entry.xdr = data.toString('base64');
    }
    return route.fulfill({ response, json: body });
  });
  await enter(page);
  await openFresh(page);
  const signs = buyer.signs;
  await consent(page);
  await expect(page.locator('#stamp')).toHaveText('NO FUNDS', { timeout: 20_000 });
  await expect(page.locator('#lost')).toContainText('Your wallet can spend 1. Nothing moved.');
  expect(buyer.signs).toBe(signs);
});

test('a phone shows a find whole, its GRAB included, without scrolling, while the hunt goes on', async ({ page }) => {
  await page.setViewportSize({ width: 375, height: 553 });
  await enter(page);
  await page.locator('#word').fill('WIFEY');
  await page.locator('#chips .chip').first().click();
  await expect(page.locator('#found-traits li').first()).toBeVisible({ timeout: 30_000 });
  await expect(page.locator('#pager')).toBeVisible({ timeout: 30_000 });
  for (const [width, height] of [[375, 553], [360, 560], [393, 793], [320, 568]] as const) {
    await page.setViewportSize({ width, height });
    await expect(page.locator('#hunting')).toBeVisible();
    await expect(page.locator('#found')).toBeInViewport({ ratio: 1 });
    expect(await page.evaluate(() => scrollY)).toBe(0);
  }
});

test('shopping around a legendary word turns up a rare piece, and its card says the same odds', async ({ page }) => {
  await enter(page);
  await page.locator('.mode [data-mode="C"]').click();
  const rare = page.locator('#found-traits .is-rare');
  // One find in 22 or so of a legendary word holds one: 20 a hunt, a few hunts.
  await expect(async () => {
    await page.locator('#word').fill('');
    await page.locator('#word').fill('DEGEN');
    await page.locator('#chips .chip').first().click();
    await expect(page.locator('#found-count')).toHaveText(/\/20$/, { timeout: 30_000 });
    for (let i = 1; i < 20 && !(await rare.count()); i++) {
      await page.locator('#found-next').click();
      await findsMember(page);
    }
    await expect(rare.first()).toBeVisible({ timeout: 100 });
  }).toPass({ timeout: 180_000 });
  const said = await page.locator('#found-traits li').allTextContents();
  await page.locator('#found-grab').click();
  await expect(page.locator('#nft-traits li')).toHaveText(said);
});

test('the lore goes down from the mountain to the sea floor, meets its pieces on the way, and leads to the hunt', async ({ page }) => {
  await enter(page);
  await page.locator('.nav [data-to="gallery"]').click();
  await page.locator('#gallery-lore').click();
  for (const stop of await page.locator('#descent .stop').all()) {
    await stop.evaluate((n) => n.scrollIntoView({ block: 'center' }));
    // A piece is drawn on a member, and says how rare it is.
    for (const odds of await stop.locator('.stop-odds').all()) await expect(odds).toHaveText(/1 in \d+$/);
    for (const canvas of await stop.locator('canvas').all()) {
      await expect.poll(() => canvas.evaluate((c: HTMLCanvasElement) => c.getContext('2d')!.getImageData(300, 300, 1, 1).data[3])).toBe(255);
    }
  }
  await expect(page.locator('#lore-at')).toHaveText(/^−/);
  await page.locator('#lore-hunt').click();
  await expect(page.locator('#word')).toBeFocused();
});

test('a campaign G sale delivers the NFT its card showed, with the name it said, and its word sells once', async ({ page, context }) => {
  await enter(page);
  const word = await openFresh(page);
  // Another visitor has a card of the same word open.
  const other = await context.newPage();
  await enter(other);
  await openFresh(other, word);
  const name = await shownName(page);
  const traits = await page.locator('#nft-traits').textContent();
  await funded;
  await consentAndBuy(page);
  await delivered(page);
  await expect(page.locator('#nft-state')).toContainText(`NAMED ${name}`);
  // The luck the card showed is the token's.
  await expect(page.locator('#nft-traits')).toHaveText(traits!);
  // The receipt names what came with the address.
  await page.locator('#print').click();
  await expect(line(page, '#rc-lines', 'NFT')).toContainText(/#\d+/, { timeout: 30_000 });
  await expect(line(page, '#rc-lines', 'Name')).toContainText(name!);
  // YOURS and the gallery read it from the chain, and draw the same one.
  await page.locator('#stage-back').click();
  for (const view of ['yours', 'gallery']) {
    await page.locator(`.nav [data-to="${view}"]`).click();
    await page.locator(`#${view}-list .tile`, { hasText: word }).click({ timeout: 20_000 });
    await expect(page.locator('#nft-tag')).toHaveText(/^NFT #\d+$/);
    await expect(page.locator('#nft-traits')).toHaveText(traits!);
    await expect(page.locator('#nft-state')).toHaveText(`NAMED ${name}`);
    // What the wallet owns opens the same from either.
    await expect(page.locator('#print')).toBeVisible();
    await page.locator('#stage-back').click();
  }
  // Theirs no longer sells: the wallet is not asked for anything.
  const { signs, authSigns } = buyer;
  await consent(other);
  await expect(other.locator('#stamp')).toHaveText('TAKEN', { timeout: 20_000 });
  expect([buyer.signs, buyer.authSigns]).toEqual([signs, authSigns]);
  // Nor does anyone's machine grind for it, on an address of either kind. The
  // chain answers once finds stream in: none stays, nor comes up after.
  const late = await context.newPage();
  await late.route(/rpc|soroban/, async (route) => {
    if (route.request().postData()?.includes('simulateTransaction')) await late.locator('#found').waitFor({ timeout: 5_000 }).catch(() => {});
    await route.continue();
  });
  await enter(late);
  for (const kind of ['G', 'C']) {
    await late.locator(`.mode [data-mode="${kind}"]`).click();
    await late.locator('#word').fill(word);
    await late.locator('#chips .chip').nth(AT.second).click();
    await expect(late.locator('#hunt-msg')).toHaveText(`${word} is taken: each word sells once.`, { timeout: 20_000 });
    await expect(late.locator('#hunting')).toBeHidden();
    await late.waitForTimeout(1000);
    await expect(late.locator('#found')).toBeHidden();
  }
});

test('two buyers ready to pay for one word: the first payment buys it, and the other never goes out', async ({ page, browser }) => {
  await enter(page);
  const word = await openFresh(page);
  // Another visitor, with a wallet of their own and a C address of the same word.
  const rival = new Wallet();
  await Promise.all([rival.fund(), funded]);
  const theirs = await browser.newContext();
  await stubKit(theirs, rival);
  const other = await theirs.newPage();
  await enter(other);
  await other.locator('.mode [data-mode="C"]').click();
  await openFresh(other, word, rival);
  await consent(other);
  await expect(other.locator('#act')).toHaveAttribute('aria-disabled', 'false', { timeout: 20_000 });
  // Their card is ready to pay when the first buyer does.
  await consentAndBuy(page);
  await expect(page.locator('#stamp')).toHaveText('YOURS', { timeout: 60_000 });
  await other.locator('#act').click();
  await expect(other.locator('#stamp')).toHaveText('TAKEN', { timeout: 20_000 });
  await expect(other.locator('#lost-why')).toContainText('This word is taken');
  // Their wallet signed, and paid nothing.
  expect(rival.signs).toBe(1);
  await other.waitForTimeout(6_000);
  const account = await horizon(`/accounts/${rival.address}`);
  expect(account.balances).toEqual([expect.objectContaining({ asset_type: 'native', balance: '10000.0000000' })]);
  await theirs.close();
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
  // The campaign deploys the contract itself: its buyer has no salt to keep.
  await expect(page.locator('#own')).not.toContainText(/salt/i, { useInnerText: true });
  // No consent is asked of a C buyer: its placeholder gives it.
  expect(buyer.refusal).toBe('');
  // The card gives the commands that put the buyer's code there.
  const address = (await page.locator('#hero').getAttribute('aria-label'))!;
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.locator('#deploy').click();
  await expect(page.locator('#deploy')).toHaveText('COPIED');
  expect(await page.evaluate(() => navigator.clipboard.readText())).toContain(`--source ${buyer.address} --sign-with-lab --id ${address} -- upgrade --wasm_hash`);
});

test('a wallet that will not sign the name buys the address and its NFT without it', async ({ page }) => {
  await enter(page);
  await openFresh(page);
  const signs = buyer.signs;
  buyer.refusal = 'The user rejected this request.';
  await funded;
  await consent(page);
  await page.getByRole('button', { name: 'SIGN THE NAME' }).click({ timeout: 20_000 });
  await expect(page.locator('#nft-state')).toContainText('NO NAME: NOT SIGNED', { timeout: 20_000 });
  // Nothing was paid: the sale itself waits for another press.
  expect(buyer.signs).toBe(signs);
  // Asked again on the buyer's own press, and refused again.
  buyer.refusal = 'The user rejected this request.';
  await page.locator('#nft-state .again').click();
  await expect(page.locator('#act')).toHaveText('SIGN THE NAME');
  await page.locator('#act').click();
  await expect(page.locator('#act')).toHaveText('BUY NOW', { timeout: 20_000 });
  await page.locator('#act').click();
  await delivered(page);
  await expect(page.locator('#nft-state')).toContainText('NO NAME');
});

test('a sale whose tab closed before it told the server is delivered on the next visit', async ({ page, context }) => {
  await enter(page);
  await openFresh(page);
  const address = (await page.locator('#found-addr').getAttribute('data-address'))!;
  // The server hears nothing from this tab: it closes once the sale has landed.
  await page.route(/\/paid\?/, (route) => route.abort());
  await funded;
  await consentAndBuy(page);
  await expect(page.locator('#stamp')).toHaveText('YOURS', { timeout: 60_000 });
  await page.close();
  const server = campaign!.server.replace(/\/$/, '');
  // Paid on chain, but the server knows only the claim.
  expect((await fetch(`${server}/sale/${address}?network=testnet`)).status).toBe(404);
  // The next visit, in the same browser, tells it with what the closed tab kept.
  const next = await context.newPage();
  await next.goto(TESTNET);
  await expect
    .poll(async () => (await (await fetch(`${server}/sale/${address}?network=testnet`)).json()).state ?? null, { timeout: 180_000, intervals: [3_000] })
    .toBe('done');
  const sale = await (await fetch(`${server}/sale/${address}?network=testnet`)).json();
  expect(sale.token).not.toBeNull();
  expect(sale.named).toBe(true);
});

test('a sale whose tab closed at once survives a visit that cannot read the chain', async ({ page, context }) => {
  await enter(page);
  await openFresh(page);
  const address = (await page.locator('#found-addr').getAttribute('data-address'))!;
  const horizon = `https://horizon-testnet.stellar.org/accounts/${address}`;
  await funded;
  // The tab closes as the sale leaves: it never learns that it landed.
  const sent = page.waitForResponse((r) => !!r.request().postData()?.includes('sendTransaction'), { timeout: 60_000 });
  await consentAndBuy(page);
  await sent;
  await page.close();
  await expect.poll(async () => (await fetch(horizon)).status, { timeout: 60_000, intervals: [2_000] }).toBe(200);
  // Two days later Horizon is down: that says nothing about the sale, so this browser keeps it.
  const down = await context.newPage();
  await down.addInitScript(() => {
    const now = Date.now;
    Date.now = () => now() + 2 * 24 * 3600 * 1000;
  });
  await down.route('https://horizon-testnet.stellar.org/**', (route) => route.abort());
  const asked = down.waitForEvent('requestfailed', { predicate: (r) => r.url().includes(address), timeout: 60_000 });
  await down.goto(TESTNET);
  await asked;
  await down.waitForTimeout(1_000);
  await down.close();
  // The next visit finds it on chain and tells the server.
  const server = campaign!.server.replace(/\/$/, '');
  const next = await context.newPage();
  await next.goto(TESTNET);
  await expect
    .poll(async () => (await (await fetch(`${server}/sale/${address}?network=testnet`)).json()).state ?? null, { timeout: 180_000, intervals: [3_000] })
    .toBe('done');
  expect((await (await fetch(`${server}/sale/${address}?network=testnet`)).json()).token).not.toBeNull();
});

test('a C sale without an answer, its card closed and opened again, still brings its NFT', async ({ page }) => {
  await enter(page);
  await page.locator('.mode [data-mode="C"]').click();
  await openFresh(page);
  await funded;
  // The payment goes out, then the chain says nothing for longer than the page waits.
  const asks = (route: Route) => (route.request().postData()?.includes('getTransaction') ? route.abort() : route.fallback());
  await page.route('**/*', asks);
  const sent = page.waitForResponse((r) => !!r.request().postData()?.includes('sendTransaction'), { timeout: 60_000 });
  await consentAndBuy(page);
  await sent;
  await page.evaluate(() => {
    const now = Date.now;
    Date.now = () => now() + 600_000;
  });
  await expect(page.locator('#stamp')).toHaveText('NO SIGNAL', { timeout: 60_000 });
  await page.locator('#lost-back').click();
  await page.unroute('**/*', asks);
  // The same find again: its first payment is waited for, no other is made.
  const { signs } = buyer;
  await page.locator('#found-grab').click();
  await consent(page);
  await delivered(page);
  expect(buyer.signs).toBe(signs);
});

test('a server that asks the wallet to sign another consent gets no signature', async ({ page }) => {
  // The claim's consent, one byte off at its end: the NFT contract it would authorize.
  await page.route(/\/claim\?/, async (route) => {
    const response = await route.fetch();
    const answer = await response.json();
    if (answer.consent) {
      const bytes = Buffer.from(answer.consent, 'base64');
      bytes[bytes.length - 5] ^= 1;
      answer.consent = bytes.toString('base64');
    }
    await route.fulfill({ response, json: answer });
  });
  await enter(page);
  await openFresh(page);
  const { signs, authSigns } = buyer;
  await funded;
  await consent(page);
  await expect(page.locator('#lost')).toBeVisible({ timeout: 20_000 });
  await expect(page.locator('#lost')).toContainText('other than the name');
  expect(buyer.authSigns).toBe(authSigns);
  expect(buyer.signs).toBe(signs);
});

test('a tab older than the campaign\'s contract sells nothing', async ({ page }) => {
  // Such a tab claims for the contract it was built with: any id but the server's.
  await page.route(/\/claim\?/, (route) =>
    route.continue({ postData: JSON.stringify({ ...route.request().postDataJSON(), nft: 'CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC' }) }));
  await enter(page);
  await page.locator('.mode [data-mode="C"]').click();
  await huntAndGrab(page, fresh());
  await page.locator('#act').click();
  await expect(page.locator('#stage-wallet')).toHaveText(`WALLET ${short(buyer.address)}`);
  const { signs } = buyer;
  await funded;
  await consent(page);
  await expect(page.locator('#stamp')).toHaveText('OLD PAGE', { timeout: 20_000 });
  expect(buyer.signs).toBe(signs);
});

test('testnet sales stay on testnet: the page on mainnet neither sees nor settles them', async ({ page, context }) => {
  // dev.ts opens on testnet, for playing: only the built site has mainnet at its root (make campaign-e2e).
  const root = await (await page.request.get('/')).text();
  test.skip(root.includes('data-network="testnet"'), 'the page of dev.ts opens on testnet');
  // ?network=testnet alone switches the one page to testnet: no path, no redirect.
  await page.goto(TESTNET);
  expect(new URL(page.url()).pathname).toBe('/');
  await expect(page.locator('html')).toHaveAttribute('data-network', 'testnet');
  await expect(page.locator('.net')).toBeVisible();
  await page.getByRole('button', { name: 'ENTER' }).click();
  // A testnet C sale whose tab never told the server: its salt's escrow and its delivery stay in this browser.
  await page.locator('.mode [data-mode="C"]').click();
  await openFresh(page);
  const address = (await page.locator('#found-addr').getAttribute('data-address'))!;
  await page.route(/\/paid\?/, (route) => route.abort());
  await funded;
  await consentAndBuy(page);
  await expect(page.locator('#stamp')).toHaveText('YOURS', { timeout: 60_000 });
  await page.close();

  // The page on mainnet, in the same browser: nothing of testnet's is read, looked up or shown.
  const main = await context.newPage();
  const calls: string[] = [];
  const reads: string[] = [];
  main.on('request', (r) => (r.postData()?.includes('jsonrpc') ? reads.push(r.postData()!) : calls.push(r.url())));
  await main.goto('/');
  await expect(main.locator('html')).toHaveAttribute('data-network', 'mainnet');
  await expect(main.locator('.net')).toBeHidden();
  // The same landing.
  await expect(main.locator('.splash-member').first()).toBeVisible({ timeout: 15_000 });
  await main.getByRole('button', { name: 'ENTER' }).click();
  await main.waitForTimeout(5_000);
  const origin = new URL(main.url()).origin;
  const server = new URL(campaign!.server).origin;
  // One read of the chain, whether the last NFT is out: a key nobody can tell a visitor by.
  expect(reads).toHaveLength(1);
  expect(JSON.parse(reads[0]!)).toMatchObject({ method: 'getLedgerEntries', params: { keys: [expect.any(String)] } });
  const outside = calls.filter((url) => /^https?:/.test(url) && new URL(url).origin !== origin);
  expect(outside.filter((url) => new URL(url).origin !== server || new URL(url).searchParams.get('network') !== 'mainnet')).toEqual([]);
  expect(outside.filter((url) => url.includes(address))).toEqual([]);
  await expect(main.locator('#yours')).toBeHidden();
  await main.close();

  // Back on testnet, what the closed tab kept is all there: the server delivers.
  const back = await context.newPage();
  await back.goto(TESTNET);
  await expect
    .poll(async () => (await (await fetch(`${server}/sale/${address}?network=testnet`)).json()).state ?? null, { timeout: 180_000, intervals: [3_000] })
    .toBe('done');
});

test('once the last NFT is out, the page opens on the end of the drop, and nothing can be hunted', async ({ page }) => {
  // The chain answers for the last token with the first one's entry, under the last one's id.
  const last = campaign!.supply - 1;
  const keyOf = (id: number) => Buffer.from(tokenKey(id));
  await page.route(/rpc|soroban/, async (route) => {
    const body = route.request().postData();
    if (!body?.includes(keyOf(last).toString('base64'))) return route.continue();
    const response = await route.fetch({ postData: body.replace(keyOf(last).toString('base64'), keyOf(0).toString('base64')) });
    const json = await response.json();
    const entry = Buffer.from(json.result.entries[0].xdr, 'base64');
    // The key inside the entry, past the ledger key's type and contract.
    keyOf(last).copy(entry, entry.indexOf(keyOf(0).subarray(40)), 40);
    json.result.entries[0].xdr = entry.toString('base64');
    return route.fulfill({ response, json });
  });
  await page.goto(TESTNET);
  await expect(page.locator('.splash-line')).toHaveText(campaign!.end, { timeout: 15_000 });
  await expect(page.getByRole('button', { name: 'ENTER' })).toHaveCount(0);
  await page.locator('.splash').getByRole('button', { name: 'GALLERY' }).click();
  // All that are out, not the last one alone.
  await expect(page.locator('#gallery-list .tile').nth(2)).toBeVisible({ timeout: 20_000 });
  await expect(page.locator('#word')).toBeHidden();
  await expect(page.locator('.nav [data-to="feed"]')).toBeHidden();
});
