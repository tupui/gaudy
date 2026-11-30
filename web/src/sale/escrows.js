// Pending C sales in IndexedDB, so a salt survives a closed tab. A record is
// written when the buyer signs and gains the chain's answer once the payment
// lands (`sale/contract.js`). It is deleted when the buyer closes the salt's
// card, or when the chain says the payment never lands; nothing else
// removes it.

const DB = 'gaudy';
const STORE = 'escrows';

function open() {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(STORE, { keyPath: 'hash' });
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

/** Each call opens the database anew: a browser may drop a connection, and a kept one never comes back. */
async function run(mode, act) {
  const db = await open();
  try {
    return await new Promise((resolve, reject) => {
      const tx = db.transaction(STORE, mode);
      const request = act(tx.objectStore(STORE));
      tx.oncomplete = () => resolve(request.result);
      // A failed request aborts too; only an abort always fires, and has the error.
      tx.onabort = () => reject(tx.error ?? new Error('the browser could not save the sale'));
    });
  } finally {
    db.close();
  }
}

export function createEscrows() {
  return {
    put: (record) => run('readwrite', (store) => store.put(record)),
    delete: (hash) => run('readwrite', (store) => store.delete(hash)),
    all: () => run('readonly', (store) => store.getAll()),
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
