// The campaign's server (worker/): the session's luck, a sale's claim, its
// payment and its delivery. Asked only while a card is open or a sale is
// being delivered; the feed never asks it.

/**
 * The tab keeps its session across reloads (sessionStorage), so a reload
 * shows the same luck and opens no new session; closing the tab forgets it.
 * One per network: a tab that moves between them keeps each its own.
 */

function kept(key) {
  try {
    const s = JSON.parse(sessionStorage.getItem(key) ?? 'null');
    return typeof s?.nonce === 'string' && typeof s?.seed === 'string' ? s : null;
  } catch {
    return null;
  }
}

function keep(key, s) {
  try {
    if (s) sessionStorage.setItem(key, JSON.stringify(s));
    else sessionStorage.removeItem(key);
  } catch {
    // A browser that keeps nothing opens a session per page.
  }
}

/** How long a request may take before the server counts as down. */
const TIMEOUT_MS = 15_000;

/** An answer the server gave, with its code: `sessions`, `session`, `taken`, `release`, `price`… */
export class ServerSaid extends Error {
  constructor(status, code) {
    super(code);
    this.name = 'server';
    this.status = status;
    this.code = code;
  }
}

export function createCampaign({ gaudy, server }) {
  const { network } = gaudy.site();
  const { nft } = gaudy.campaign();
  const key = `gaudy-campaign-session-${network}`;
  let session = kept(key) ? Promise.resolve(kept(key)) : null;

  async function ask(method, path, body) {
    let response;
    try {
      response = await fetch(`${server}${path}?network=${network}`, {
        method,
        headers: body ? { 'content-type': 'application/json' } : {},
        body: body && JSON.stringify(body),
        signal: AbortSignal.timeout(TIMEOUT_MS),
      });
    } catch {
      throw new ServerSaid(0, 'down');
    }
    const answer = await response.json().catch(() => ({}));
    if (!response.ok) throw new ServerSaid(response.status, answer.error ?? 'down');
    return answer;
  }

  /** The page's session: its nonce and the seed the server drew for it, one per page. */
  function luck() {
    session ??= (async () => {
      const nonce = gaudy.nonce();
      const { seed } = await ask('POST', '/session', { nonce });
      keep(key, { nonce, seed });
      return { nonce, seed };
    })().catch((error) => {
      session = null;
      throw error;
    });
    return session;
  }

  return {
    luck,

    /** What the server would deliver for `address` to `buyer`, kept until paid. */
    async claim({ address, buyer, hunt }) {
      const { nonce } = await luck();
      return ask('POST', '/claim', { nonce, nft, address, buyer, hunt });
    },

    /**
     * The wallet signed the payment, which goes out next as `hash`, valid
     * until `until`: the server holds its word for it, or says `word`, when
     * another payment buys it.
     */
    hold({ nonce, address, buyer, hash, until }) {
      return ask('POST', '/hold', { nonce, address, buyer, hash, until });
    },

    /**
     * The sale landed: the server checks it on chain and delivers. `nonce`:
     * the session that claimed it; `hunt`: as claimed, so that a C address is
     * deployed even when the server no longer has the claim.
     */
    paid({ nonce, address, hash, salt, hunt, consent }) {
      return ask('POST', '/paid', { nonce, address, hash, salt, hunt, consent });
    },

    /** A sale's delivery as the server has it. */
    sale(address) {
      return ask('GET', `/sale/${address}`);
    },

    /** A session the server no longer knows (it lasts hours): the next ask opens another, with new luck. */
    forget() {
      session = null;
      keep(key, null);
    },
  };
}
