// GitHub's OAuth device flow, done on the browser's behalf (RENDEZVOUS.md section 4).
// GitHub's device-flow endpoints don't answer web pages (no CORS), so the game
// asks rendezvous instead:
//
//   POST /auth/device              -> { device_code, user_code, verification_uri, expires_in, interval }
//   POST /auth/token {device_code} -> { access_token } once approved,
//                                     or { error: "authorization_pending" | "slow_down" | "expired_token" | "access_denied", interval? }
//
// Rendezvous holds only the OAuth App's client ID (no secret), asks for no
// scopes, passes the token straight back and keeps nothing.

import type { IncomingMessage, ServerResponse } from "node:http";

export interface DeviceFlowOptions {
  /** The OAuth App's client ID. Empty: sign-in answers 503 "sign_in_not_configured". */
  clientId: string;
  /** Overridden in tests. */
  github?: string;
}

/** Handles `/auth/*` and the health check; answers false for anything else. */
export type HttpHandler = (req: IncomingMessage, res: ServerResponse) => boolean;

const CORS = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
  "Access-Control-Allow-Headers": "Content-Type",
  "Access-Control-Max-Age": "600",
};

function reply(res: ServerResponse, status: number, body: unknown) {
  res.writeHead(status, { ...CORS, "Content-Type": "application/json" });
  res.end(JSON.stringify(body));
}

async function readJson(req: IncomingMessage): Promise<Record<string, unknown>> {
  let raw = "";
  for await (const chunk of req) {
    raw += chunk;
    if (raw.length > 4096) throw new Error("body too large");
  }
  if (!raw) return {};
  const v = JSON.parse(raw) as unknown;
  return v && typeof v === "object" ? (v as Record<string, unknown>) : {};
}

const pick = (o: Record<string, unknown>, keys: string[]) =>
  Object.fromEntries(keys.filter((k) => o[k] !== undefined).map((k) => [k, o[k]]));

export function deviceFlow(opts: DeviceFlowOptions): HttpHandler {
  const github = opts.github ?? "https://github.com";

  const askGitHub = async (path: string, form: Record<string, string>) => {
    const res = await fetch(`${github}${path}`, {
      method: "POST",
      headers: {
        Accept: "application/json",
        "Content-Type": "application/x-www-form-urlencoded",
        "User-Agent": "phoenix-rendezvous",
      },
      body: new URLSearchParams(form).toString(),
      signal: AbortSignal.timeout(8000),
    });
    if (!res.ok) throw new Error(`GitHub answered ${res.status}`);
    return (await res.json()) as Record<string, unknown>;
  };

  return (req, res) => {
    const path = (req.url ?? "/").split("?")[0];
    if (req.method === "GET" && path === "/") {
      res.writeHead(200, { ...CORS, "Content-Type": "text/plain" });
      res.end("Phoenix Rising rendezvous\n");
      return true;
    }
    if (path !== "/auth/device" && path !== "/auth/token") return false;
    if (req.method === "OPTIONS") {
      res.writeHead(204, CORS);
      res.end();
      return true;
    }
    if (req.method !== "POST") {
      reply(res, 405, { error: "method_not_allowed" });
      return true;
    }
    if (!opts.clientId) {
      reply(res, 503, { error: "sign_in_not_configured" });
      return true;
    }

    void (async () => {
      try {
        if (path === "/auth/device") {
          const g = await askGitHub("/login/device/code", { client_id: opts.clientId, scope: "" });
          if (typeof g.device_code !== "string") return reply(res, 502, { error: "github_error", ...pick(g, ["error"]) });
          return reply(res, 200, pick(g, ["device_code", "user_code", "verification_uri", "expires_in", "interval"]));
        }
        const body = await readJson(req);
        if (typeof body.device_code !== "string") return reply(res, 400, { error: "device_code_missing" });
        const g = await askGitHub("/login/oauth/access_token", {
          client_id: opts.clientId,
          device_code: body.device_code,
          grant_type: "urn:ietf:params:oauth:grant-type:device_code",
        });
        if (typeof g.access_token === "string") return reply(res, 200, { access_token: g.access_token });
        return reply(res, 200, pick(g, ["error", "interval"]));
      } catch (e) {
        reply(res, 502, { error: "github_unreachable", detail: (e as Error).message });
      }
    })();
    return true;
  };
}
