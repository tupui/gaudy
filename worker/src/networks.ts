// The networks this server serves. One server serves every network the campaign
// runs on (campaign.toml) that it holds the keys of: `<NETWORK>_OPERATOR_SECRET`
// and `<NETWORK>_LUCK_KEY`, so testnet's keys never touch mainnet.

import { networks, type Net } from "./module";

export interface Settings {
  /** An operator of the network's NFT contract, which pays its calls' fees. */
  operatorSecret: string;
  /** 64 hex digits: a session's seed is HMAC-SHA256 of its origin under it. */
  luckKey: string;
}

/** A secret of the server, empty when it was never set. */
export const secret = (env: Env, name: string): string => {
  const value: unknown = Reflect.get(env, name);
  return typeof value === "string" ? value : "";
};

export function settings(env: Env, net: Net): Settings {
  const prefix = net.network.toUpperCase();
  return { operatorSecret: secret(env, `${prefix}_OPERATOR_SECRET`), luckKey: secret(env, `${prefix}_LUCK_KEY`) };
}

/** The network `name`, if this server serves it. */
export function serves(env: Env, name: string | undefined): Net | null {
  const net = networks.find((n) => n.network === name);
  if (!net) return null;
  const { operatorSecret, luckKey } = settings(env, net);
  return operatorSecret && luckKey ? net : null;
}
