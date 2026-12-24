// What the Worker and the desks both need of a call.

import type { Context } from "hono";

export const refuse = (c: Context, status: 400 | 403 | 404 | 409 | 410 | 429 | 503, error: string, detail?: string) =>
  c.json({ error, detail }, status);

/** A client is known by its IP, an IPv6 client by its /56, what one household gets. */
export function client(c: Context): string {
  const ip = c.req.header("cf-connecting-ip") ?? "local";
  if (!ip.includes(":")) return ip;
  const [head = "", tail] = ip.toLowerCase().split("::");
  const groups = head ? head.split(":") : [];
  while (tail !== undefined && groups.length < 4) groups.push("0");
  return groups.slice(0, 4).map((g, i) => (parseInt(g, 16) & (i === 3 ? 0xff00 : 0xffff)).toString(16)).join(":");
}
