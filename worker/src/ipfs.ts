// Pins a token's files on IPFS through Filebase's Kubo RPC (one bucket's
// token, FILEBASE_TOKEN): each file a one-block CAR whose root the module
// computed from the bytes, so the id pinned is the one anyone recomputes.
// The answer must name that very id with no pin error, and the pin must then
// be listed, before the mint records it.

import { secret } from "./networks";

const RPC = "https://rpc.filebase.io/api/v0";
const TIMEOUT_MS = 60_000;

async function call(env: Env, path: string, body?: FormData): Promise<string> {
  const response = await fetch(`${RPC}${path}`, {
    method: "POST",
    headers: { authorization: `Bearer ${secret(env, "FILEBASE_TOKEN")}` },
    body,
    signal: AbortSignal.timeout(TIMEOUT_MS),
  });
  const text = await response.text();
  if (!response.ok) throw new Error(`IPFS ${path.split("?")[0]}: ${response.status} ${text.slice(0, 200)}`);
  return text;
}

/** Pins `car`, whose root is `cid`; throws unless the service pinned exactly that. */
export async function pin(env: Env, car: Uint8Array, cid: string): Promise<void> {
  const form = new FormData();
  form.append("file", new Blob([car], { type: "application/vnd.ipld.car" }), `${cid}.car`);
  const answer = await call(env, "/dag/import?pin-roots=true", form);
  // One JSON object per line; the root's names the id it pinned.
  const roots = answer
    .split("\n")
    .filter((line) => line.trim())
    .map((line) => JSON.parse(line) as { Root?: { Cid?: { "/": string }; PinErrorMsg?: string } })
    .filter((o) => o.Root);
  const root = roots.find((o) => o.Root?.Cid?.["/"] === cid);
  if (!root || root.Root?.PinErrorMsg) throw new Error(`IPFS did not pin ${cid}: ${answer.slice(0, 200)}`);
  const listed = await call(env, `/pin/ls?arg=${cid}&type=recursive`);
  if (!listed.includes(cid)) throw new Error(`IPFS does not list ${cid} as pinned`);
}
