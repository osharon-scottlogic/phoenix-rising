// Message shapes. RENDEZVOUS.md section 5 is the spec; keep the two in step.
// Bump RENDEZVOUS_PROTOCOL whenever a message changes shape.

export const RENDEZVOUS_PROTOCOL = 1;

export type Role = "player" | "arena";

/** What an arena tells rendezvous about itself. */
export interface ArenaInfo {
  name: string;
  scenario: string;
  players: number;
  max_players: number;
  game_protocol: number;
}

/** One entry in the list players see. */
export interface ArenaListing extends ArenaInfo {
  arena_id: string;
  host: string;
}

export type ClientMsg =
  | { type: "hello"; protocol: number; role: Role; token: string }
  | ({ type: "arena" } & ArenaInfo)
  | { type: "accept"; session: string; peer_id: number }
  | { type: "reject"; session: string; reason: string }
  | { type: "join"; arena_id: string }
  | { type: "signal"; session: string; data: Record<string, unknown> };

export type ServerMsg =
  | { type: "welcome"; login: string; github_id: number }
  | { type: "refused"; reason: string }
  | { type: "error"; reason: string }
  | { type: "registered"; arena_id: string }
  | { type: "join_request"; session: string; login: string; github_id: number }
  | { type: "arenas"; arenas: ArenaListing[] }
  | { type: "accepted"; session: string; peer_id: number }
  | { type: "rejected"; session: string; reason: string }
  | { type: "signal"; session: string; data: Record<string, unknown> }
  | { type: "session_ended"; session: string; reason: string };

const isObj = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);
const isStr = (v: unknown, max = 200): v is string => typeof v === "string" && v.length <= max;
const isInt = (v: unknown, min: number, max: number): v is number =>
  Number.isInteger(v) && (v as number) >= min && (v as number) <= max;

/** Parse and validate one frame. Returns a reason string when it is not a valid message. */
export function parseClientMsg(text: string): ClientMsg | string {
  let m: unknown;
  try {
    m = JSON.parse(text);
  } catch {
    return "not JSON";
  }
  if (!isObj(m)) return "not an object";
  switch (m.type) {
    case "hello":
      if (!Number.isInteger(m.protocol)) return "hello needs a protocol number";
      if (m.role !== "player" && m.role !== "arena") return "role must be player or arena";
      if (!isStr(m.token, 1000) || m.token === "") return "hello needs a token";
      return { type: "hello", protocol: m.protocol as number, role: m.role, token: m.token };
    case "arena":
      if (!isStr(m.name, 60) || m.name.trim() === "") return "arena needs a name (up to 60 characters)";
      if (!isStr(m.scenario, 60)) return "arena needs a scenario";
      if (!isInt(m.max_players, 1, 64)) return "max_players must be 1..64";
      if (!isInt(m.players, 0, m.max_players as number)) return "players must be 0..max_players";
      if (!isInt(m.game_protocol, 0, 1_000_000)) return "arena needs a game_protocol";
      return {
        type: "arena",
        name: m.name.trim(),
        scenario: m.scenario,
        players: m.players as number,
        max_players: m.max_players as number,
        game_protocol: m.game_protocol as number,
      };
    case "accept":
      if (!isStr(m.session)) return "accept needs a session";
      if (!isInt(m.peer_id, 2, 2_147_483_647)) return "peer_id must be an integer from 2";
      return { type: "accept", session: m.session, peer_id: m.peer_id as number };
    case "reject":
      if (!isStr(m.session)) return "reject needs a session";
      return { type: "reject", session: m.session, reason: isStr(m.reason) ? m.reason : "rejected" };
    case "join":
      if (!isStr(m.arena_id)) return "join needs an arena_id";
      return { type: "join", arena_id: m.arena_id };
    case "signal":
      if (!isStr(m.session)) return "signal needs a session";
      if (!isObj(m.data)) return "signal needs a data object";
      return { type: "signal", session: m.session, data: m.data };
    default:
      return `unknown message type ${JSON.stringify(m.type)}`;
  }
}
