// Who is playing, and their stats. For now both live in this browser's
// localStorage (ARCHITECTURE.md section 8); ranks are in GAME_MECHANICS.md
// section 13.

export interface Player {
  login: string;
  github_id?: number;
  name?: string;
  avatar_url?: string;
  /** Signed in with GitHub (has a token) or flying as a guest. */
  guest: boolean;
}

export interface Stats {
  /** Browser sessions in which this player opened the game. */
  visits: number;
  /** Index into RANKS. Promotions come with the campaign; until then everyone is a cadet. */
  rank: number;
  flights: number;
  targets_reached: number;
  /** Best time per scenario id, in seconds. */
  best_seconds: Record<string, number>;
}

interface Session {
  player: Player;
  token?: string;
}

const SESSION_KEY = "phoenix-rising.session";
const STATS_PREFIX = "phoenix-rising.stats.";
const VISIT_KEY = "phoenix-rising.visit-counted";

/** The rank ladder, lowest first, with what each rank flies (GAME_MECHANICS.md section 13). */
export const RANKS: readonly { name: string; flies: string }[] = [
  { name: "cadet", flies: "Training" },
  { name: "ensign", flies: "Simple interceptor missions" },
  { name: "sub-lieutenant", flies: "Wingman, 2-ship missions" },
  { name: "lieutenant", flies: "Solo fighter missions" },
  { name: "commander", flies: "2-person corvette" },
  { name: "captain", flies: "4-person frigate or bomber" },
  { name: "commodore", flies: "6-person carrier" },
  { name: "rear admiral", flies: "Leading 2+ ships" },
  { name: "admiral", flies: "Leading 4+ ships" },
  { name: "grand admiral", flies: "Leading 6+ ships" },
];

const EMPTY: Stats = { visits: 0, rank: 0, flights: 0, targets_reached: 0, best_seconds: {} };

function read<T>(key: string): T | null {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as T) : null;
  } catch {
    return null;
  }
}

export function currentSession(): Session | null {
  const s = read<Session>(SESSION_KEY);
  return s && typeof s.player?.login === "string" ? s : null;
}

export function signIn(player: Player, token?: string): void {
  if (currentSession()?.player.login !== player.login) sessionStorage.removeItem(VISIT_KEY);
  localStorage.setItem(SESSION_KEY, JSON.stringify({ player, token } satisfies Session));
}

export function signOut(): void {
  localStorage.removeItem(SESSION_KEY);
  sessionStorage.removeItem(VISIT_KEY);
}

const statsKey = (p: Player) => STATS_PREFIX + (p.guest ? "guest" : p.login.toLowerCase());

export function loadStats(p: Player): Stats {
  const s = read<Partial<Stats>>(statsKey(p));
  return { ...EMPTY, ...s, best_seconds: { ...s?.best_seconds } };
}

function saveStats(p: Player, s: Stats): void {
  localStorage.setItem(statsKey(p), JSON.stringify(s));
}

/** Counts this browser session as a visit, once. Returns the stats after counting. */
export function countVisit(p: Player): Stats {
  const s = loadStats(p);
  if (sessionStorage.getItem(VISIT_KEY) !== statsKey(p)) {
    s.visits += 1;
    saveStats(p, s);
    sessionStorage.setItem(VISIT_KEY, statsKey(p));
  }
  return s;
}

export function rankOf(s: Stats): { name: string; flies: string } {
  const i = Math.min(Math.max(0, Math.floor(s.rank) || 0), RANKS.length - 1);
  return RANKS[i];
}

/** "Welcome cadet" on the first visit, "Welcome back ensign" after that. */
export function greeting(s: Stats): string {
  return `Welcome${s.visits > 1 ? " back" : ""}, ${rankOf(s).name}`;
}

/** Called by the game page. Does nothing when nobody is signed in. */
export function recordFlight(): void {
  const p = currentSession()?.player;
  if (!p) return;
  const s = loadStats(p);
  s.flights += 1;
  saveStats(p, s);
}

/** Called by the game page when a target is reached. */
export function recordTarget(scenario: string | undefined, seconds: number): void {
  const p = currentSession()?.player;
  if (!p) return;
  const s = loadStats(p);
  s.targets_reached += 1;
  if (scenario && !(s.best_seconds[scenario] <= seconds)) s.best_seconds[scenario] = seconds;
  saveStats(p, s);
}
