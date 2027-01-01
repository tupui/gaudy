# Design

What the page looks like and why. The values live in `web/theme.css`; this says
what they are for. Every screen is drawn on the design canvas, and AGENTS.md
(Design) says how the canvas and the code stay in sync.

## Screens

| Screen | What it is |
|---|---|
| Splash | Every load opens on it. ENTER leads to the feed. Once the last NFT is out it says so, and leads to the gallery and YOURS. |
| FEED | The live drop: the hunt, then one find a second or so. The only screen that grinds, unless a hunt runs. |
| GALLERY | Every NFT that is out, newest first, with the count out and left. Two crews and five levels filter it. THE LORE opens the painter's and the crews' story: a way down from Everest base camp to the sea floor, an altimeter beside BACK, and at each stop a piece of the art, worn by a member, with its odds and one fact. At sea level the reader pours the five levels on both crews. A press on a member draws another one. While some are left, the first tile leads to the hunt. |
| YOURS | What the connected wallet bought in the last year: picture, word, date. A tap opens the card. The wallet's address, top right on every view, opens DISCONNECT. |
| The card | One address. The same layout buys it, shows it to its owner, and shows it in the gallery. |
| Help | Opens over any screen from "?", on the part for the card's kind, and closes back onto it. |

The browser's Back does what Escape does: out of the topmost thing, never out
of the site while something is open. The feed holds still under a card.

FEED, YOURS and "?" are on every screen after the splash, and GALLERY while a
campaign runs. FEED goes once the last NFT is out. A card has
the way back, the wallet and "?" instead.

## The card

The picture, then the address: its word as wide as the column, in acid, with
drips. The kind letter, and one more if it comes first, stand with the word; the
rest is two rows in the same face, as wide, tight under it, or above it for a
word at the end. The acid runs down over them and ends at their foot; COPY
ADDRESS gives every character.

- **To buy:** what it is, one line on the NFT (level, crew, how many are left,
  name), the price, the consent, one button, and How it works, which opens
  Help on this kind of address. No sentence explains a button.
- **Yours:** the same card stamped YOURS, right after paying and later. An
  account has COPY ADDRESS and NEW TX, which opens it in Stratum, a contract
  COPY ADDRESS and COPY DEPLOY COMMAND. Watch, Share, Receipt and Transaction
  are links. Outside a campaign, a contract's card shows its salt right after
  the sale.
- **In the gallery:** public facts only, COPY ADDRESS, Watch and Share.
- **A sale that did not happen:** a stamp over the address, why, and TRY AGAIN
  where that can work (`docs/sale.md`).

On a phone the picture is on top and shrinks, down to 140 px, and the
button sticks to the bottom of the screen. Held sideways, a phone keeps the two
columns and nothing sticks. An address without an NFT has no picture.

## Rules

- XLM is large, the euro small beside it. Feed rows carry no price.
- "Nothing moved" shows only when it is certain. A read that failed says "The
  network did not answer.", never zero or nothing.
- Text on screen is facts in few words. Help is the exception: it explains.
- Acid is the word, the one action that spends money, and what is on now.
  Hazard orange is loss and danger. Gold is legendary and rare.
- Rubik Mono One shouts, Anonymous Pro reads. Both are monospace.
- Controls are 52 px high, the card's main buttons 64 px, with 2 px borders and
  square corners. No gradients but the hazard tape.
- The feed's column is 960 px wide, everything else's 1184 px. The phone's
  layout holds up to 900 px.
- With reduced motion nothing drips, melts or slams.
- Escape closes what is on top, then leads back to the feed. Space pauses the
  feed.
