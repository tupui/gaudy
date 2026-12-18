/**
 * The splash's art while a campaign runs: GAUDY the painter, the artist who
 * drips acid on chain, and under his melting head one of the campaign's ibex,
 * whole, taking his acid level by level.
 *
 * The painter, his find and its poster are art-painter.js's; his coat fades
 * into the dark so the ibex stands clear. The ibex is the campaign's own
 * splash art (./campaign/splash/ibex-<level>.webp, written by the folder's
 * tools/splash.py), not a sale's. It goes from Clean to Molten; with reduced
 * motion it stays molten. The campaign's lore sits in the dark beside him,
 * over the find.
 *
 * Plugs into createSplash({ art: ibexArt({ painter, ready }) }): `ready`
 * resolves to `{ campaign }` once the module has loaded. Styles in theme.css.
 */

/** How long each level shows. */
const STEP_MS = 1400;

const frame = (level) => `./campaign/splash/ibex-${level}.webp`;

export function ibexArt({ painter, ready }) {
  let timer = 0;

  return {
    mount(root, ctx) {
      painter.mount(root, ctx);
      root.classList.add('is-campaign');

      const ibex = document.createElement('img');
      ibex.className = 'ibex';
      ibex.alt = '';
      ibex.decoding = 'async';
      const lore = document.createElement('div');
      lore.className = 'ibex-lore';
      // in front of him, and the lore before the find
      root.querySelector('.painter').after(ibex);
      root.prepend(lore);

      ready.then(({ campaign }) => {
        if (!campaign) return;
        if (ctx.line) ctx.line.textContent = campaign.line;
        lore.replaceChildren(...campaign.lore.map((text) => Object.assign(document.createElement('p'), { textContent: text })));
        const top = campaign.levels.length - 1;
        const show = (n) => {
          ibex.src = frame(n);
          ibex.alt = `An ibex under GAUDY's acid: ${campaign.levels[n]}`;
        };
        if (ctx.reduced || ctx.card) return show(top);
        // every frame fetched once, before the first change
        for (let n = 0; n <= top; n++) new Image().src = frame(n);
        let n = 0;
        show(n);
        timer = setInterval(() => show((n = (n + 1) % (top + 1))), STEP_MS);
      }).catch(() => {});
    },

    show(hit) {
      painter.show(hit);
    },

    stop() {
      clearInterval(timer);
      painter.stop();
    },
  };
}
