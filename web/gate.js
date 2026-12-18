/* The splash gate, before the first paint: every load opens on the splash, a
   reload too; ?card renders the 1200×630 social card. splash.js draws it;
   theme.css hides the shop meanwhile. A classic script of its own, loaded in
   index.html's head: the CSP allows no inline script. */
(() => {
  const d = document.documentElement;
  const params = new URLSearchParams(location.search);
  // ?network=testnet: the same page on testnet, with its module (app.js) and
  // its marker. Without it, the network the page was served with: mainnet.
  const network = params.get('network');
  if (network === 'testnet' || network === 'mainnet') d.dataset.network = network;
  if (params.has('card')) { d.dataset.splash = 'card'; return; }
  d.dataset.splash = 'on';
  const art = document.createElement('link');
  art.rel = 'preload';
  art.as = 'image';
  art.href = './assets/painter.webp';
  document.head.append(art);
  // If app.js failed and no splash was drawn by the time the page has loaded,
  // show the drop rather than a hidden one.
  addEventListener('load', () => {
    if (d.dataset.splash === 'on' && !document.querySelector('.splash')) delete d.dataset.splash;
  });
})();
