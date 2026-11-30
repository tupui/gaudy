// A pool of workers sharing one compiled module. The module is fetched and
// compiled once, then posted to every worker: the host sends no COOP/COEP
// headers, so there is no SharedArrayBuffer and each worker has its own
// instance. `request` sends one message and resolves with the worker's reply
// carrying the same `id`, or rejects with the module's error, `name` kept.

const MOBILE = /Android|iPhone|iPad|Mobi/;

/** A phone or a tablet. An iPad calls itself a Mac, but no Mac has a touch screen. */
export function handheld() {
  const { userAgent, userAgentData, maxTouchPoints } = navigator;
  return userAgentData?.mobile || MOBILE.test(userAgent) || (/Macintosh/.test(userAgent) && maxTouchPoints > 1);
}

export function poolSize() {
  const cores = navigator.hardwareConcurrency || 2;
  const phone = navigator.userAgentData?.mobile ?? MOBILE.test(navigator.userAgent);
  return Math.max(1, Math.min(cores - 1, phone ? 4 : 8));
}

export async function createPool({ wasmUrl, glueUrl, worker = new URL('./worker.js', import.meta.url), size = poolSize() }) {
  const module = await WebAssembly.compileStreaming(fetch(wasmUrl));
  const listeners = new Set();
  const waiting = new Map();
  let next = 0;
  const workers = Array.from({ length: size }, () => new Worker(worker, { type: 'module' }));

  const ready = Promise.all(
    workers.map(
      (w, i) =>
        new Promise((resolve, reject) => {
          const t0 = performance.now();
          w.onmessage = ({ data }) => {
            if (data.type === 'ready') resolve({ build: data.build, ms: performance.now() - t0 });
            else if (data.type === 'fault') reject(new Error(data.message));
            if (data.id !== undefined && waiting.has(data.id)) {
              const { resolve: done, reject: fail } = waiting.get(data.id);
              waiting.delete(data.id);
              if (data.error) fail(Object.assign(new Error(data.error.message), { name: data.error.name }));
              else done(data.value);
              return;
            }
            for (const listener of listeners) listener(i, data);
          };
          w.onerror = ({ message }) => w.onmessage({ data: { type: 'fault', message } });
          w.postMessage({ type: 'init', module, glue: glueUrl });
        }),
    ),
  );

  return {
    size,
    ready,
    listen(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    /** Sends `message` to every worker, or to the first `count`; the others stop. */
    start(message, count = size) {
      workers.forEach((w, i) => w.postMessage(i < count ? { type: 'start', ...message } : { type: 'stop' }));
    },
    post(i, message) {
      workers[i].postMessage(message);
    },
    broadcast(message) {
      for (const w of workers) w.postMessage(message);
    },
    request(i, message) {
      const id = ++next;
      return new Promise((resolve, reject) => {
        waiting.set(id, { resolve, reject });
        workers[i].postMessage({ ...message, id });
      });
    },
    stop() {
      for (const w of workers) w.postMessage({ type: 'stop' });
    },
    /** Ends every worker: for the bench, whose workers answer `close`. */
    close() {
      for (const w of workers) w.postMessage({ type: 'close' });
      listeners.clear();
    },
  };
}
