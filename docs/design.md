# Design

What the page looks like and why. The values live in `web/theme.css`; this says
what they are for.

## Screens

| Screen | What it is |
|---|---|
| Splash | Every load opens on it. ENTER leads to the feed. Once the last NFT is out it says so, and leads to the gallery and YOURS. |
| FEED | The live drop: the hunt, then one find a second or so. The only screen that grinds, unless a hunt runs. |
| GALLERY | Every NFT that is out, newest first, with the count out and left. Two crews and five levels filter it. While some are left, the first tile leads to the hunt. |
| YOURS | What the connected wallet bought in the last year: picture, word, date. A tap opens the card. |
| The card | One address. The same layout buys it, shows it to its owner, and shows it in the gallery. |
| Help | Opens over any screen from "?", on the part for the card's kind, and closes back onto it. |

FEED, GALLERY, YOURS and "?" are on every screen after the splash. A card has
the way back, the wallet and "?" instead.

## The card

The picture, then the address: its word as wide as the column, in acid, with
drips. The kind letter, and one more if it comes first, stand with the word; the
rest is one small line under it, or above it for a word at the end. Drips end
before the next line, so every character stays readable.

- **To buy:** one sentence on what it is, one line on the NFT (level, crew, how
  many are left, name), the price, the consent, one button.
- **Yours:** the same card stamped YOURS, right after paying and later. An
  account has COPY ADDRESS and SEND, a contract COPY ADDRESS and COPY DEPLOY
  COMMAND, with a warning to send nothing there before it has code. Watch,
  Share, Receipt and Transaction are links. A salt the sale delivered is on it.
- **In the gallery:** public facts only, COPY ADDRESS, Watch and Share.
- **A sale that did not happen:** a stamp over the address, why, and TRY AGAIN
  where that can work (`docs/sale.md`).

On a phone the picture is on top and shrinks, down to 200 px, to keep the
button on the screen. An address without an NFT has no picture.

## Rules

- XLM is large, the euro small beside it. Feed rows carry no price.
- "Nothing moved" shows only when it is certain. A read that failed says "The
  network did not answer.", never zero or nothing.
- Text on screen is facts in few words. Help is the exception: it explains.
- Acid is the word, the one action that spends money, and what is on now.
  Hazard orange is loss and danger. Gold is legendary and rare.
- Rubik Mono One shouts, Anonymous Pro reads. Both are monospace.
- Controls are 52 px high with 2 px borders and square corners. No gradients.
- The feed's column is 960 px wide, the card's and the galleries' 1184 px. A
  phone is 720 px or less.
- With reduced motion nothing drips, melts or slams.
- Escape closes what is on top, then leads back to the feed. Space pauses the
  feed.
