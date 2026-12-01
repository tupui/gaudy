// Pending C sales in IndexedDB, so a salt survives a closed tab. A record is
// written when the buyer signs and gains the chain's answer once the payment
// lands (`sale/contract.js`). It is deleted when the buyer closes the salt's
// card, up for a second or more, or when the chain says the payment never
// lands; nothing else removes it.

const DB = 'gaudy';
const STORE = 'escrows';

/** The open database. Kept, so that a delete starts at once, as the buyer leaves. */
let connection = null;

function open() {
  connection ??= new Promise((resolve, reject) => {
    const request = indexedDB.open(DB, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(STORE, { keyPath: 'hash' });
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => {
      connection = null;
      reject(request.error);
    };
  });
  return connection;
}

async function run(mode, act) {
  let tx;
  try {
    tx = (await open()).transaction(STORE, mode);
  } catch {
    // A browser may drop a connection, and it never comes back: a new one.
    connection = null;
    tx = (await open()).transaction(STORE, mode);
  }
  return new Promise((resolve, reject) => {
    const request = act(tx.objectStore(STORE));
    // Without waiting for this page's answer to the request: it may be leaving.
    tx.commit();
    tx.oncomplete = () => resolve(request.result);
    // A failed request aborts too; only an abort always fires, and has the error.
    tx.onabort = () => reject(tx.error ?? new Error('the browser could not save the sale'));
  });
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
