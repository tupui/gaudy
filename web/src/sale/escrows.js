// Pending C sales in IndexedDB, so a salt survives a closed tab. A record is
// written when the buyer signs and gains the chain's answer once the payment
// lands (`sale/contract.js`). It is deleted when the buyer closes the salt's
// card, up for a second or more, once a campaign's server has delivered the
// sale, or when the chain says the payment never lands; nothing else removes
// it.

/**
 * One IndexedDB database per network and per kind of record, each with one
 * store at version 1: mainnet's escrows keep the database every release
 * before them wrote (`gaudy`), and no upgrade ever waits on an open tab.
 */
function databaseOf(network, kind) {
  if (kind === 'escrows') return network === 'mainnet' ? 'gaudy' : `gaudy-${network}`;
  return `gaudy-${kind}-${network}`;
}

/** The store `kind` (its records keyed by `key`) of `network`'s database. */
function storeOf(network, kind, key) {
  const name = databaseOf(network, kind);
  /** The open database. Kept, so that a delete starts at once, as the buyer leaves. */
  let connection = null;

  function open() {
    connection ??= new Promise((resolve, reject) => {
      const request = indexedDB.open(name, 1);
      request.onupgradeneeded = () => request.result.createObjectStore(kind, { keyPath: key });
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
      tx = (await open()).transaction(kind, mode);
    } catch {
      // A browser may drop a connection, and it never comes back: a new one.
      connection = null;
      tx = (await open()).transaction(kind, mode);
    }
    return new Promise((resolve, reject) => {
      const request = act(tx.objectStore(kind));
      // Without waiting for this page's answer to the request: it may be leaving.
      tx.commit();
      tx.oncomplete = () => resolve(request.result);
      // A failed request aborts too; only an abort always fires, and has the error.
      tx.onabort = () => reject(tx.error ?? new Error('the browser could not save the sale'));
    });
  }

  return {
    put: (record) => run('readwrite', (store) => store.put(record)),
    delete: (id) => run('readwrite', (store) => store.delete(id)),
    all: () => run('readonly', (store) => store.getAll()),
  };
}

/** The pending C sales of `network`, by hash. */
export function createEscrows(network) {
  return storeOf(network, 'escrows', 'hash');
}

/**
 * Campaign sales the server has still to deliver, by address: the session's
 * nonce, which only this browser knows and which the server asks for, the
 * name's consent, and the sale's hash once known. Written once the buyer consents,
 * before the wallet signs, so a tab closed at any point leaves enough for a later
 * visit to tell the server; deleted once the server has delivered, or when
 * the sale never landed.
 */
export function createDeliveries(network) {
  return storeOf(network, 'deliveries', 'address');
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
