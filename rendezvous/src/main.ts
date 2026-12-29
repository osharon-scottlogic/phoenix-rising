// Entry point. Settings come from the environment (RENDEZVOUS.md section 3 and 4):
//   PORT                  listen port (default 8787)
//   RENDEZVOUS_ALLOW      comma-separated GitHub logins allowed in (default: anyone)
//   RENDEZVOUS_DEV_AUTH=1 accept "dev:<login>" tokens without GitHub. Local use only.
//   GITHUB_CLIENT_ID      the OAuth App used for the device-flow sign-in (default below)

import { devVerifier, githubVerifier } from "./auth.ts";
import { deviceFlow } from "./device-flow.ts";
import { RENDEZVOUS_PROTOCOL } from "./protocol.ts";
import { startRendezvous } from "./server.ts";

const port = Number(process.env.PORT ?? 8787);
const dev = process.env.RENDEZVOUS_DEV_AUTH === "1";
const allow = (process.env.RENDEZVOUS_ALLOW ?? "")
  .split(",")
  .map((s) => s.trim())
  .filter(Boolean);

// The game's GitHub OAuth App (device flow ticked). A client ID is not a secret.
const DEFAULT_CLIENT_ID = "";
const clientId = process.env.GITHUB_CLIENT_ID ?? DEFAULT_CLIENT_ID;

const server = await startRendezvous({
  port,
  verify: dev ? devVerifier : githubVerifier(),
  allow,
  http: deviceFlow({ clientId }),
});
console.log(`rendezvous (protocol ${RENDEZVOUS_PROTOCOL}) listening on port ${server.port}`);
if (dev) console.log("WARNING: RENDEZVOUS_DEV_AUTH is on, anyone can sign in as anyone");
if (!clientId) console.log("GITHUB_CLIENT_ID is not set: the game's GitHub sign-in won't work here");
if (allow.length > 0) console.log(`allow list: ${allow.join(", ")}`);

for (const sig of ["SIGINT", "SIGTERM"] as const) {
  process.on(sig, () => void server.close().then(() => process.exit(0)));
}
