import { test } from "node:test";
import assert from "node:assert/strict";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { devVerifier } from "../src/auth.ts";
import { deviceFlow } from "../src/device-flow.ts";
import { startRendezvous } from "../src/server.ts";

/** A stand-in for github.com's two device-flow endpoints. */
async function fakeGitHub() {
  let polls = 0;
  const seen: Record<string, string>[] = [];
  const server = createServer(async (req, res) => {
    let raw = "";
    for await (const c of req) raw += c;
    const form = Object.fromEntries(new URLSearchParams(raw));
    seen.push({ path: req.url ?? "", ...form });
    res.writeHead(200, { "content-type": "application/json" });
    if (req.url === "/login/device/code") {
      res.end(
        JSON.stringify({
          device_code: "dc1",
          user_code: "ABCD-1234",
          verification_uri: "https://github.com/login/device",
          expires_in: 900,
          interval: 5,
        }),
      );
    } else if (form.device_code !== "dc1") {
      res.end(JSON.stringify({ error: "expired_token" }));
    } else {
      polls += 1;
      res.end(JSON.stringify(polls < 2 ? { error: "authorization_pending" } : { access_token: "gho_x", scope: "" }));
    }
  });
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  return { url: `http://127.0.0.1:${(server.address() as AddressInfo).port}`, seen, close: () => server.close() };
}

async function withServer(clientId: string, fn: (base: string, seen: Record<string, string>[]) => Promise<void>) {
  const gh = await fakeGitHub();
  const r = await startRendezvous({
    port: 0,
    host: "127.0.0.1",
    verify: devVerifier,
    log: () => {},
    http: deviceFlow({ clientId, github: gh.url }),
  });
  try {
    await fn(`http://127.0.0.1:${r.port}`, gh.seen);
  } finally {
    await r.close();
    gh.close();
  }
}

const post = (url: string, body?: unknown) =>
  fetch(url, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });

test("the device flow: code, pending, then a token, with no scopes and CORS open", () =>
  withServer("cid", async (base, seen) => {
    const d = await post(`${base}/auth/device`);
    assert.equal(d.status, 200);
    assert.equal(d.headers.get("access-control-allow-origin"), "*");
    assert.deepEqual(await d.json(), {
      device_code: "dc1",
      user_code: "ABCD-1234",
      verification_uri: "https://github.com/login/device",
      expires_in: 900,
      interval: 5,
    });
    assert.deepEqual(seen[0], { path: "/login/device/code", client_id: "cid", scope: "" });

    assert.deepEqual(await (await post(`${base}/auth/token`, { device_code: "dc1" })).json(), {
      error: "authorization_pending",
    });
    assert.deepEqual(await (await post(`${base}/auth/token`, { device_code: "dc1" })).json(), { access_token: "gho_x" });
    assert.equal(seen[2].grant_type, "urn:ietf:params:oauth:grant-type:device_code");
    assert.deepEqual(await (await post(`${base}/auth/token`, { device_code: "old" })).json(), { error: "expired_token" });
  }));

test("preflight, bad requests and the health check", () =>
  withServer("cid", async (base) => {
    const pre = await fetch(`${base}/auth/token`, { method: "OPTIONS" });
    assert.equal(pre.status, 204);
    assert.match(pre.headers.get("access-control-allow-headers") ?? "", /Content-Type/);
    assert.equal((await post(`${base}/auth/token`, {})).status, 400);
    assert.equal((await fetch(`${base}/auth/device`)).status, 405);
    assert.equal((await fetch(`${base}/nope`)).status, 404);
    assert.equal((await fetch(`${base}/`)).status, 200);
  }));

test("without a client ID, sign-in says it isn't set up", () =>
  withServer("", async (base) => {
    const r = await post(`${base}/auth/device`);
    assert.equal(r.status, 503);
    assert.deepEqual(await r.json(), { error: "sign_in_not_configured" });
  }));
