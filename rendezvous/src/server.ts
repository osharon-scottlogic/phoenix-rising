// The rendezvous server: sign-in, the arena list and signalling. It never
// carries game traffic. RENDEZVOUS.md is the spec.

import { WebSocketServer, WebSocket } from "ws";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import type { Identity, Verifier } from "./auth.ts";
import type { HttpHandler } from "./device-flow.ts";
import {
  RENDEZVOUS_PROTOCOL,
  parseClientMsg,
  type ArenaInfo,
  type ArenaListing,
  type ClientMsg,
  type Role,
  type ServerMsg,
} from "./protocol.ts";

export interface Options {
  port: number;
  host?: string;
  verify: Verifier;
  /** Plain HTTP requests on the same port (the device-flow sign-in). Others get 404. */
  http?: HttpHandler;
  /** Only these GitHub logins may sign in (case-insensitive). Empty or missing: anyone. */
  allow?: string[];
  log?: (line: string) => void;
  signInTimeoutMs?: number;
  sessionTimeoutMs?: number;
  pingIntervalMs?: number;
}

export interface Rendezvous {
  port: number;
  close(): Promise<void>;
}

interface Client {
  ws: WebSocket;
  state: "new" | "checking" | "in";
  role?: Role;
  who?: Identity;
  /** Arena only, once registered. */
  arenaId?: string;
  info?: ArenaInfo;
  /** Player only: the join in progress. */
  session?: Session;
  /** Arena only: joins in progress. */
  sessions: Set<Session>;
  alive: boolean;
}

interface Session {
  id: string;
  player: Client;
  arena: Client;
  accepted: boolean;
  timer: NodeJS.Timeout;
}

export function startRendezvous(opts: Options): Promise<Rendezvous> {
  const log = opts.log ?? ((line: string) => console.log(`${new Date().toISOString()} ${line}`));
  const allow = new Set((opts.allow ?? []).map((l) => l.toLowerCase()));
  const signInTimeout = opts.signInTimeoutMs ?? 10_000;
  const sessionTimeout = opts.sessionTimeoutMs ?? 30_000;

  const clients = new Set<Client>();
  const arenas = new Map<string, Client>();
  const sessions = new Map<string, Session>();
  let nextArena = 1;
  let nextSession = 1;

  const send = (c: Client, msg: ServerMsg) => {
    if (c.ws.readyState === WebSocket.OPEN) c.ws.send(JSON.stringify(msg));
  };
  const refuse = (c: Client, reason: string) => {
    send(c, { type: "refused", reason });
    c.ws.close(1008, reason.slice(0, 120));
  };

  const listing = (): ArenaListing[] =>
    [...arenas.entries()].map(([arena_id, a]) => ({ arena_id, host: a.who!.login, ...a.info! }));
  const broadcastArenas = () => {
    const msg: ServerMsg = { type: "arenas", arenas: listing() };
    for (const c of clients) if (c.state === "in" && c.role === "player") send(c, msg);
  };

  const endSession = (s: Session, reason: string, notify: Client[]) => {
    if (!sessions.delete(s.id)) return;
    clearTimeout(s.timer);
    if (s.player.session === s) s.player.session = undefined;
    s.arena.sessions.delete(s);
    for (const c of notify) send(c, { type: "session_ended", session: s.id, reason });
  };

  async function signIn(c: Client, msg: Extract<ClientMsg, { type: "hello" }>) {
    if (msg.protocol !== RENDEZVOUS_PROTOCOL) {
      return refuse(c, `rendezvous protocol ${RENDEZVOUS_PROTOCOL}, you have ${msg.protocol}: update the game`);
    }
    c.state = "checking";
    let who: Identity | null;
    try {
      who = await opts.verify(msg.token);
    } catch (e) {
      log(`sign-in check failed: ${(e as Error).message}`);
      return refuse(c, "could not check the GitHub sign-in, try again");
    }
    if (c.ws.readyState !== WebSocket.OPEN) return;
    if (!who) return refuse(c, "GitHub sign-in not valid, sign in again");
    if (allow.size > 0 && !allow.has(who.login.toLowerCase())) {
      log(`${who.login} refused: not on the allow list`);
      return refuse(c, `${who.login} is not on this rendezvous's allow list`);
    }
    c.state = "in";
    c.role = msg.role;
    c.who = who;
    log(`${who.login} signed in as ${msg.role}`);
    send(c, { type: "welcome", login: who.login, github_id: who.github_id });
    if (msg.role === "player") send(c, { type: "arenas", arenas: listing() });
  }

  function handle(c: Client, msg: ClientMsg) {
    if (msg.type === "hello") {
      if (c.state !== "new") return send(c, { type: "error", reason: "already signed in" });
      void signIn(c, msg);
      return;
    }
    if (c.state !== "in") return send(c, { type: "error", reason: "sign in first" });
    const who = c.who!;

    if (c.role === "arena") {
      switch (msg.type) {
        case "arena": {
          const { type: _, ...info } = msg;
          c.info = info;
          if (!c.arenaId) {
            c.arenaId = `a${nextArena++}`;
            arenas.set(c.arenaId, c);
            log(`${who.login} opened arena ${c.arenaId} "${info.name}" (${info.scenario})`);
            send(c, { type: "registered", arena_id: c.arenaId });
          }
          return broadcastArenas();
        }
        case "accept":
        case "reject":
        case "signal": {
          const s = sessions.get(msg.session);
          if (!s || s.arena !== c) return send(c, { type: "error", reason: `no session ${msg.session}` });
          if (msg.type === "accept") {
            if (s.accepted) return send(c, { type: "error", reason: "already accepted" });
            s.accepted = true;
            log(`arena ${c.arenaId} accepted ${s.player.who!.login} as peer ${msg.peer_id}`);
            return send(s.player, { type: "accepted", session: s.id, peer_id: msg.peer_id });
          }
          if (msg.type === "reject") {
            if (s.accepted) return send(c, { type: "error", reason: "already accepted" });
            log(`arena ${c.arenaId} rejected ${s.player.who!.login}: ${msg.reason}`);
            send(s.player, { type: "rejected", session: s.id, reason: msg.reason });
            return endSession(s, msg.reason, []);
          }
          if (!s.accepted) return send(c, { type: "error", reason: "accept before signalling" });
          return send(s.player, msg);
        }
        default:
          return send(c, { type: "error", reason: `arenas can't send ${msg.type}` });
      }
    }

    switch (msg.type) {
      case "join": {
        if (c.session) return send(c, { type: "error", reason: "a join is already in progress" });
        const arena = arenas.get(msg.arena_id);
        if (!arena) return send(c, { type: "error", reason: "that arena has gone" });
        const s: Session = {
          id: `s${nextSession++}`,
          player: c,
          arena,
          accepted: false,
          timer: setTimeout(() => {
            log(`session ${s.id} timed out`);
            endSession(s, "no connection after 30 s: a firewall or strict NAT may be in the way", [s.player, s.arena]);
          }, sessionTimeout),
        };
        sessions.set(s.id, s);
        c.session = s;
        arena.sessions.add(s);
        log(`${who.login} asked to join arena ${msg.arena_id} (session ${s.id})`);
        return send(arena, { type: "join_request", session: s.id, login: who.login, github_id: who.github_id });
      }
      case "signal": {
        const s = sessions.get(msg.session);
        if (!s || s.player !== c) return send(c, { type: "error", reason: `no session ${msg.session}` });
        if (!s.accepted) return send(c, { type: "error", reason: "wait for accepted" });
        return send(s.arena, msg);
      }
      default:
        return send(c, { type: "error", reason: `players can't send ${msg.type}` });
    }
  }

  function gone(c: Client) {
    if (!clients.delete(c)) return;
    if (c.session) endSession(c.session, "player left rendezvous", [c.session.arena]);
    for (const s of [...c.sessions]) endSession(s, "the arena left rendezvous", [s.player]);
    if (c.arenaId) {
      arenas.delete(c.arenaId);
      log(`arena ${c.arenaId} closed`);
      broadcastArenas();
    }
  }

  const httpServer = createServer((req, res) => {
    if (opts.http?.(req, res)) return;
    res.writeHead(404, { "Content-Type": "text/plain" });
    res.end("not found\n");
  });
  const wss = new WebSocketServer({ server: httpServer, maxPayload: 64 * 1024 });

  wss.on("connection", (ws) => {
    const c: Client = { ws, state: "new", sessions: new Set(), alive: true };
    clients.add(c);
    const signInTimer = setTimeout(() => {
      if (c.state !== "in") refuse(c, "sign in within 10 s");
    }, signInTimeout);
    ws.on("pong", () => (c.alive = true));
    ws.on("message", (data, isBinary) => {
      if (isBinary) return send(c, { type: "error", reason: "text frames only" });
      const msg = parseClientMsg(data.toString());
      if (typeof msg === "string") return send(c, { type: "error", reason: msg });
      handle(c, msg);
    });
    ws.on("close", () => {
      clearTimeout(signInTimer);
      gone(c);
    });
    ws.on("error", () => ws.terminate());
  });

  // Keeps the Codespaces proxy from dropping quiet arena sockets, and finds dead ones.
  const pinger = setInterval(() => {
    for (const c of clients) {
      if (!c.alive) {
        c.ws.terminate();
        continue;
      }
      c.alive = false;
      c.ws.ping();
    }
  }, opts.pingIntervalMs ?? 25_000);

  return new Promise((resolve, reject) => {
    httpServer.once("error", reject);
    httpServer.listen(opts.port, opts.host, () => {
      resolve({
        port: (httpServer.address() as AddressInfo).port,
        close: () =>
          new Promise<void>((done) => {
            clearInterval(pinger);
            for (const s of sessions.values()) clearTimeout(s.timer);
            for (const c of clients) c.ws.terminate();
            wss.close(() => {
              httpServer.closeAllConnections();
              httpServer.close(() => done());
            });
          }),
      });
    });
  });
}
