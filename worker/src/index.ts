// The campaign's server, a Worker in front of one desk per network. Every call
// names its network, `?network=testnet` or `?network=mainnet`: each has its own
// contracts, keys and desk (networks.ts). The Worker lets the call in, and the
// desk answers it (api.ts).

import { Hono, type Context } from "hono";
import { bodyLimit } from "hono/body-limit";
import { cors } from "hono/cors";

import { client, refuse } from "./client";
import type { Net } from "./module";
import { named } from "./networks";

export { Desk } from "./desk";

type App = { Bindings: Env; Variables: { net: Net } };
const app = new Hono<App>();

app.use(
  "*",
  cors({
    origin: (origin, c: Context<App>) => (c.env.APP_ORIGINS.split(",").includes(origin) ? origin : null),
    allowMethods: ["GET", "POST"],
    allowHeaders: ["content-type"],
  }),
);
app.use("*", bodyLimit({ maxSize: 8 * 1024 }));
app.use("*", async (c, next) => {
  const net = named(c.env, c.req.query("network"));
  if (!net) return refuse(c, 400, "network", "?network= names a network the campaign runs on");
  c.set("net", net);
  await next();
});
// Each client a share of calls a minute: the chain reads each call makes stay bounded.
app.use("*", async (c, next) => {
  if (c.req.method === "POST" && c.env.RATE && !(await c.env.RATE.limit({ key: client(c) })).success) {
    return refuse(c, 429, "busy", "too many calls from this client; try again in a minute");
  }
  await next();
});

/** The network's own desk: no sale, session or delivery of one network is in another's. */
app.all("*", (c) => c.env.DESK.getByName(c.var.net.network).fetch(c.req.raw));

export default app;
