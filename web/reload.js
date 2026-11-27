/**
 * The service worker, and the reload a new version brings, as in ghostsig.
 *
 * A deploy is a new worker (sw.js, written by pwa.ts at the end of the build):
 * it installs the new release whole, takes over, and the page reloads into it,
 * which opens on the splash again. A reload that would lose something waits:
 * `busy` says when (a grab on the stage, a hunt), and the page calls
 * reloadIfPending() once it is over; the periodic check retries too. The first
 * install has nothing to replace. The browser looks for a new worker only when
 * the page loads, so an open page asks every few minutes and on coming back.
 * Without a secure context or service workers, nothing happens.
 */

/** How often an open page asks whether a new version is out. */
const CHECK_MS = 5 * 60_000;

let pending = false;
let busy = () => false;

/** Whether a new version is installed and waits for the page to be free. */
export const isReloadPending = () => pending;

/** Reloads into the new version if one waits and nothing is in progress. */
export function reloadIfPending() {
  if (!pending || busy()) return;
  pending = false;
  location.reload();
}

/** Registers ./sw.js. `busy` returns true while a reload would lose something. */
export function startReload({ busy: isBusy = () => false } = {}) {
  busy = isBusy;
  if (!('serviceWorker' in navigator) || !window.isSecureContext) return;
  let hadWorker = Boolean(navigator.serviceWorker.controller);
  navigator.serviceWorker.addEventListener('controllerchange', () => {
    if (!hadWorker) { hadWorker = true; return; }
    pending = true;
    reloadIfPending();
  });
  navigator.serviceWorker.register('./sw.js').then((registration) => {
    const check = () => { reloadIfPending(); registration.update().catch(() => {}); };
    setInterval(check, CHECK_MS);
    document.addEventListener('visibilitychange', () => { if (!document.hidden) check(); });
  }).catch(() => {});
}
