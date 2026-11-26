/**
 * A stand-in for the Rust server, for working on the page alone: serves web/
 * and answers the API contract with fake but well-formed data.
 *
 *   bun run build && bun mock.ts        http://localhost:8642/
 *
 * Addresses carry valid strkey checksums, with words from ../words/degen.txt
 * in the shapes crates/vanity/src/words.rs emits (start 0, 1, 2, and a tail).
 * The XDR handed out by /grab is a dummy: a real wallet cannot sign it.
 *
 * Prices follow the server's: by letters, double for a hit that reads from the
 * top (GALAXY…, GDEGEN…). A G hit also carries `funding`, what the buyer puts
 * into the new account on top of the price. Every few seconds another buyer
 * takes an address, so the feed gets `gone` events. A hunt keeps finding every
 * 1–3 s until MAX_FINDS, then sends `hunt_end`; a delivered order carries the
 * receipt fields, EUR and VAT included.
 *
 * Cookies steer it from the browser, so the page carries no test hooks:
 *   wallet=stub            /dist/wallet.js is a fake wallet that connects and signs
 *   wallet=stub-reject     the fake wallet refuses to sign
 *   mock=sniped|taken      /grab answers 409 or 410
 *   mock=slow              the offer expires 5 s after /grab
 *   mock=gone              2 s after /grab, someone else buys it (a `gone` event)
 *   mock=calm              no simulated buyers take what this viewer is shown
 *   mock=warming           /hunt/quote answers 503 warming_up
 *   mock=expire            a hunt finds nothing and ends `expired` after 6 s
 *   mock=expired|bad_signature|tx_failed|already_submitted|unknown_order
 *                          /orders fails that way
 */
import { extname, join, normalize } from 'node:path';
import { ALPHABET, LEN, VERSION, checkPattern, crc16, decode32, encode32, kindOf, seal } from './strkey.js';

const ROOT = import.meta.dir;
const PORT = Number(process.env.PORT ?? 8642);
const PREMIUM = 2;
/** The server's default PRICE_BY_LETTERS: XLM by the letters a match fixes. */
const PRICE_BY_LETTERS: [number, number][] = [[1, 1], [3, 2], [4, 5], [5, 15], [6, 60], [7, 250], [8, 1000], [9, 5000], [10, 20000]];
/** Our fee for a match of `bits`, as Core::price has it. */
function priceOf(bits: number, anchored: boolean): string {
  const letters = Math.ceil(bits / 5);
  const step = [...PRICE_BY_LETTERS].reverse().find(([l]) => l <= letters) ?? PRICE_BY_LETTERS[0];
  return String(step[1] * (anchored ? PREMIUM : 1));
}
/** What a G buyer puts into its own new account, besides the price. */
const FUNDING = '2.5';
/** A hunt ends after this many finds, as the server's does. */
const MAX_FINDS = 20;
/** A made-up rate for the receipt's EUR lines, and the VAT in percent a price contains. */
const EUR_PER_XLM = 0.2531;
const VAT_RATE = 20;

const FALLBACK = 'MOON TANSU DEGEN ACID TOXIC MUTANT SLIME VENOM GALAXY GAINS CANDY ALPHA BASED CHAD DOOM PUMP REKT WAGMI LUMEN STELLAR';
const WORDS = await Bun.file(join(ROOT, '..', 'words', 'degen.txt')).text()
  .catch(() => FALLBACK)
  .then((text) => text.split(/\s+/).map((w) => w.trim().toUpperCase()).filter((w) => /^[A-Z2-7]{4,12}$/.test(w)));

// ── randomness ──────────────────────────────────────────────────────────────

const pick = <T>(list: readonly T[]): T => list[Math.floor(Math.random() * list.length)];
const chars = (n: number, from = ALPHABET) => Array.from({ length: n }, () => pick([...from])).join('');
const hex = (bytes: number) => Buffer.from(crypto.getRandomValues(new Uint8Array(bytes))).toString('hex');
const id = (tag: string) => `${tag}_${hex(6)}`;
const now = () => Math.floor(Date.now() / 1000);

/** Shorter words turn up far more often, as they do in a real grind. */
function word(filter: (w: string) => boolean = () => true): string {
  const pool = WORDS.filter(filter);
  const short = pool.filter((w) => w.length <= 5);
  return Math.random() < 0.7 && short.length ? pick(short) : pick(pool);
}

/**
 * An address of `kind` reading `text` (56 characters, ? for anything): the
 * head survives the checksum on its own; a tail is brute forced into the CRC.
 */
function address(kind: 'G' | 'C', text: string, keepTail: boolean): string {
  let full = '';
  for (let i = 0; i < LEN; i++) {
    const ch = text[i] ?? '?';
    full += ch !== '?' ? ch : i === 0 ? kind : i === 1 ? chars(1, 'ABCD') : chars(1);
  }
  const raw = decode32(full)!;
  raw[0] = VERSION[kind];
  if (!keepTail) return seal(raw);
  const want = raw[33] | (raw[34] << 8);
  const mid = raw.subarray(14, 18);
  for (;;) {
    crypto.getRandomValues(mid);
    if (crc16(raw, 33) === want) return encode32(raw);
  }
}

type Span = { start: number; len: number; word: string };
type Hit = { id: string; kind: 'G' | 'C'; address: string; words: Span[]; score: number; price: string; anchored: boolean; funding?: string };

/** The G buyer's own funding rides on every G hit; C has none. */
const funded = (hit: Hit): Hit => (hit.kind === 'G' ? { ...hit, funding: FUNDING } : hit);

function bitsOf(span: Span): number {
  if (span.start === 0) return 2 + 5 * (span.len - 2);
  if (span.start === 1) return 2 + 5 * (span.len - 1);
  return 5 * span.len;
}

/** A feed hit in one of the shapes words.rs emits. */
function feedHit(kind: 'G' | 'C'): Hit {
  const roll = Math.random();
  let text = '';
  let head: Span;
  const atZero = WORDS.filter((w) => w[0] === kind && 'ABCD'.includes(w[1]) && w.length > 4);
  if (roll < 0.14 && atZero.length) {
    const w = pick(atZero);
    text = w;
    head = { start: 0, len: w.length, word: w };
  } else if (roll < 0.3) {
    const w = word((w) => 'ABCD'.includes(w[0]));
    text = kind + w;
    head = { start: 1, len: w.length, word: w };
  } else {
    const w = word();
    text = kind + '?' + w;
    head = { start: 2, len: w.length, word: w };
  }
  const words = [head];
  const tail = Math.random() < (kind === 'C' ? 0.3 : 0.08);
  if (tail) {
    const w = word((w) => w.length <= 5);
    text = text.padEnd(LEN - w.length, '?') + w;
    words.push({ start: LEN - w.length, len: w.length, word: w });
  }
  // Priced by the best span, as grind.rs does: most letters, then from the top.
  const best = words
    .map((span) => ({ bits: bitsOf(span), top: span.start <= 1 }))
    .sort((a, b) => Math.ceil(b.bits / 5) - Math.ceil(a.bits / 5) || Number(b.top) - Number(a.top) || b.bits - a.bits)[0];
  const score = best.bits;
  const anchored = best.top;
  const price = priceOf(score, anchored);
  return funded({ id: id('h'), kind, address: address(kind, text, tail), words, score, price, anchored });
}

/** A hunt hit: the pattern filled in, its fixed parts lit. */
function huntHit(kind: 'G' | 'C', prefix: string, suffix: string, price: string, bits: number, anchored: boolean): Hit {
  const text = prefix.padEnd(LEN - suffix.length, '?') + suffix;
  const addr = address(kind, text, suffix.replaceAll('?', '').length > 0);
  const words: Span[] = [];
  if (prefix.length > 1) words.push({ start: 0, len: prefix.length, word: addr.slice(0, prefix.length) });
  if (suffix.length) words.push({ start: LEN - suffix.length, len: suffix.length, word: addr.slice(LEN - suffix.length) });
  return funded({ id: id('h'), kind, address: addr, words, score: bits, price, anchored });
}

// ── state ──────────────────────────────────────────────────────────────────

type Session = { send: (event: string, data: unknown) => void; kind: 'G' | 'C'; deployer?: string; recent: string[]; calm: boolean };
const sessions = new Map<string, Session>();
const offers = new Map<string, Hit & { deployer?: string }>();
const sold = new Set<string>();
const orders = new Map<string, { address: string; wallet: string; hit: Hit & { deployer?: string }; expires_at: number; fail?: string; xdr: string; done: boolean; delivered?: Record<string, unknown> }>();
const holds = new Map<string, string>();

let rate = 51_384_219;
let total = 1_284_551_207;
setInterval(() => {
  rate = Math.round(rate * (0.985 + Math.random() * 0.03));
  total += rate;
}, 1000);

const STUB_WALLET = address('G', 'G?' + chars(54), false);
const CONFIG = {
  network: 'testnet',
  network_passphrase: 'Test SDF Network ; September 2015',
  explorer: 'https://stellar.expert/explorer/testnet',
  max_prefix: 16,
  max_suffix: 12,
  pay_to: address('G', 'G?' + chars(54), false),
  seller: { name: 'Gaudy Test Shop', address: '1 Rue du Test\n75001 Paris, France', vat_id: 'FR00123456789', email: 'shop@example.com' },
  vat_rate: '20',
};

function cookies(req: Request): Record<string, string> {
  const out: Record<string, string> = {};
  for (const part of (req.headers.get('cookie') ?? '').split(';')) {
    const at = part.indexOf('=');
    if (at > 0) out[part.slice(0, at).trim()] = decodeURIComponent(part.slice(at + 1).trim());
  }
  return out;
}

const json = (body: unknown, status = 200) => Response.json(body, { status, headers: { 'cache-control': 'no-store' } });
const fail = (status: number, error: string, detail?: string) => json(detail ? { error, detail } : { error }, status);
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

// ── routes ─────────────────────────────────────────────────────────────────

function feed(req: Request, url: URL): Response {
  const deployer = url.searchParams.get('deployer') ?? undefined;
  if (deployer && !kindOf(deployer)) return fail(400, 'bad deployer');
  if (deployer && url.searchParams.get('network') !== CONFIG.network) return fail(400, 'wrong network');
  const kind: 'G' | 'C' = deployer ? 'C' : 'G';
  const sid = cookies(req)['sid'] ?? id('s');
  const encoder = new TextEncoder();
  const timers: Timer[] = [];
  let closed = false;

  const stream = new ReadableStream({
    start(controller) {
      const send = (event: string, data: unknown) => {
        if (!closed) controller.enqueue(encoder.encode(`event: ${event}\ndata: ${JSON.stringify(data)}\n\n`));
      };
      const session: Session = { send, kind, deployer, recent: [], calm: cookies(req)['mock'] === 'calm' };
      sessions.set(sid, session);

      const emit = () => {
        const hit = feedHit(kind);
        offers.set(hit.address, { ...hit, deployer });
        session.recent.push(hit.address);
        if (session.recent.length > 20) session.recent.shift();
        send('hit', hit);
      };
      send('rate', { keys_per_sec: rate, total });
      for (const hit of finds.get(sid) ?? []) {
        if (!sold.has(hit.address) && hit.kind === kind && hit.deployer === deployer) send('hunt', hit);
      }
      for (let i = 0; i < 14; i++) emit();
      timers.push(setInterval(() => send('rate', { keys_per_sec: rate, total }), 1000));
      const rain = () => {
        emit();
        timers.push(setTimeout(rain, 160 + Math.random() * 620));
      };
      rain();
      req.signal.addEventListener('abort', () => {
        closed = true;
        timers.forEach(clearTimeout);
        if (sessions.get(sid) === session) sessions.delete(sid);
        try { controller.close(); } catch {}
      });
    },
  });
  return new Response(stream, {
    headers: {
      'content-type': 'text/event-stream',
      'cache-control': 'no-store',
      'set-cookie': `sid=${sid}; Path=/; HttpOnly; SameSite=Strict`,
    },
  });
}

const TOO_RARE_SECS = 3600;
const hunts = new Map<string, Timer>();
const finds = new Map<string, (Hit & { deployer?: string })[]>();

type Quote = { kind: 'G' | 'C'; prefix: string; suffix: string; bits: number; anchored: boolean; eta_secs: number; price: string; too_rare: boolean; deployer?: string };

/** The checks /hunt and /hunt/quote share; a Response when the request is refused. */
async function quoteOf(req: Request): Promise<Quote | Response> {
  const body = await req.json().catch(() => null);
  if (!body || (body.kind !== 'G' && body.kind !== 'C')) return fail(400, 'bad_kind');
  const kind = body.kind as 'G' | 'C';
  const prefix = String(body.prefix ?? '').toUpperCase();
  const suffix = String(body.suffix ?? '').toUpperCase();
  const checked = checkPattern(kind, prefix, suffix, { maxPrefix: CONFIG.max_prefix, maxSuffix: CONFIG.max_suffix });
  if (('error' in checked && checked.error) || !checked.bits) return fail(400, 'bad_pattern', checked.error ?? 'nothing to look for');
  if (kind === 'C') {
    const session = sessions.get(cookies(req)['sid'] ?? '');
    if (!session?.deployer) return fail(409, 'no_stream');
    if (body.deployer !== session.deployer) return fail(400, 'wrong_deployer');
  }
  if (cookies(req)['mock'] === 'warming') return fail(503, 'warming_up');
  const bits = checked.bits;
  const eta_secs = Math.round((2 ** bits / rate) * 10) / 10;
  const anchored = prefix.length > 1 && prefix[1] !== '?';
  const price = priceOf(bits, anchored);
  return { kind, prefix, suffix, bits, anchored, eta_secs, price, too_rare: eta_secs > TOO_RARE_SECS, deployer: body.deployer };
}

const quoted = (q: Quote) => ({ bits: q.bits, anchored: q.anchored, eta_secs: q.eta_secs, price: q.price, too_rare: q.too_rare, max_finds: MAX_FINDS });

/** POST /hunt/quote: the same answer as /hunt, and nothing starts. */
async function quote(req: Request): Promise<Response> {
  const q = await quoteOf(req);
  return q instanceof Response ? q : json(quoted(q));
}

/**
 * POST /hunt: replaces this session's hunt; hits go to whichever stream the
 * session has open. The first find comes after about the ETA, then one every
 * 1–3 s until MAX_FINDS, and `hunt_end` says it is over.
 */
async function hunt(req: Request): Promise<Response> {
  const q = await quoteOf(req);
  if (q instanceof Response) return q;
  if (q.too_rare) return fail(422, 'too_rare');
  const sid = cookies(req)['sid'] ?? '';
  clearTimeout(hunts.get(sid));
  if (cookies(req)['mock'] === 'expire') {
    hunts.set(sid, setTimeout(() => {
      hunts.delete(sid);
      sessions.get(sid)?.send('hunt_end', { reason: 'expired' });
    }, 6000));
    return json(quoted(q));
  }
  let found = 0;
  const next = () => {
    const hit = { ...huntHit(q.kind, q.prefix, q.suffix, q.price, q.bits, q.anchored), deployer: q.deployer };
    offers.set(hit.address, hit);
    const mine = finds.get(sid) ?? [];
    mine.push(hit);
    finds.set(sid, mine.slice(-MAX_FINDS * 3));
    sessions.get(sid)?.send('hunt', hit);
    if (++found < MAX_FINDS) {
      hunts.set(sid, setTimeout(next, 1000 + Math.random() * 2000));
    } else {
      hunts.delete(sid);
      sessions.get(sid)?.send('hunt_end', { reason: 'max_finds' });
    }
  };
  hunts.set(sid, setTimeout(next, Math.min(Math.max(q.eta_secs, 0.4), 8) * 1000));
  return json(quoted(q));
}

/** DELETE /hunt: drops this session's hunts; 204 whether or not one ran. */
function stopHunt(req: Request): Response {
  const sid = cookies(req)['sid'] ?? '';
  clearTimeout(hunts.get(sid));
  hunts.delete(sid);
  return new Response(null, { status: 204 });
}

function fakeEnvelope(): string {
  // ENVELOPE_TYPE_TX, an ed25519 source, then noise: looks like XDR, signs like nothing.
  const bytes = new Uint8Array(248);
  bytes.set([0, 0, 0, 2, 0, 0, 0, 0]);
  bytes.set(crypto.getRandomValues(new Uint8Array(240)), 8);
  return Buffer.from(bytes).toString('base64');
}

/** Sold or dumped: every open feed hears it. */
function gone(address: string) {
  sold.add(address);
  for (const session of sessions.values()) session.send('gone', { address });
}

// Other buyers: now and then one of what a viewer was just shown sells to someone
// else. A `mock=calm` viewer is never the source, though it still hears the rest.
setInterval(() => {
  for (const session of sessions.values()) {
    const open = session.recent.filter((a) => !sold.has(a) && !holds.has(a));
    if (!session.calm && open.length && Math.random() < 0.6) gone(pick(open));
  }
}, 9000);

async function grab(req: Request, addr: string): Promise<Response> {
  const body = await req.json().catch(() => null);
  if (kindOf(body?.wallet) !== 'G') return fail(400, 'bad_wallet', 'wallet is a G… address');
  const hit = offers.get(addr);
  if (!hit) return fail(404, 'unknown');
  const mode = cookies(req)['mock'];
  await sleep(350);
  if (mode === 'sniped') return fail(409, 'sniped');
  if (mode === 'taken' || sold.has(addr)) return fail(410, 'taken');
  // One live hold per address: the same wallet gets the same order back, another wallet is sniped.
  const held = orders.get(holds.get(addr) ?? '');
  if (held && held.expires_at > now() && !held.done) {
    if (held.wallet !== body.wallet) return fail(409, 'sniped');
    return json({ order: holds.get(addr), xdr: held.xdr, price: hit.price, ...fundingOf(hit), expires_at: held.expires_at, expires_in: held.expires_at - now() });
  }
  const order = id('o');
  const expires_at = now() + (mode === 'slow' ? 5 : 90);
  const xdr = fakeEnvelope();
  orders.set(order, { address: addr, wallet: body.wallet, hit, expires_at, fail: mode, xdr, done: false });
  holds.set(addr, order);
  if (mode === 'gone') setTimeout(() => gone(addr), 2000);
  return json({ order, xdr, price: hit.price, ...fundingOf(hit), expires_at, expires_in: expires_at - now() });
}

const fundingOf = (hit: Hit) => (hit.kind === 'G' ? { funding: FUNDING } : {});

async function settle(req: Request, orderId: string): Promise<Response> {
  const body = await req.json().catch(() => null);
  const order = orders.get(orderId);
  if (!order || order.fail === 'unknown_order') return fail(404, 'unknown_order');
  if (order.done || order.fail === 'already_submitted') return fail(409, 'already_submitted', 'This order went to the network already.');
  if (typeof body?.signed_xdr !== 'string' || !body.signed_xdr) return fail(400, 'bad_signature', 'signed_xdr is missing');
  await sleep(900);
  if (sold.has(order.address)) return fail(410, 'expired', 'Someone else bought it while you signed.');
  if (order.fail === 'expired' || now() > order.expires_at) {
    return fail(410, 'expired', `The offer closed at ${new Date(order.expires_at * 1000).toISOString().slice(11, 19)} UTC.`);
  }
  if (order.fail === 'bad_signature') return fail(400, 'bad_signature', `No valid signature from ${order.wallet.slice(0, 4)}…${order.wallet.slice(-4)}.`);
  if (order.fail === 'tx_failed') return fail(422, 'tx_failed', `op_underfunded: the wallet can't cover ${order.hit.price} XLM plus fees.`);
  order.done = true;
  holds.delete(order.address);
  gone(order.address);
  const tx_hash = hex(32);
  // What the receipt prints, as the server's order row has it.
  const row: Record<string, unknown> = {
    status: 'delivered',
    order: orderId,
    tx_hash,
    address: order.address,
    kind: order.hit.kind,
    price: order.hit.price,
    explorer: `${CONFIG.explorer}/tx/${tx_hash}`,
    created: now(),
    wallet: order.wallet,
    network: CONFIG.network,
    pay_to: CONFIG.pay_to,
    memo: Buffer.from(decode32(order.address)!.subarray(1, 33)).toString('hex'),
    // Fiat at the time of the sale; the server sends null when it has no rate.
    price_eur: (Number(order.hit.price) * EUR_PER_XLM).toFixed(2),
    eur_per_xlm: String(EUR_PER_XLM),
    rate_time: now() - 42,
    rate_source: 'mock',
    // The VAT the price contains, as the server keeps it.
    vat_rate: String(VAT_RATE),
    vat_xlm: (Number(order.hit.price) * VAT_RATE / (100 + VAT_RATE)).toFixed(7),
    vat_eur: (Number(order.hit.price) * EUR_PER_XLM * VAT_RATE / (100 + VAT_RATE)).toFixed(2),
  };
  if (order.hit.kind === 'C') {
    const salt = hex(32);
    const deployer = order.hit.deployer ?? '';
    Object.assign(row, {
      salt,
      deployer,
      deploy: {
        cli: `stellar contract deploy --wasm-hash <WASM_HASH> --salt ${salt} --source ${deployer} --network ${CONFIG.network}`,
        js: `Operation.createCustomContract({ address: Address.fromString('${deployer}'), wasmHash: Buffer.from('<WASM_HASH>', 'hex'), salt: Buffer.from('${salt}', 'hex') })`,
        factory: `env.deployer().with_current_contract(BytesN::from_array(&env, &hex!("${salt}"))).deploy_v2(wasm_hash, ())`,
      },
    });
  }
  order.delivered = row;
  return json(row);
}

/** GET /orders/{id}: the delivered row, or where the order stands. */
function orderStatus(orderId: string): Response {
  const order = orders.get(orderId);
  if (!order) return fail(404, 'unknown_order');
  if (order.delivered) return json(order.delivered);
  return json({ status: now() > order.expires_at ? 'expired' : 'open', order: orderId });
}

// ── static files and the stub wallet ──────────────────────────────────────

const TYPES: Record<string, string> = {
  '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json',
  '.svg': 'image/svg+xml', '.png': 'image/png', '.woff2': 'font/woff2', '.txt': 'text/plain; charset=utf-8', '.map': 'application/json',
};

const STUB = (reject: boolean) => `// mock.ts: a fake wallet, served instead of the kit while the wallet cookie is set.
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
export async function connect() { await sleep(350); return ${JSON.stringify(STUB_WALLET)}; }
export async function sign(xdr) {
  await sleep(800);
  ${reject ? "throw new Error('The user rejected this request.');" : 'return xdr;'}
}
export async function disconnect() {}
`;

async function file(req: Request, pathname: string): Promise<Response> {
  const wallet = cookies(req)['wallet'];
  if (pathname === '/dist/wallet.js' && wallet?.startsWith('stub')) {
    return new Response(STUB(wallet === 'stub-reject'), { headers: { 'content-type': 'text/javascript', 'cache-control': 'no-store' } });
  }
  if (pathname === '/') pathname = '/index.html';
  const rel = normalize(decodeURIComponent(pathname)).replace(/^\/+/, '');
  // The Rust server's allowlist, nothing else.
  const served = ['index.html', 'theme.css', 'app.js', 'strkey.js', 'splash.js', 'art-painter.js'].includes(rel) || /^(dist|assets|legal)\/[^.][^]*$/.test(rel);
  if (!served || rel.includes('..')) return new Response('not found', { status: 404 });
  const f = Bun.file(join(ROOT, rel));
  if (!(await f.exists())) return new Response('not found', { status: 404 });
  return new Response(f, { headers: { 'content-type': TYPES[extname(rel)] ?? 'application/octet-stream', 'cache-control': 'no-store' } });
}

Bun.serve({
  hostname: 'localhost',
  port: PORT,
  idleTimeout: 120,
  async fetch(req) {
    const url = new URL(req.url);
    const { pathname } = url;
    if (req.method === 'GET' && pathname === '/config') return json(CONFIG);
    if (req.method === 'GET' && pathname === '/feed') return feed(req, url);
    if (req.method === 'POST' && pathname === '/hunt') return hunt(req);
    if (req.method === 'POST' && pathname === '/hunt/quote') return quote(req);
    if (req.method === 'DELETE' && pathname === '/hunt') return stopHunt(req);
    if (req.method === 'POST' && pathname.startsWith('/grab/')) return grab(req, pathname.slice(6));
    if (req.method === 'POST' && pathname.startsWith('/orders/')) return settle(req, pathname.slice(8));
    if (req.method === 'GET' && pathname.startsWith('/orders/')) return orderStatus(pathname.slice(8));
    if (req.method === 'GET') return file(req, pathname);
    return new Response('method not allowed', { status: 405 });
  },
});

console.log(`mock: http://localhost:${PORT}/  (stub wallet ${STUB_WALLET})`);
