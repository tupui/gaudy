# Splash: integration into web/

The splash is GAUDY, the melted painter (option 5 in the Figma file "GAUDY artist options"). A stranger sees it once, a returning buyer goes straight to the drop, and `?splash` forces it. It lifts like a curtain onto the drop, which boots and streams underneath from the first paint. The study at `brand/splash/` (`/splash/?splash` on the `brand` launch config) runs it in front of the mock drop.

Not wired yet: the app session owns `web/` and `crates/server/`.

## Files

| From `brand/splash/` | To |
|---|---|
| `splash.js`, `art-painter.js` | `web/` |
| `splash.css`, then `painter.css` | appended to `web/theme.css`, in that order |
| `painter.webp` (76 KB; master `painter.png`) | `web/assets/painter.webp` |
| `card.png` (1200×630) | `web/assets/card.png` |

## Steps

1. **Gate.** Paste the `<script>` from the `<head>` of `brand/splash/index.html` into `web/index.html`'s `<head>`, before the stylesheet. It sets `html[data-splash]` before the first paint: `on` for a stranger or `?splash`, `card` for `?card`.
2. **Allowlist.** Add `/splash.js` and `/art-painter.js` to the static routes in `crates/server/src/api.rs` and to the list in `web/mock.ts`. `/assets/*` already covers the image and the card.
3. **app.js.** At the top level:
   ```js
   import { createSplash } from './splash.js';
   import { painterArt } from './art-painter.js';
   const splash = createSplash({
     art: painterArt({ src: './assets/painter.webp' }),
     markSrc: './assets/gaudy.svg',
     onGrab: (hit) => openStage(hit, null),
   });
   ```
   Then feed it from the existing handlers:
   - `onHit(hit)`: `splash.offer(hit)` for G hits
   - `onRate(r)`: `splash.rate(r.keys_per_sec)`
   - `onGone(d)`: `splash.gone(d.address)`
   - the `/config` catch in `boot()`: `splash.down()`, which turns the action into RELOAD

   If grinding moves into Web Workers, call the same four from the worker messages. Without a splash (a returning buyer) `createSplash` returns no-ops, so the calls can stay unconditional.
4. **Keys.** Nothing to change. While the splash is up it captures keydown and keyup on `window` in the capture phase and stops their propagation, so app.js's Space (pause) never fires. It sets `inert` on every other child of `<body>` and clears it on the way out. Enter or Escape lifts the curtain, as do a scroll down and a swipe up.
5. **Footer.** `splash.js` builds the one legal line, Impressum · Privacy · Terms, linking `/legal/*.html`.
6. **Card.** `card.png` is rendered from `/?card` with headless Chrome at 1200×630. The domain is gaudy.dev (bought 2026-11-26). X and Facebook need the image as an absolute URL, so these go in `web/index.html`'s `<head>` as they are, assuming the page is served at the root of gaudy.dev:
   ```html
   <meta property="og:type" content="website">
   <meta property="og:url" content="https://gaudy.dev/">
   <meta property="og:title" content="GAUDY">
   <meta property="og:description" content="Stellar addresses that spell words, ground live.">
   <meta property="og:image" content="https://gaudy.dev/assets/card.png">
   <meta property="og:image:width" content="1200">
   <meta property="og:image:height" content="630">
   <meta property="og:image:alt" content="GAUDY: a painter whose head has melted into acid-green goo">
   <meta name="twitter:card" content="summary_large_image">
   ```

## Checked in the study

1440×900 and 390×844: no sideways scroll, the action in the first screen, the find clear of the painter. Sold, Escape, and the curtain finishing even in a hidden tab (a one-second fallback). Reduced motion (no spinning, no curtain) and server down are handled in the code but not yet re-tested on this version.

Not checkable in the study, because the drop sits in a frame: Space reaching the feed, `inert` on the real shop, the grab opening from the splash, real `gone` events and the real `/config` failure.

## The art, to change it later

- **Source.** Option 5 of the Figma file "GAUDY artist options" on the personal team: https://www.figma.com/design/0Qu18bh2JlOJoKlQjJeoub (frame "GAUDY · melted painter"). The rejected options are gone from the file but stay in its version history.
- **Master.** `painter.png`, 1536×864, exported from that frame. `painter.webp` is made from it with `cwebp -q 82 painter.png -o painter.webp`.
- **Background.** The picture's black is #040402; `painter.css` sets `mix-blend-mode: lighten`, which turns it into the page's #050604, so the image shows no edge.
- **Card.** `sh brand/splash/render-card.sh` re-renders `card.png` from the study with the brand server running.
- **Prompt.** Figma AI image generation (gpt-image-2.5-flare), 1200×630 requested, 1536×864 returned:

  > Stylized collectible character illustration, bold thick black outlines, flat cel shading, graphic and iconic rather than realistic. A vain painter, chest up, chin raised arrogantly, in a paint-stained black work jacket, who is no longer human: his whole head has melted into glossy acid-green goo that still holds the shape of a face, the eyes are two hollow glowing sockets, the jaw sags and drips, and one raised hand melts into long drips. Lifeless, mutated, cool, not cute. Strictly limited palette: near-black background #050604, acid green #C6FF1A as the only bright colour, bone white #EEF3E2, muted olive grey #7C886F. Subject in the right half of a wide landscape frame; the left half is empty dark background. No text, no letters, no logos.

  The same prompt gives a different painter each time, so new poses of this one need an illustrator or image-to-image from the master.
