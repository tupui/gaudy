/**
 * The splash's art while a campaign runs: GAUDY the painter, who drips acid
 * on chain, and under him one member of each crew, whole, the two facing each
 * other: Sepp, an ibex of the Last Hut (a `G` account's NFT), up in the
 * thin air under his hand, and Nix, an anglerfish of the Bottom Feeders
 * (a `C` contract's), sunk low in the dark, her lure lit.
 *
 * Once, on load, he melts on them, all of it simulated (src/campaign/melt.js):
 * his eyes light; drops swell at his chin, his palm and his jaw's drips,
 * stretch, pinch off and fall; his chin's onto the crab on Nix's head and his
 * palm's onto Sepp's horn, four each. Each splashes and runs down the member
 * in rivulets, a level further every time; the last covers it from side to
 * side and leaves it Molten, and runs off at its foot. His jaw's fall behind
 * them into the dark. Nix rises out of the dark as they appear. It ends as it
 * stands with reduced motion and on the social card, where nothing moves:
 * both at Molten, as they are drawn.
 *
 * He is drawn as a vector (./campaign/splash/painter.svg, traced from his
 * picture by tools/splash.py) once it has loaded, so the goo and he are the
 * same paint at any size. Every level of a member is an image of its own,
 * stacked in its box; the pour starts once they have all decoded and draws
 * each member, level by level, on a canvas over them.
 *
 * The painter, his find and its poster are art-painter.js's; his coat fades
 * into the dark so the members stand clear. Each member is the campaign's own
 * splash art (./campaign/splash/<crew>-<level>.webp), not a sale's.
 *
 * Plugs into createSplash({ art: ibexArt({ painter, ready }) }): `ready`
 * resolves to `{ campaign }` once the module has loaded. Styles in theme.css.
 */
import { pour } from './src/campaign/melt.js';

const CREWS = ['ibex', 'anglerfish'];
const NAMES = { ibex: 'An ibex', anglerfish: 'An anglerfish' };

const art = (name) => `./campaign/splash/${name}`;
const frame = (crew, level) => art(`${crew}-${level}.webp`);

export function ibexArt({ painter, ready }) {
  let stopped = false;
  let melt = null;

  return {
    mount(root, ctx) {
      painter.mount(root, ctx);
      root.classList.add('is-campaign');

      const members = CREWS.map((crew) => {
        const box = document.createElement('div');
        box.className = `splash-member is-${crew}`;
        box.setAttribute('role', 'img');
        // nothing shows until its first frame does (the card never loads one)
        box.hidden = true;
        return box;
      });
      // in front of him, all in his picture's box so what runs off him lands
      // where it should
      const scene = Object.assign(document.createElement('div'), { className: 'splash-scene' });
      scene.append(...members);
      const painted = root.querySelector('.painter');
      painted.after(scene);
      // his vector takes his picture's place once it can show at once
      if (!ctx.card) {
        const vector = new Image();
        vector.src = art('painter.svg');
        vector.decode().then(() => { if (!stopped) painted.src = vector.src; }, () => {});
      }

      ready.then(async ({ campaign }) => {
        if (!campaign) return;
        ctx.line.textContent = campaign.line;
        // his headline over the dark, and what he does over the find, in the line's place
        if (campaign.pitch && !ctx.card) {
          const title = Object.assign(document.createElement('p'), { className: 'splash-title' });
          title.append(...campaign.title.split('\n').map((text) => Object.assign(document.createElement('span'), { textContent: text })));
          root.prepend(title, Object.assign(document.createElement('p'), { className: 'splash-pitch', textContent: campaign.pitch }));
          ctx.line.hidden = true;
        }
        const top = campaign.levels.length - 1;
        const still = ctx.reduced || ctx.card;
        const layers = CREWS.map((crew, i) => {
          members[i].setAttribute('aria-label', `${NAMES[crew]} under GAUDY's acid: ${campaign.levels[top]}`);
          const imgs = campaign.levels.map((_, n) => Object.assign(document.createElement('img'), { alt: '', src: frame(crew, n) }));
          members[i].append(...imgs);
          return imgs;
        });
        const decoded = (imgs) => Promise.all(imgs.map((img) => img.decode()));
        try {
          // they stand as soon as they can be seen whole, Clean or, standing still, Molten
          await decoded(layers.map((imgs) => imgs[still ? top : 0]));
          if (stopped) return;
          if (still) root.classList.add('is-molten');
          members.forEach((box) => { box.hidden = false; });
          if (still) return;
          await decoded(layers.flat());
          if (stopped) return;
          root.classList.add('is-pouring');
          melt = pour(scene, members.map((el, i) => ({ el, levels: layers[i] })), {
            // it ends as it stands with reduced motion: both at their top level
            done: () => {
              root.classList.replace('is-pouring', 'is-poured');
              root.classList.add('is-molten');
            },
          });
        } catch {
          // a frame that won't decode: no pour, just the members as they end
          root.classList.add('is-molten');
          members.forEach((box) => { box.hidden = false; });
        }
      }).catch(() => {});
    },

    show(hit) {
      painter.show(hit);
    },

    stop() {
      stopped = true;
      melt?.stop();
      painter.stop();
    },
  };
}
