// Pending C sales in IndexedDB, so a salt survives a closed tab. A record is
// written only when the buyer signs, deleted once the sale is settled, and
// dropped a day after its transaction's max time in any case.

const DB = 'gaudy';
const STORE = 'escrows';
const GRACE_SECS = 86_400;

function open(indexedDB) {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(STORE, { keyPath: 'hash' });
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

function run(db, mode, act) {
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE, mode);
    const request = act(tx.objectStore(STORE));
    tx.oncomplete = () => resolve(request?.result);
    tx.onerror = () => reject(tx.error);
  });
}

export function createEscrows({ indexedDB = globalThis.indexedDB, now = () => Date.now() } = {}) {
  let db;
  const ready = () => (db ??= open(indexedDB));
  return {
    async put(record) {
      await run(await ready(), 'readwrite', (store) => store.put(record));
    },
    async delete(hash) {
      await run(await ready(), 'readwrite', (store) => store.delete(hash));
    },
    /** Every record still worth settling; older ones are dropped. */
    async all() {
      const records = (await run(await ready(), 'readonly', (store) => store.getAll())) ?? [];
      const live = [];
      for (const record of records) {
        if (now() / 1000 > record.maxTime + GRACE_SECS) await this.delete(record.hash);
        else live.push(record);
      }
      return live;
    },
  };
}

/** The same interface in memory, for Node. */
export function memoryEscrows() {
  const records = new Map();
  return {
    async put(record) {
      records.set(record.hash, record);
    },
    async delete(hash) {
      records.delete(hash);
    },
    async all() {
      return [...records.values()];
    },
  };
}
