// A pool of grinder workers sharing one compiled module. The module is
// fetched and compiled once, then posted to every worker: there is no
// SharedArrayBuffer on the host, so each worker has its own instance.

export function poolSize() {
  const cores = navigator.hardwareConcurrency || 2;
  const phone = navigator.userAgentData?.mobile ?? /Android|iPhone|iPad|Mobi/.test(navigator.userAgent);
  return Math.max(1, Math.min(cores - 1, phone ? 4 : 8));
}

export async function createPool({ wasmUrl, glueUrl, size = poolSize() }) {
  const module = await WebAssembly.compileStreaming(fetch(wasmUrl));
  const listeners = new Set();
  const workers = Array.from({ length: size }, () => new Worker(new URL('./worker.js', import.meta.url), { type: 'module' }));

  const ready = Promise.all(
    workers.map(
      (worker, i) =>
        new Promise((resolve, reject) => {
          const t0 = performance.now();
          worker.onmessage = ({ data }) => {
            if (data.type === 'ready') resolve({ build: data.build, ms: performance.now() - t0 });
            else if (data.type === 'fault') reject(new Error(data.message));
            for (const listener of listeners) listener(i, data);
          };
          worker.onerror = (event) => reject(new Error(event.message));
          worker.postMessage({ type: 'init', module, glue: glueUrl });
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
    start(job, count = size) {
      workers.forEach((worker, i) => worker.postMessage(i < count ? { type: 'start', ...job } : { type: 'stop' }));
    },
    stop() {
      for (const worker of workers) worker.postMessage({ type: 'stop' });
    },
    close() {
      for (const worker of workers) worker.postMessage({ type: 'close' });
      listeners.clear();
    },
  };
}
