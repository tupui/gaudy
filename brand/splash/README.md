# The splash art

The splash in front of the drop lives in `web/` (`splash.js`, `art-painter.js`, the splash section of `theme.css`, `assets/painter.webp`, `assets/card.png`). This folder keeps what it was made from.

- **Master.** `painter.png`, 1536×864: GAUDY, the melted painter. The page uses `web/assets/painter.webp`, made with `cwebp -q 82 painter.png -o ../../web/assets/painter.webp`.
- **Source.** The Figma file "GAUDY artist options" on the personal team, frame "GAUDY · melted painter": https://www.figma.com/design/0Qu18bh2JlOJoKlQjJeoub. The rejected options are in its version history.
- **Background.** The picture's black is #040402. The page sets `mix-blend-mode: lighten`, which turns it into the void (#050604), so the image has no edge.
- **Card.** `sh brand/splash/render-card.sh` re-renders `web/assets/card.png` from the page's `?card` mode, with the mock running.
- **Icons.** `sh brand/splash/make-icons.sh` writes the app icons into `web/assets/`: the painter's head from `painter.png` (180, 192, 512, and a maskable 512 with room for a launcher's circle) and the dripping G as `favicon-32.png`, palette-reduced with pngquant.
- **Prompt.** Figma AI image generation (gpt-image-2.5-flare), 1200×630 requested, 1536×864 returned:

  > Stylized collectible character illustration, bold thick black outlines, flat cel shading, graphic and iconic rather than realistic. A vain painter, chest up, chin raised arrogantly, in a paint-stained black work jacket, who is no longer human: his whole head has melted into glossy acid-green goo that still holds the shape of a face, the eyes are two hollow glowing sockets, the jaw sags and drips, and one raised hand melts into long drips. Lifeless, mutated, cool, not cute. Strictly limited palette: near-black background #050604, acid green #C6FF1A as the only bright colour, bone white #EEF3E2, muted olive grey #7C886F. Subject in the right half of a wide landscape frame; the left half is empty dark background. No text, no letters, no logos.

  The same prompt gives a different painter each time, so new poses of this one need an illustrator or image-to-image from the master.
