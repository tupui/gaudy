/* The splash gate, before the first paint: every load opens on the splash, a
   reload too; ?card renders the 1200×630 social card. splash.js draws it;
   theme.css hides the shop meanwhile. A classic script of its own, loaded in
   index.html's head: the CSP allows no inline script. */
(() => {
  const d = document.documentElement;
  if (new URLSearchParams(location.search).has('card')) { d.dataset.splash = 'card'; return; }
  d.dataset.splash = 'on';
  const art = document.createElement('link');
  art.rel = 'preload';
  art.as = 'image';
  art.href = './assets/painter.webp';
  document.head.append(art);
  // The host may serve a stale app.js for a while after a deploy. If no splash was
  // drawn by the time the page has loaded, show the drop rather than a hidden one.
  addEventListener('load', () => {
    if (d.dataset.splash === 'on' && !document.querySelector('.splash')) delete d.dataset.splash;
  });
})();
