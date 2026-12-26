import { test } from "node:test";
import assert from "node:assert/strict";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { WebSocket } from "ws";
import { devVerifier, githubVerifier } from "../src/auth.ts";
import { RENDEZVOUS_PROTOCOL } from "../src/protocol.ts";
import { startRendezvous, type Options } from "../src/server.ts";

type Msg = Record<string, any>;

/** A test client that queues everything it receives. */
class Peer {
  ws: WebSocket;
  inbox: Msg[] = [];
  waiters: (() => void)[] = [];
  closed = false;
  constructor(port: number) {
    this.ws = new WebSocket(`ws://127.0.0.1:${port}`);
    this.ws.on("message", (d) => {
      this.inbox.push(JSON.parse(d.toString()));
      this.waiters.splice(0).forEach((w) => w());
    });
    this.ws.on("close", () => {
      this.closed = true;
      this.waiters.splice(0).forEach((w) => w());
    });
  }
  open() {
    return new Promise<void>((r) => (this.ws.readyState === WebSocket.OPEN ? r() : this.ws.once("open", () => r())));
  }
  send(m: Msg) {
    this.ws.send(JSON.stringify(m));
  }
  /** Next message, or the next one of the given type (earlier ones of other types are dropped). */
  async next(type?: string, ms = 2000): Promise<Msg> {
    const deadline = Date.now() + ms;
    for (;;) {
      while (this.inbox.length > 0) {
        const m = this.inbox.shift()!;
        if (!type || m.type === type) return m;
      }
      if (this.closed) throw new Error(`closed while waiting for ${type ?? "a message"}`);
      const left = deadline - Date.now();
      if (left <= 0) throw new Error(`timed out waiting for ${type ?? "a message"}`);
      await new Promise<void>((r) => {
        const t = setTimeout(r, left);
        this.waiters.push(() => {
          clearTimeout(t);
          r();
        });
      });
    }
  }
  async closedSoon(ms = 2000) {
    const deadline = Date.now() + ms;
    while (!this.closed && Date.now() < deadline) await new Promise((r) => setTimeout(r, 10));
    return this.closed;
  }
  close() {
    this.ws.close();
  }
}

async function withRendezvous(fn: (port: number) => Promise<void>, opts: Partial<Options> = {}) {
  const server = await startRendezvous({ port: 0, host: "127.0.0.1", verify: devVerifier, log: () => {}, ...opts });
  try {
    await fn(server.port);
  } finally {
    await server.close();
  }
}

async function signIn(port: number, role: "player" | "arena", login: string) {
  const p = new Peer(port);
  await p.open();
  p.send({ type: "hello", protocol: RENDEZVOUS_PROTOCOL, role, token: `dev:${login}` });
  const w = await p.next();
  assert.equal(w.type, "welcome");
  assert.equal(w.login, login);
  return p;
}

const ARENA = { type: "arena", name: "Den", scenario: "hollow-core", players: 0, max_players: 12, game_protocol: 4 };

async function openArena(port: number, login = "host") {
  const a = await signIn(port, "arena", login);
  a.send(ARENA);
  const r = await a.next("registered");
  return { a, id: r.arena_id as string };
}

test("a player signs in and gets the arena list", () =>
  withRendezvous(async (port) => {
    const p = await signIn(port, "player", "alice");
    assert.deepEqual(await p.next(), { type: "arenas", arenas: [] });
    p.close();
  }));

test("a wrong protocol version is refused", () =>
  withRendezvous(async (port) => {
    const p = new Peer(port);
    await p.open();
    p.send({ type: "hello", protocol: RENDEZVOUS_PROTOCOL + 1, role: "player", token: "dev:alice" });
    const m = await p.next();
    assert.equal(m.type, "refused");
    assert.match(m.reason, /update the game/);
    assert.ok(await p.closedSoon());
  }));

test("a bad token is refused", () =>
  withRendezvous(async (port) => {
    const p = new Peer(port);
    await p.open();
    p.send({ type: "hello", protocol: RENDEZVOUS_PROTOCOL, role: "player", token: "nonsense" });
    assert.equal((await p.next()).type, "refused");
    assert.ok(await p.closedSoon());
  }));

test("the allow list keeps others out", () =>
  withRendezvous(
    async (port) => {
      (await signIn(port, "player", "Alice")).close();
      const p = new Peer(port);
      await p.open();
      p.send({ type: "hello", protocol: RENDEZVOUS_PROTOCOL, role: "player", token: "dev:mallory" });
      assert.match((await p.next("refused")).reason, /allow list/);
    },
    { allow: ["alice"] },
  ));

test("nothing but hello is accepted before sign-in, and sign-in has a deadline", () =>
  withRendezvous(
    async (port) => {
      const p = new Peer(port);
      await p.open();
      p.send({ type: "join", arena_id: "a1" });
      assert.equal((await p.next()).reason, "sign in first");
      assert.equal((await p.next()).type, "refused");
      assert.ok(await p.closedSoon());
    },
    { signInTimeoutMs: 100 },
  ));

test("arenas appear in the list with host and player count, and vanish when they leave", () =>
  withRendezvous(async (port) => {
    const p = await signIn(port, "player", "alice");
    await p.next("arenas");
    const { a, id } = await openArena(port, "carol");
    let list = (await p.next("arenas")).arenas;
    assert.deepEqual(list, [
      { arena_id: id, host: "carol", name: "Den", scenario: "hollow-core", players: 0, max_players: 12, game_protocol: 4 },
    ]);
    a.send({ ...ARENA, players: 3 });
    list = (await p.next("arenas")).arenas;
    assert.equal(list[0].players, 3);
    a.close();
    assert.deepEqual((await p.next("arenas")).arenas, []);
  }));

test("a full join: request, accept, signalling both ways, then the player leaves", () =>
  withRendezvous(async (port) => {
    const { a, id } = await openArena(port);
    const p = await signIn(port, "player", "alice");
    p.send({ type: "join", arena_id: id });

    const req = await a.next("join_request");
    assert.equal(req.login, "alice");
    a.send({ type: "accept", session: req.session, peer_id: 5 });
    const offer = { kind: "offer", sdp: "v=0 offer" };
    a.send({ type: "signal", session: req.session, data: offer });
    a.send({ type: "signal", session: req.session, data: { kind: "candidate", media: "0", index: 0, name: "c1" } });

    assert.deepEqual(await p.next("accepted"), { type: "accepted", session: req.session, peer_id: 5 });
    assert.deepEqual((await p.next("signal")).data, offer);
    assert.equal((await p.next("signal")).data.name, "c1");

    p.send({ type: "signal", session: req.session, data: { kind: "answer", sdp: "v=0 answer" } });
    assert.equal((await a.next("signal")).data.sdp, "v=0 answer");

    p.close();
    const ended = await a.next("session_ended");
    assert.equal(ended.session, req.session);
    a.close();
  }));

test("an arena can reject a player", () =>
  withRendezvous(async (port) => {
    const { a, id } = await openArena(port);
    const p = await signIn(port, "player", "alice");
    p.send({ type: "join", arena_id: id });
    const req = await a.next("join_request");
    a.send({ type: "reject", session: req.session, reason: "arena is full" });
    assert.equal((await p.next("rejected")).reason, "arena is full");
    // The session is over, so the player can try again.
    p.send({ type: "join", arena_id: id });
    assert.equal((await a.next("join_request")).login, "alice");
  }));

test("no signalling before accept, and one join at a time", () =>
  withRendezvous(async (port) => {
    const { a, id } = await openArena(port);
    const p = await signIn(port, "player", "alice");
    p.send({ type: "join", arena_id: id });
    const req = await a.next("join_request");
    a.send({ type: "signal", session: req.session, data: { kind: "offer", sdp: "x" } });
    assert.equal((await a.next("error")).reason, "accept before signalling");
    p.send({ type: "join", arena_id: id });
    assert.equal((await p.next("error")).reason, "a join is already in progress");
  }));

test("roles can't send each other's messages, or touch other sessions", () =>
  withRendezvous(async (port) => {
    const { a, id } = await openArena(port);
    const { a: other } = await openArena(port, "other");
    const p = await signIn(port, "player", "alice");
    p.send(ARENA);
    assert.match((await p.next("error")).reason, /players can't send arena/);
    a.send({ type: "join", arena_id: id });
    assert.match((await a.next("error")).reason, /arenas can't send join/);
    p.send({ type: "join", arena_id: id });
    const req = await a.next("join_request");
    other.send({ type: "accept", session: req.session, peer_id: 2 });
    assert.match((await other.next("error")).reason, /no session/);
  }));

test("a join that never connects times out for both sides", () =>
  withRendezvous(
    async (port) => {
      const { a, id } = await openArena(port);
      const p = await signIn(port, "player", "alice");
      p.send({ type: "join", arena_id: id });
      const req = await a.next("join_request");
      a.send({ type: "accept", session: req.session, peer_id: 2 });
      assert.match((await p.next("session_ended")).reason, /NAT/);
      assert.equal((await a.next("session_ended")).session, req.session);
    },
    { sessionTimeoutMs: 100 },
  ));

test("if the arena leaves mid-join, the player is told", () =>
  withRendezvous(async (port) => {
    const { a, id } = await openArena(port);
    const p = await signIn(port, "player", "alice");
    p.send({ type: "join", arena_id: id });
    await a.next("join_request");
    a.close();
    assert.equal((await p.next("session_ended")).reason, "the arena left rendezvous");
  }));

test("bad messages get an error, not a disconnect", () =>
  withRendezvous(async (port) => {
    const p = await signIn(port, "player", "alice");
    p.ws.send("{nope");
    assert.equal((await p.next("error")).reason, "not JSON");
    p.send({ type: "arena", name: "", scenario: "x", players: 0, max_players: 12, game_protocol: 4 });
    assert.equal((await p.next("error")).type, "error");
    p.send({ type: "join", arena_id: "a999" });
    assert.equal((await p.next("error")).reason, "that arena has gone");
  }));

test("the GitHub verifier reads the login and treats 401 as not signed in", async () => {
  const api = createServer((req, res) => {
    if (req.headers.authorization === "Bearer good") {
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify({ login: "octocat", id: 583231 }));
    } else if (req.headers.authorization === "Bearer broken") {
      res.writeHead(503).end();
    } else {
      res.writeHead(401).end();
    }
  });
  await new Promise<void>((r) => api.listen(0, "127.0.0.1", r));
  const verify = githubVerifier(`http://127.0.0.1:${(api.address() as AddressInfo).port}`);
  try {
    assert.deepEqual(await verify("good"), { login: "octocat", github_id: 583231 });
    assert.equal(await verify("bad"), null);
    await assert.rejects(verify("broken"));
  } finally {
    api.close();
  }
});
