# GAUDY NFT: a campaign of 1,000

Every address Gaudy sells during the campaign comes with an NFT, minted onto that address. The crew depends on the kind: an ibex of the Last Hut for a `G` account, a Bottom Feeder anglerfish for a `C` contract. A short word leaves it clean. More work brings more acid and rarer, cooler pieces. Some pieces are pure luck, shown before paying. There are 1,000 of them. Once they are gone, the campaign ends.

This is the campaign's design as it is built. `RUNBOOK.md` runs it. It was written from a chat on 2026-12-17 and 18. It was checked against:
- Gaudy at `400db6f`;
- the Stroopies repository (`stellar-membership`) at `6f0ad69`;
- the Stellar Registry contracts at `48e8261` (soroban-sdk 30), and its deployment on testnet;
- SEP-50 v0.2.0;
- ESMA's guidelines of 19 March 2025.

Built and run on testnet (2026-12-18):
- **The contracts** (`make nft-smoke`): a `C` and a `G` sale with their tokens and names, a consent that came late, a taken word, a squatted name, an account of a contract's name, a word that cannot be a name, a prefix, no transfers, an upgrade in place between two sales, the supply's end.
- **The campaign folder** and `crates/nft`, the claim and the draw in the module, the same natively and in V8.
- **The server, locally and deployed** (`make campaign-smoke`, then with `CAMPAIGN_SERVER` on `gaudy-campaign.tansu-964.workers.dev`): real `G` and `C` sales by the module and the page's sale code, each token's picture rendered by the server, pinned on Filebase's IPFS and minted with its metadata's CID; a `C` address deployed from its payment alone, when its claim is lost; nobody without the session's nonce gets its NFT; the payments that buy nothing. Deployed on Cloudflare's Free plan, every delivery landed at its first try.
- **The site on testnet** (`make campaign-e2e`): the built site with `?network=testnet`, against the deployed server: every campaign story in a browser, a tab closed before it told the server (the next visit does, even after one that could not read the chain), a server that asks for another consent (the wallet signs nothing), and a testnet sale the page never reads on mainnet.
- **The card and the hunt**, on the local page (`web/e2e/campaign.spec.ts`, in a browser, with a stand-in wallet): a hunt's every find shows the NFT its address would get, another for each address and the same one when it comes back; a card shows its NFT before paying, beside the address, and what the server says is still there; a `G` sale named, a `C` sale with no deployer typed, and a wallet that will not sign the name buying without it.
- **The splash**: GAUDY the painter, his coat faded out, and under him one member of each crew, Sepp the ibex and Nix the anglerfish, taking his acid in turn, with the campaign's lore and the live find. Seen in a browser at a desktop's size and two phones'. Once it shows its find the grinders rest until ENTER (`web/e2e/network.spec.ts`).
- **A word sells once**: after a sale, another visitor's open card of the word says TAKEN and asks their wallet for nothing, and a hunt for it, on either kind, stops before it grinds (`campaign.spec.ts`).

Mainnet opened on 2026-12-19 with the contract `campaign.toml` names. Its first three tokens: a `G` and a `C` the owner bought from a real wallet to test it, and the campaign's first customer's, `XCAT`, on 2026-12-22, all delivered with their NFTs and names. On 2026-12-24 an upgrade in place (`RUNBOOK.md`) brought it the odds, the names and the rules described here. The legal parts are research, not legal advice.

## What is here

- `layers/`: 93 transparent webp files, 900 px, 2.1 MB, as `tools/build_layers.py` cuts them. One member takes 5 to 8 of them, about 100 KB.
- `tools/`: the code that draws everything. `uv run tools/build_layers.py` rebuilds `layers/`; names are explained at the top of that file. Heads come in skins 0 to 4, each dry (acid 0) or dripped (acid 1), and skin 5 is melted. It is the first art, kept for the Ledge Saints: `art/` no longer comes from it.
- `art/`: the campaign's art, which the build reads (below). `tools/studio/` draws it (its `README.md`).
- The Ledge Saints (gargoyles) are in `layers/` too, kept for a later campaign.

## The campaign

- **Crew by kind:** Last Hut ibex for `G`, Bottom Feeders for `C`.
- **1,000 NFTs, one with every sale, free.** A sale costs the letter price, and the NFT comes with it.
- **Bound to the address.** The token sits on the address it was earned for and cannot be transferred. Trading it means selling the account. No royalties.
- **A word sells once, with its NFT and its name.** The first `GDEGEN…` takes `degen`, and its name in the Stellar Registry points at the address. From then on no address sells for that word, `G` or `C`, until the campaign ends.
- **A `C` address exists at once.** Right after the payment, Gaudy deploys a placeholder at the vanity `C` address. Its only function is `upgrade`, which the payer signs. The buyer installs their own code with it.
- **Truth on chain.** The NFT contract's id is a constant. The server reads the next and the maximum token id from it, and the page asks it and the registry whether a word is taken.
- **Metadata on IPFS**, with `token_uri` as SEP-50 describes.
- **Our server mints.** It submits each mint at once, with the name and, for `C`, the deploy. It is Gaudy's first server, for the campaign only. When it cannot be reached, nothing sells.
- **The end.** At 1,000, nothing sells and a card says the end message. A build without the campaign then sells plain addresses again.
- **One folder per campaign** holds its settings, splash and art. The code takes whatever the folder holds, so the art can be worked on alongside the code.
- **No DAO wrapper.** Running the campaign from a Tansu DAO we control changes nothing legally (see the rules).

## The product

**A sale mints one token onto the address it sold:** the new `G` account, or the freshly deployed `C` contract. The token cannot be transferred, so its holder never signs for it, and the wallets that cannot sign for the vanity account (README, Status) do not matter. Selling the account moves it.

**A word sells once.** The word is the one that prices the address: the hunt's, or else the priciest found.

- **Taken** means that its NFT is, which the NFT contract knows (word → token), or that its name is, in the registry. Such a word is not sold: the hunt refuses it, a card says TAKEN, and the server refuses its claim. So every sale is the only one of its word.
- **The cost of that rule:** names go to the open `unverified/` registry, where anyone can register a word first, for a fee, and so keep it from selling. The owner accepts that until the names move to a subregistry only we can register in (Names in the registry).
- **No name** in two cases, and the card says so. The address still sells, with its NFT:
  - the word cannot be a registry name. The registry wants a letter first, then letters, digits, `-` and `_`, at most 64, and no Rust keyword such as `loop`, `move`, `type`, `match` or `true`. The build lists the words of our lists that cannot be names;
  - the buyer's wallet cannot sign the name's consent (see the server).

**Price.** A sale costs what the address costs, `min(cap, letter price)` through `vanity::pricing`, 2 to 50 XLM, and its NFT comes with it. The NFT has no price of its own.

## The page

**Supply and names.**
- **Whether the word is taken, before anyone grinds or connects.** The page asks for a hunt's word when the hunt starts, and for a card's when it opens: one simulated `token_of_word` on the NFT contract, and one `fetch_account_id` for a `G` or `fetch_contract_id` for a `C` on the registry, through RPC (`web/src/net/registry.js`, the calls built by the module's `tokenCall` and `registryCall`), cached a minute and single-flight. A taken word's hunt stops with a line that says so, and its card says TAKEN. A hunt with a wildcard inside its word has no word to ask about until it finds one. A word that cannot be a name says so without asking (`nft::nameable`, the rule the server uses too).
- **Again at the claim**, which is what a sale goes by, once a wallet is connected and when the consent is ticked. The claim also brings what is left of the supply.
- The feed itself makes no call.

**`C` mode** grinds for the NFT contract as deployer, a constant. The buyer types no deployer, so `C` finds stream from the first second, as `G` finds do. The deployer field comes back when the campaign ends.

**The splash.** While a campaign runs, GAUDY the painter stays, his coat faded into the dark, and under him stand one member of each crew, whole, facing each other (`web/art-ibex.js`, over `art-painter.js`). He is the one pouring the acid, and the two worlds of the lore are drawn:
- **Sepp**, an ibex of the Last Hut (the `G` account's NFT), under GAUDY's hand, in a flurry of snow;
- **Nix**, an anglerfish of the Bottom Feeders (the `C` contract's NFT), sunk to her shoulders in the dark, her lure the one light, breathing. She rises out of the dark once, on load.

Once, on load, he melts on them, and every drop comes off him, from his own paint. It is a simulation, not a film (`web/src/campaign/melt.js`), drawn in vectors over him: on the splash he is a vector too (`splash/painter.svg`), so his paint and the poured goo are one material at any size. His eyes flare. Four drips of his jaw swell, stretch, pinch off and fall into the dark behind them. The long drip of his chin and the long drip of his palm above Sepp's horn do the same onto Nix and Sepp, four drops each. Each drop grows out of a drip he paints, in his paint's own lime: it hangs while surface tension holds it, then thins, pinches off and springs back, the drop stretched by its speed and a satellite droplet behind it (Tate's law, a viscous neck). Each drop that lands sends goo down the whole member and leaves it one level further: the first three run as rivulets, the fourth covers the member from side to side and runs off at its foot. Where the member's shape ends under a finger, the goo hangs there as a drip of its own and falls. When the pour ends, the goo and its canvas go, and both stand as their Molten frames, as drawn; after 16 seconds at most. Each visit pours the same: its variety comes from a fixed sequence, not from randomness. The pour starts once every level has decoded; the scene (`.splash-scene`) is his picture's box on every screen, so a phone shows the same pour, smaller. With reduced motion, and on the social card, nothing moves and both stand at Molten, without goo.

The splash shows:
- each member in five frames, `splash/ibex-0..4.webp` and `splash/anglerfish-0..4.webp`, from Clean to Molten, placed on the painter's picture (in its pixels, `--s`) so the scene holds at any size. `tools/splash.py` composes them from the art: one fixed pick per crew (`PICK`), no patch. It stops on a slot or option the folder lacks, so a half-rendered folder never gives a headless member. Run it again whenever the art changes: `uv run tools/splash.py`. The goo finds the members' shapes in their Clean frame, so a redraw needs nothing more; the lure's glow is placed on the frames in `theme.css`: check it after a redraw moves a lure;
- his picture as a vector, `splash/painter.svg`, traced from `brand/splash/painter.png` by `uv run tools/splash.py painter` (167 KB gzipped; the raster stays until it has loaded, and on the card). Where his drips start is `SOURCES` in `melt.js`, in his picture's pixels, each a drip he paints: look again if his picture changes. The goo's colours are `--goo-*` in `theme.css`;
- the campaign's line and its lore (`campaign.toml`'s `line` and `lore`) in the dark beside him. The lore names Sepp and Nix; their names are not in the manifest;
- the live find, which grabs it;
- ENTER.

`web/dev.ts` and `web/build.ts` mark the page with the campaign (`<html data-campaign>`), so the splash chooses before the module loads. The members, the line and the lore appear once the module has loaded. A phone shows the lore's first paragraph, and a short one drops the find. Once the splash has its find, the grinders rest, and ENTER sets them going on the same engines, so the find can still be grabbed.

**The gallery and YOURS** read the tokens from the NFT contract's own entries (`web/src/net/tokens.js`, the module's `tokenKey` and `readToken`): 200 a request, so five requests for all 1,000, kept in the browser, and only the new ones after that, at most once a minute. Each picture is drawn in the page from the token's seed and today's art, not fetched from IPFS. A read that fails says so and never shows a zero.

**The end.** The splash reads one entry, the last token's. Once it exists, the splash says `campaign.toml`'s `end`, with GALLERY and YOURS in ENTER's place, and nothing grinds. Without an answer, the splash is the usual one.

**The card** shows the address and its NFT as one: the picture, labelled NFT INCLUDED, beside the address, and one line with its level, its crew, how many are left and its name. Once sold, the label is its number, and its traits show. On a phone, the picture is on top. If the check at the consent changes the answer, the card shows the new state. The page never charges a price, or mints an NFT, it has not shown.

**The hunt** shows each find's NFT beside it, drawn in the page from the session's seed and that address: no call per find.

## Earned, from the work

The server runs Gaudy's own `appraise` (`Target::appraise`, `crates/vanity/src/grind.rs`) to know the word, its tier and its letters.

- **Crew**, from the kind.
- **Acid level**, from Gaudy's `letters` (`vanity::layout::letters`, bits / 5 rounded up). Each level is about 32 times the work of the one before. Within a level, a word from character 1 can take up to 8 times less work, since that character carries 2 bits.

| Level | Letters |
|---|---|
| Clean | 4 or fewer |
| Splashed | 5 |
| Dripping | 6 |
| Soaked | 7 |
| Molten | 8 or more |

- **Tier**, from the word: legendary opens an item pool of its own and a gold-thread patch; cool gets a chrome patch; plain and custom strings get plain stitching.
- **The word**, stitched on the patch.

## Luck, drawn per address and shown before paying

- **A seed per session.** The page makes a random nonce for its session. The server turns it into a seed, HMAC-SHA256 of the nonce's SHA-256 under a key only the server holds, and keeps it while the session lasts. The nonce stays between the tab and the server; what a token publishes is its hash.
- **A draw per address.** A token's seed is `nft::token_seed(session's seed, address)`, a SHA-256 of both. Another address shows another NFT, so a buyer can look around; the same address shows the same NFT for the whole session, so reopening a find rerolls nothing.
- **Looking around costs work.** Anyone may look at as many finds as they like, and a short word gives twenty in a blink. So a piece is rare only if its draws are slow or its words few: odds alone would fall to whoever keeps clicking. Three kinds of piece take more than luck (`needs` and `weights` in each `art.toml`). A fast desktop makes 180 million `G` keys a second; the times are for one given piece, on a word from character 1. A `C` takes three times as long, at 60 million: the GPU does not grind it.

  | Pieces | Need | Odds | One given piece |
  |---|---|---|---|
  | frostbit eyes, prayer flags, blizzard; photophore, throat glow, glow mesh, coral, bloom | Soaked (7 letters) | 1 in 50 | 50 draws of 24 s: 20 minutes |
  | goggles; disco ball, lighthouse | Molten (8 letters) | 1 in 10 | 10 draws of 13 minutes: 2 hours |
  | gilded horn, edelweiss; kraken arm, Mark V, tackle, barreleye, pearl crust, black pearl, glass dome | a legendary word | 1 in 200 | 200 finds to look at, on one of 50 words, each sold once |

  The sonar is a Soaked piece that also takes a cool word or better. The card and the hunt name a rare piece with its odds, which the module reads from the manifest (`Draw::rare`).
- **New draws for the same address are tedious.** They need a new session, which the server limits: sessions last hours, a few per IP per day. A sale does not end the session.
- **One function draws the traits.** It takes the seed, the level and the tier, and reads the art's manifest. A new crate with no I/O, `crates/nft`, holds it and the level rule. The page, the server and the checks all run it, so the card, the mint and the metadata agree. Work widens the pools: an option can require a level or a tier.
- **It can be checked, and no buyer can bias it.**
  - The claim binds the shown draw to the address. The mint stores the nonce's hash, the token's seed and the earned fields, so the token is exactly what the card showed.
  - The key's hash is published at launch and the key itself when the campaign ends. Anyone can then check every token's seed against its stored hash and its address, and recompute every token from the manifest it was drawn with (The art freezes at launch).
  - One thing the check cannot rule out: whoever holds the key could try nonces offline and buy the best draws. Only trust in the owner covers that.

## The campaign folder

Everything of one campaign lives in `campaigns/<name>/`. The code knows no campaign, trait, option or file by name: it reads the folder. `config/gaudy.toml` names the running campaign (`[campaign] active = "dripped"`); without that line, the build sells plain addresses.

```
campaigns/dripped/
  campaign.toml    name, line, lore, supply, contract ids, registry, crew per kind, levels, end message
  PLAN.md          this brief
  RUNBOOK.md       how to run it
  splash/          the splash's art
  art/ibex/        art.toml, and one folder per slot: 10-back/ 20-outfit/ …
  art/anglerfish/
  layers/          the first art, for the Ledge Saints
  tools/           what draws it all: source, never shipped
```

**`campaign.toml`** holds what changes from one campaign to the next:
- the name, the splash's line and the lore;
- the supply;
- per network, the NFT contract's id, which is also the `C` deployer;
- the registry names go to: its name (`registry = "unverified"` for now), its contract id per network, and an optional prefix for the names;
- the crew of each kind (`G = "ibex"`, `C = "anglerfish"`);
- the levels, letters → name;
- the end message.

A later campaign, the Ledge Saints for instance, is a new folder and the `active` line, with no code change.

**Art, one folder per crew**, and in it one folder per slot, named `NN-slot` and drawn in the order of `NN`: `10-back`, `20-outfit`, `30-splat`, `40-neck`, `50-collar`, `60-head`, `70-headwear`.
- One file per option: `<option>.webp`, at the size every layer shares.
- A level variant is `<option>@<level>.webp`, a level number from 0 (Clean) to 4 (Molten). Each file holds from its level until a higher one.

**`art.toml` per crew** (`art/ibex/art.toml` explains each key):
- `name` and `[patch]`: the crew's name, and where the word's patch goes, `at = [x, y, rotation]` on a 1000-wide canvas and `order`, the slot number it is drawn after.
- `[background]`: the colour behind everything, a list per level from which it applies. Clean draws from the dry colours, the rest from the acid ones.
- `[traits.<name>]`: drawn by luck and shown only through the slots that follow it. `skin` has `options = ["0", …, "4"]`, and `from_level = { 4 = "melted" }` overrides it from Molten on: this is how one melted back, neck and head replace every skin.
- `[slots.<name>]`: `follows` a trait or an earlier slot (the back, neck and head follow the skin; the collar follows the outfit); `from_level` (the splat from Splashed); `none`, the weight of drawing nothing (headwear: 3 against 1 for each hat); `weights` per option (1 by default); and `needs`, the level or tier an option needs: `needs.crown = { level = 3, tier = 2 }` opens a legendary pool.

The draw (`crates/nft`) takes only what the token stores: the crew, the level, the tier and the seed. Each trait and slot has its own number from the seed, the SHA-256 of the seed and its name, so a new slot changes no other's draw.

**The build checks the folder and writes one manifest.**
- `crates/nft/build.rs` reads `config/gaudy.toml`'s `[campaign] active`, then the folder, and compiles it into `nft::CAMPAIGN`: the settings, the levels, the crews and the manifest. The manifest is canonical JSON written from the folder alone: every name, weight, gate and placement, every file's SHA-256 and size, and the version of the draw rule (`DRAW` in `crates/nft/folder.rs`), so a change to the rule changes the hash too. Its hash is what the contract freezes; testnet's contract holds it. `gaudy campaign` prints it for `set_manifest`, and `gaudy campaign --seed <hex>` draws a token.
- A campaign runs only on the networks `campaign.toml` has contracts on: a build for another sells plain addresses.
- The checks (`crates/nft/folder.rs`; `cargo test -p nft` breaks a copy of the folder for each):
  - every value a slot can be asked to show has a file at every level it shows, and luck always has something to draw;
  - the sizes match;
  - the names are clean: lowercase letters, digits and `-`;
  - no name holds a word of `campaigns/deny.txt` (ape, bored, mutant, serum, mega, yacht, club), as `words/deny.txt` does for words.
- The page and the server draw from the manifest, and the metadata names its traits from it.

**Dropping files and rebuilding is the whole workflow.**

**The art freezes at launch.** The contract stores the manifest's hash. The admin can set it until the first mint. After that, only an upgrade of the contract changes it. The contract keeps the latest hash alone, so a token minted before an upgrade recomputes from the manifest of its day, not from the one the contract names: tokens 0 to 2 from `b76ac835…`, which commit 5fe8277 builds. Their pictures and traits are pinned and do not change. Dropping `upgrade` once the campaign ends makes it final.

## The server

`worker/`: a Cloudflare Worker (Hono), deployed on 2026-12-18. One server serves every network the campaign runs on: each call names its own with `?network=`, and it refuses one it has no contracts or keys for. It runs its own build of the page's module (`worker/pkg`, `make worker-wasm`: the same claim, price and draw, plus the renderer and every layer of the art), so a claim, a price and a draw are the card's, from the same source.
- **State:** one Durable Object per network, its desk, holds the sessions, the claims and the queue of paid sales in SQLite. It is one object on purpose: the network's one operator account sends every call, and its sequence numbers would make parallel senders fail. Nothing about availability is kept: the chain answers that. The desk also answers every call itself (`api.ts`), and the Worker in front only lets them in (origin, size, network, rate): a claim takes some 100 ms of CPU, past the 10 a Worker's request has on Cloudflare's Free plan.
- **Secrets:** per network, `<NETWORK>_OPERATOR_SECRET`, an operator of its NFT contract, which pays the fees of its calls, and `<NETWORK>_LUCK_KEY`; for all, `FILEBASE_TOKEN`, the IPFS RPC token of the bucket that pins the tokens' files. Locally, `make campaign-dev` writes the first two to `worker/.dev.vars` (gitignored), and `worker/dev.ts` reads the token from the Keychain. Deployed, each goes from where it is kept straight to `wrangler secret put` (`RUNBOOK.md`, Keys): mainnet's operator from the Stellar CLI's secure store, as its seed phrase, and the luck key, published at the end, from the Keychain. `<NETWORK>_OPERATOR_PUBLIC` in `wrangler.jsonc` declares the operator, and the server refuses another. `GET /about` publishes the luck key's hash.

1. **`POST /session {nonce}`**: the page's random nonce gives the session's seed, HMAC-SHA256 of the nonce's hash under the network's luck key. The same nonce always gets the same seed. A client, its IP or IPv6 /56, opens `SESSIONS_PER_DAY` sessions a day (6), each lasting `SESSION_HOURS` (12).
2. **`POST /claim {nonce, nft, address, buyer, hunt?}`**, when a wallet is connected and again when the buyer ticks the consent. `nft` is the contract the page sells for: another than the server's is refused, since a `C` address deploys only from the contract it was ground for. The server reads the claim (below) and refuses it when, on chain:
   - the supply is gone, paid sales not yet delivered included;
   - the word is taken: its token is minted or paid for, a payment for it may still land, or its name is someone's;
   - the address exists already.

   It also checks that the contract's manifest is the one this build draws from, and refuses if not. It answers with what the card shows: word, name, level, tier, the price to pay, whether the word can be a name, what is left, and the draw. It keeps the claim, one per session, address and wallet, until paid. The answer also tells the page the server is up: if it fails, nothing sells.
3. **The name's consent, for a `G` sale.** The wallet approves twice, on a press each, since a browser opens one wallet window per press: SIGN THE NAME, an auth entry in which the vanity account preauthorizes its name (`preauthorize_account(name, address, NFT contract)`), then BUY NOW, the sale. An auth entry needs no sequence number, so the wallet signs it before the account exists; it is checked when it runs, after the sale. The claim's answer carries the server's preimage (`consent`) with its nonce and expiry ledger (`consentNonce`, `consentUntil`, about six days ahead). The page builds the preimage itself in the module (`consentPreimage`) and has the wallet sign its own bytes with the kit's `signAuthEntry`, only when they equal the server's: a server that asks for anything else gets no signature. `/paid` takes the signature, checks it against the wallet that paid, and assembles the entry. Not every wallet of the kit can sign one. A wallet that cannot or will not buys without the name, and the card says so before the sale.
4. **`POST /hold {nonce, address, buyer, hash, until}`**, once the wallet has signed the payment and before the page sends it. Two buyers can both have a claim of one word, on two addresses, so a claim holds nothing: the signed payment does. The desk keeps its hash with the word (`holds`) and refuses another address's payment, which then never goes out. Nothing but the chain ends a hold, and it is asked only when someone else wants the word: a payment that is in has sold the word, whether or not `/paid` ever came; one that failed, that buys something else, or whose time limit a ledger has passed without it, frees it. `until` is that limit, at most `sale.valid_secs` away. A paid sale that ends without a token frees its word too.

   **Accepted limit:** a patched page can keep a word held with payments it never sends, each for up to `valid_secs`.
5. **`POST /paid {nonce, address, hash, salt?, hunt?, consent?}`**, once the sale lands. The server reads the transaction from the chain itself, looking through a fee bump.

   **A `C` address needs no claim.** Its payment and its salt are enough: the server prices the address itself and deploys it for the wallet that paid. So a claim that was pruned, lost or never made costs the buyer the NFT, never the address.

   **The NFT needs the claim**, and the nonce of the session that made it, which only the buyer's tab knows: nobody watching the chain can say the sale is paid first and drop its consent.

   Each of these refuses a sale:
   - the memo names another address;
   - for `G`, it created no account, or no claim of the address by this session and the wallet that paid, or it paid PAY_TO less than the claim's price, or it landed before the claim: the account is the buyer's already, so only the NFT is at stake;
   - for `C`, the salt does not deploy at the address from the NFT contract, or it paid PAY_TO less than the address's price;
   - the address's sale was already paid by another transaction.

   A consent is kept only if it authorizes exactly the claim's name, for this address, owned by the NFT contract. A wallet's claim of the address again offers the same consent while it has a day left, so a signature of the first still holds.
6. **Delivery**, by the desk's alarm, one sale per alarm, the one due first. Each step first asks the chain whether it already happened, so a retry repeats nothing:
   - **`C`:** `deploy` puts the placeholder at the address, with the payer as its admin, NFT or not.
   - **The token's files:** its picture (`nft::render`: the drawn layers, then the word's patch in Rubik Mono One, a 900 px PNG) and its SEP-50 metadata, each a one-block CAR pinned on Filebase (`dag/import`, then `pin/ls` to check), their CIDs kept on the claim so a retry pins nothing twice.
   - **`G`:** the wallet's consent, when it gave one.
   - **The token:** `mint` with the metadata's CID, which registers the name when it is free, and for a `G` consented.

   A contract's refusal is final and noted (sold out, the word's token taken, a refused consent); any other failure is tried again, 15 s doubling up to 15 min, for as long as it takes. A paid sale not yet delivered counts against the supply and its word in every claim. `GET /sale/:address` says what a paid sale got, its picture and metadata on the gateway included.

   Every call is simulated with only the operator's authorization; whatever else it needs comes in its auth.
7. **A `C` salt goes to the server after the payment, not with the claim.** The page buys a campaign `C` address as any other: the salt stays in its escrow until the payment succeeds, then `releaseContract` gives it to the page, which sends it with `/paid`. So `AGENTS.md`'s rule "a salt only from `releaseContract`" stands. A closed tab is the escrows' usual case: the next visit opens the salt and sends it. Only the NFT contract can deploy at a campaign `C` address, and it does so only for an operator, so the salt is worth nothing to anyone else.
8. **Two sales race for the last token.** Both were claimed before either was paid. The second gets its address but no NFT, as the Terms say. A name someone registers in between leaves the NFT without it.
9. **Rendering in the Worker.** The layers are lossless WebP; the server composites them with an integer blend and draws the patch with tiny-skia and the font's outlines: about 25 ms natively, 140 to 260 ms of CPU in the desk's alarm, where a Durable Object has 30 s. `gaudy campaign --address … --picture p.png` renders the same token on the operator's machine. Anyone with the art can rebuild a token's picture and check its CID.

**The claim**, `vanity::claim`, is what the token records: one word the address spells, the work and the word's tier.
- **The word** comes from the span that sets the price. A listed word wins over a hunt it ties with, so `GDEGEN…` claims DEGEN.
- **A hunt's word** is what the buyer typed, as the address spells it. That is the typed word without the kind letter and wildcard in front (`G?MOON` is MOON) and without wildcards at its ends. The pattern alone cannot say it: MOON hunted behind a picked A and AMOON hunted are both `GAMOON`. So the claim carries the typed word with its placement, and the server checks that `quote` would place it so.
- **The level** comes from the claim's letters. A hunt counts its whole pattern: MOON behind a picked A is 5 letters (Splashed), at the hunt's price. The same address found by the feed is 4 (Clean).

**Accepted limit:** a patched page can claim another reading of the address with the same price. At the cap, that can lift a level.

**The page** (`web/src/net/campaign.js`, the card in `app.js`, the drawing in `web/src/campaign/token.js`):
- The tab keeps its session's nonce, from the module's `nonce()`, in sessionStorage, so a reload shows the same luck. A session the server no longer knows opens another.
- A find draws its NFT in the page, from the module's claim and `tokenSeed(session's seed, address)`, kept on the find, so the hunt and the card show the same one. A card then asks `/claim` once a wallet is connected, and again once the buyer ticks the consent. If that changed the token, the name or the luck, the card says so before BUY NOW. The find keeps its claim's nonce and its signed consent, so a card closed and opened again tells the server of the same sale. A retry of a sale that got no answer claims nothing again: that would date the claim after its payment, and the server also keeps a wallet's first claim time.
- After the sale, `/paid`, tried again while the server's node has not seen it; then the card follows `GET /sale` to the token and the name.
- A campaign `C` escrow stays until the server has delivered; every visit sends it again until then.
- `web/dev.ts` serves the folder's art under `./campaign/`, and `web/build.ts` copies it there unhashed (its paths are the manifest's), outside sw.js.
- Once the buyer has consented, before the wallet signs, the page keeps the sale's session nonce, its hunt and its consent in IndexedDB (`createDeliveries`), and its hash once it lands. A later visit tells the server again of every sale it has not delivered: a `G` sale's hash, if the tab never learnt it, is the account's first operation on Horizon; a `C` sale's salt is in its escrow.
- Past its share of sessions a day, a client gets its latest luck again, never a refusal, so a shared IP blocks nobody. Every route is rate limited by IP. Unpaid claims go after 30 days, sessions after a day.

## The contracts

Two crates in `contracts/`, a workspace of their own: Soroban builds them for size, while the root workspace tunes its profiles for the kernels. `make contracts` builds them, `make test` and `make lint` include them, and `make nft-smoke` runs the sale's stories on testnet against a fresh deployment.

**`contracts/nft/`, the whole SEP-50 interface (v0.2.0).**
- It has every function the SEP lists: `balance`, `owner_of`, `name`, `symbol` and `token_uri`, and the transfer and approval functions.
- `transfer`, `transfer_from`, `approve` and `approve_for_all` refuse with a "bound to its address" error. `get_approved` gives `None` and `is_approved_for_all` gives false. Wallets and indexers find the interface they expect, and nothing moves.
- SEP-50 does not discuss tokens that cannot be transferred. Its discussion is the place to propose that.
- **Events:** `mint`, with topics `"mint"` and `to` and the token id as data, as the SEP defines it. No `metadata` event, since the metadata never changes after mint.
- **Borrowed from Stroopies** (`stellar-membership/contracts/stroopies`):
  - operator attestation, `require_auth_for_args` in `src/token.rs` `mint`;
  - `set_operators`, `pause` and `upgrade`, in `src/admin.rs`;
  - TTL extension.
- **`mint`** is operator-only. It enforces the 1,000 tokens, one per address and one per word, that the word stands in the address and that the address exists, and kind → crew. It stores the earned fields, the hash of the session's nonce, the seed and the metadata's CID. With a registry set, it registers `<prefix><word>` for the address, the contract as the name's owner: a contract's name for a `C`, an account's for a `G`. It first asks whether the name is taken: trying a taken name would consume an account's consent before failing, and on testnet that rollback cost more write bytes than the simulation counted, so the mint failed. A refused name leaves the token unnamed. `next`, `max`, the manifest hash, address → token and word → token are readable.
- **`deploy(salt, admin, expected)`** is operator-only too. It runs with or without a mint, deploys the placeholder at `(this contract, salt)` for the payer, and checks that it lands at the claimed address.
- **`register_name(token)`**, operator-only: the name of a token minted without it, once an account consents or a taken name is free again. Unlike a mint, it fails with the registry's refusal.
- **`upgrade`** is the admin's. New art after the first mint goes through `contracts/migrate`, whose one function sets the manifest and the placeholder's hash, then moves the contract to its new code (`RUNBOOK.md`). The id, the tokens, their words and the count stay.
- **`set_manifest`** works only until the first mint; `set_registry` moves the names to another registry or prefix.
- **The operator key decides** who gets a token, a name, and what it earns, so it can be replaced and the contract paused.

**`contracts/placeholder/`.** Its constructor takes the admin, the payer. It has one function, `upgrade(wasm_hash)`, which requires the admin's signature.

Its Wasm is uploaded once, and the NFT contract stores its hash. `upgrade` replaces the code but runs no constructor. The buyer's own contract therefore needs an init that checks a known signer, or anyone could call it first. The Terms say so.

## Names in the registry

The Stellar Registry names contracts and accounts apart, each name once in each. A `C` address is a contract, so its name goes among the contracts, where the Stellar CLI, a dapp's `import_contract_client!` and `stellar.rgstry.xyz` look a contract up. A `G` address's goes among the accounts. (The registry also takes a `C` that is a smart account as an account; the campaign's first `C` names were registered so, and no contract lookup finds them.)
- **A contract's name** takes only its owner's authorization, and the contract standing at the address.
- **An account's name** also needs the account's consent: a signature, or a preauthorization it signs, single-use, for about 7 days.

- **For now, `unverified/`.** Gaudy has no subregistry reserved, so `campaign.toml`'s `registry` names the open one. Anyone may register there, first come, first served.
  - **Squatting.** Someone can take a word's name before its buyer, and the word then does not sell. Between a claim and its payment, only the name is lost: the NFT still mints.
  - **Collisions.** Common words may already be taken by others in that shared namespace. An optional prefix in the settings (`gaudy-degen`) avoids accidental clashes, though it does not stop squatting.
  - **A prefix lets every word be a name.** The registry wants a letter first, and some words start with a digit (`7`, `2FA`). With `gaudy-` in front they pass (seen on testnet), at the cost of six characters of the 64.
- **Later, a gated subregistry.** It is requested through the registry's governance (`stellar.rgstry.xyz/governance/new-subregistry`). Only our operator registers in it, so nobody can squat. Moving to it is not only a change of the setting: with a manager set, a registration needs the manager's authorization instead of the owner's. If our operator is the manager, its authorization of `mint` must cover the registry's call too, which the server's simulation then records. Test that before switching. Pick it before launch: a switch mid-campaign leaves the earlier names in `unverified/`, and the page would have to ask both.
- **The name's owner is the NFT contract.** The registry takes a contract as a name's owner, and a contract authorizes by calling, so `mint` registers the name itself: the token and its name land in one transaction, and no key owns names. The name records the campaign, and the address it points at is the holder's.
- **What the owner of a contract's name can do** is rename it, point it elsewhere or hand it over. The NFT contract has no function for that, so a name stays on the address that was sold.
- **A `G` account's consent** is the wallet's auth entry for `preauthorize_account(name, address, NFT contract)`, signed before the account exists and checked when it runs, against the account's signers, the wallet alone by then (testnet, with a key standing in for the wallet).
- **No reverse lookup on chain.** Address → name goes through the registry's indexer (`/v1/accounts/by-address/{address}`). The token on the address says the same.
- **Mainnet.** Account names are live (read 2026-12-19): the root is `CDU4M3LDIOUJJ5F3YXKJ4EJEP5VPRPG6N2LJ5HOQIMN7MNGL3NS3EGUY`, and its `unverified`, `CDGXRABY27IUZ5Q5TCA3ALKMJL3QQYUHSD2K5M3APXPSJLCDPVZBZ6OJ`, has the functions of testnet's and no manager.
- **Testnet ids.** The registry's root is `CAAXJETKPYAATU4HVVQUTE2FFBULNFGZNEOC3MS635U5K3GZLAY2HI4M`, and its `unverified` is `CDBL7MNO7UI5OAAIC67UIWKQ4P3S6RVQSFCQXUHUW6TOFCXSYRPNHY4S`. Gaudy's testnet NFT contract is the one `campaign.toml` names, with the keys `gaudy-admin-testnet` and `gaudy-operator-testnet` in the stellar CLI. The local checkout `~/Documents/Code/Aha/stellar-registry-contracts` is behind and was left alone.

## `token_uri` and IPFS

As SEP-50 v0.2.0 describes:

- The contract keeps each token's metadata CID, fixed at mint, and one base for all of them that the admin sets (`set_uri_base`): `token_uri(id)` is the base and the CID. The base is Filebase's gateway for now, `https://ipfs.filebase.io/ipfs/`, which every wallet opens; the admin moves every token behind `ipfs://` in one call, as the SEP prefers ("SHOULD support `ipfs://`"), once wallets read it.
- The metadata is JSON in the SEP's schema, without the token's id, so it is rendered and pinned before the mint:
  - `name`: `GAUDY · <word>`;
  - `description`;
  - `image`: the gateway and the image's CID;
  - `external_url`: the address on gaudy.dev;
  - `attributes`: one `{ "trait_type", "value" }` per trait: crew, level, tier, word and each luck slot, named from the manifest.
- **Resolving.** The contract gives the URI, a gateway turns `ipfs://` into HTTPS, and the JSON gives the image the same way. YOURS only links the picture on the gateway, which the Privacy notice names.
- Anyone holding the manifest a token was drawn with, and its art, can rebuild every image from the chain's fields and check it against the pinned one.

## Austrian and EU rules

Research, not legal advice.

**Gambling (GSpG §§ 1, 2).** No ruling on NFTs was found.
- **The closest analogy:** the WKO's guidance on mystery boxes. Selling the box the customer chose is mostly not an "Ausspielung", but a box assigned by chance through an algorithm can be one. Every box must hold goods.
- **What counts as a stake:**
  - the BMF treats a required purchase as one;
  - the VwGH counts any payment in connection with taking part;
  - the VwGH also counts a prize when others provide it.
- **The FIFA packs ruling** of the OGH (6 Ob 228/24h, December 2025) rests on the game around the packs, and Gaudy has no game.
- **So no blind mint.** The buyer sees the whole NFT before paying, and chance only decides what is offered, as the feed already does. Binding the token to its address makes reselling a draw harder, but an account can still be sold with its token.
- **An NFT that comes with the address is not free of it.** The address is paid for, and the VwGH counts any payment connected with taking part. So the NFT is shown before paying.
- **It may also count as a promotional game.** Prize draws open to the Austrian public without a stake pay a 5 % levy (§ 58 (3) GSpG; VfGH G 120/2016). With the whole NFT shown before the buyer chooses, nothing is drawn after paying. The lawyer confirms that too.

**A DAO is no shield.**
- An unincorporated DAO counts as a GesbR (§§ 1175 ff. ABGB): no legal personality, and its members are personally and jointly liable.
- The GSpG and the courts look at who in fact runs an offer. With a Tansu DAO we control, the GmbH stays the operator. People may become personally liable where today the GmbH's liability is limited.
- So the GmbH stays the seller.

**MiCA**, from ESMA's final guidelines (ESMA75-453128700-1323, 19 March 2025, applying from 18 May 2025):
- **Guideline 7 (¶ 63):** crypto-assets that cannot be transferred to other holders are outside MiCA, and so are unique ones. The sentence pairs "non-transferable" with "only accepted" by the issuer or offeror, a reading that fits loyalty points. The lawyer confirms it covers a token bound to its account.
- **Guideline 8 (¶¶ 65–70):** unique collectibles are outside MiCA.
  - Uniqueness needs distinct characteristics or rights, not just a token id. The indicators are rarity, utility and rights.
  - A token whose value comes from comparison with the rest of its series, one trading price for all for instance, is not unique.
  - The draft's "large series" indicator survives only as a footnote to that test.
- **The fit:** each token has its own address, word and traits.
- **Trading does not decide it.** ¶ 71 says whether a token can be traded does not decide whether it is unique, so binding it to the address does not help there. It helps elsewhere: ¶¶ 28–30 say a token that cannot be transferred is not a transferable security.
- **Open question:** whether selling an account that carries a token counts as transferring the token.

**VAT.** The BMF taxes NFTs under the general rules, not as crypto. Gaudy charges Austria's 20 % today.
- **The EU threshold:** once B2C electronic services to consumers in other EU countries pass €10,000 a year, VAT is due in each buyer's country through the OSS, and the buyer's country must be established. Anonymous wallets make that hard.
- **The NFT:** the tax adviser says whether its value counts in the address's price.

**Consumer law (FAGG).** Withdrawal works as it does for addresses: consent, acknowledgement, confirmation.

**Privacy.** The server sees the address, the wallet, the hunt's text, the session and the IP, for rate limits. The IPFS gateway sees which tokens a visitor looks at.

## Art and IP

These notes come from looking at the first art, `h-head0-0`, `h-head5-2` and `f-head0-1` in `layers/`. The redrawn crews follow them (`tools/studio/`).

- **The ibex's default face is the strongest BAYC cue.** Its default eye is a half-lidded, deadpan "bored" one (`eye='bored'`, the default in `hut.py` and `saints.py`), with a smirk, in a three-quarter bust on a flat background. That is BAYC's formula. The species differs, but the expression echoes. Make another expression the default and rename the trait. Keep a half-lidded eye at most as one rare eye among many.
- **Molten echoes MAYC's melting mutants:** fully green, dripping all over. Gaudy's acid and drips came first (`web/drips.js`, the painter splash), so keep that history in git as provenance. Keep the drip in Gaudy's own shapes, and never call it a serum or a mutation.
- **Check the shipped trait names** against BAYC's and MAYC's on-chain trait lists:
  - Ibex: jumper, puffer, rope, hoodie, camo; goggles, felt hat, headlamp; earring; edelweiss and straw.
  - Anglerfish: oilskin, stripes, peacoat, aloha, camo; patch, bucket, diver; hook, plaster.
  - BAYC has earrings among its categories. Likely overlaps: a striped tee, a Hawaiian shirt, a puffy vest, an eyepatch, a fisherman's hat.
- **The build's deny list** catches the obvious words. A person checks the rest.
- **Names.** "Gargoyle Business Club" and "The Ibex Club" are existing NFT projects. Avoid "Gutter": Gutter Cat Gang uses it.
- **Trademark is Yuga's weapon.** In July 2025 the Ninth Circuit held NFTs to be goods under the Lanham Act (Yuga v. Ripps, sent back to trial). Clear the collection's name at EUIPO, WIPO and USPTO, and consider registering GAUDY in class 9.
- **AI cuts both ways.**
  - Made with AI does not mean safe: infringement is about similarity, not origin.
  - Output made by AI alone has no copyright in the EU or the US (Thaler v. Perlmutter, D.C. Cir., March 2025; certiorari denied March 2026), so copies may be hard to stop.
  - The art is code written with an AI at the owner's direction. Record the owner's choices.
  - The licence is ChimpDAO's, as for its chi1 collection: the name, logo and artwork remain their owners', and a holder may hold the NFT and show its picture (the Terms). Nothing about it is in the metadata.
- **An IP lawyer** looks at the final trait sheet and the name.

## Documents

- **The Terms and the Privacy notice** (`web/legal/`) cover the campaign and testnet.
- **The receipt** names the NFT and the name the server delivered. The books (`gaudy ledger`) do not: they record money, and the NFT comes free.

## Tests

The stories run on testnet, against the real contracts, registry and server:

- `make nft-smoke`: the contracts with the real registry, freshly deployed.
- `make campaign-smoke`: `G` and `C` sales through the server, and the payments that buy nothing.
- `make campaign-e2e`: the campaign in a browser (`web/e2e/campaign.spec.ts`).
- `cargo test` in `contracts/`: what no story reaches, such as the supply's end, a pause, and who may call what.
- `cargo test -p nft`: the build refuses a folder with a missing file, a layer of another size or a denied name.

## Sources

- SEP-50, Non-Fungible Tokens, v0.2.0: https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0050.md
- Stellar Registry guide: https://stellarscaffold.org/docs/registry
- Registry account names, discussion #2070: https://github.com/orgs/stellar/discussions/2070
- ESMA guidelines, 19 March 2025: https://www.esma.europa.eu/sites/default/files/2025-03/ESMA75453128700-1323_Guidelines_on_the_conditions_and_criteria_for_the_qualification_of_CAs_as_FIs.pdf
- FMA on NFTs and MiCA: https://www.fma.gv.at/en/cross-sectoral-topics/markets-in-crypto-assets-regulation-micar/non-fungible-tokens-nfts/
- WKO, mystery boxes and gambling law: https://www.wko.at/handel/gluecksspielrechtliche-aspekte-von-mystery-boxen
- BMF, gambling monopoly FAQ: https://www.bmf.gv.at/themen/gluecksspiel-spielerschutz/gesetzliche-grundlagen-gluecksspiel/faq-gluecksspielmonopol.html
- VwGH Ro 2015/16/0024: https://www.ris.bka.gv.at/JudikaturEntscheidung.wxe?Abfrage=Vwgh&Dokumentnummer=JWT_2015160024_20171019J00
- LVwG Oberösterreich, purchase-linked games: https://www.lvwg-ooe.gv.at/11358.htm
- VfGH G 120/2016: https://linda.lindeverlag.at/Dokument/585654/
- OGH 6 Ob 228/24h, loot boxes: https://rechtsanwalt-wien.com/ut-lootboxen-ogh-urteil-kein-gluecksspiel-oesterreich/
- DAOs as a GesbR, JKU Linz: https://epub.jku.at/obvulihs/download/pdf/7761342
- DAOs, Gleiss Lutz: https://www.gleisslutz.com/en/news-events/know-how/daos-companies-metaverse-and-web3
- BMF, tax on crypto-assets: https://www.bmf.gv.at/themen/steuern/sparen-veranlagen/steuerliche-behandlung-von-kryptowaehrungen.html
- OpenZeppelin Stellar non-fungible tokens: https://docs.openzeppelin.com/stellar-contracts/tokens/non-fungible/non-fungible
