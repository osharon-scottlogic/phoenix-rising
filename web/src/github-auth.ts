// GitHub sign-in with the OAuth device flow, through rendezvous
// (RENDEZVOUS.md section 4). GitHub's device-flow endpoints don't answer web
// pages, so rendezvous makes those two calls for us; reading the profile with
// the token is a normal CORS call to api.github.com.

import type { Player } from "./profile";

export interface DeviceCode {
  device_code: string;
  user_code: string;
  verification_uri: string;
  expires_in: number;
  interval: number;
}

const URL_KEY = "phoenix-rising.rendezvous-url";
export const DEFAULT_RENDEZVOUS: string = import.meta.env.VITE_RENDEZVOUS_URL ?? "ws://localhost:8787";

export function loadRendezvousUrl(): string {
  return localStorage.getItem(URL_KEY) || DEFAULT_RENDEZVOUS;
}

export function saveRendezvousUrl(url: string): void {
  localStorage.setItem(URL_KEY, url.trim());
}

/** The HTTP address of a rendezvous given as ws:// or wss:// (or http[s]://). */
export function httpBase(url: string): string {
  return url.trim().replace(/^ws(s?):\/\//i, "http$1://").replace(/\/+$/, "");
}

export class SignInError extends Error {}

async function post(base: string, path: string, body?: unknown): Promise<Record<string, unknown>> {
  let res: Response;
  try {
    res = await fetch(`${base}${path}`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(body ?? {}),
    });
  } catch {
    throw new SignInError(`Can't reach the sign-in server at ${base}. Is a rendezvous running there?`);
  }
  const json = (await res.json().catch(() => ({}))) as Record<string, unknown>;
  if (json.error === "sign_in_not_configured") {
    throw new SignInError("That rendezvous has no GitHub app set up (GITHUB_CLIENT_ID).");
  }
  if (!res.ok) throw new SignInError(`The sign-in server answered ${res.status}. Try again in a moment.`);
  return json;
}

export async function requestCode(rendezvous: string): Promise<DeviceCode> {
  const d = await post(httpBase(rendezvous), "/auth/device");
  if (typeof d.user_code !== "string" || typeof d.device_code !== "string") {
    throw new SignInError("GitHub didn't hand out a code. Try again in a moment.");
  }
  return d as unknown as DeviceCode;
}

const sleep = (ms: number, signal: AbortSignal) =>
  new Promise<void>((resolve, reject) => {
    const t = setTimeout(resolve, ms);
    signal.addEventListener("abort", () => {
      clearTimeout(t);
      reject(new DOMException("cancelled", "AbortError"));
    });
  });

/** Polls until the player approves the code on GitHub. Resolves to the token. */
export async function waitForToken(rendezvous: string, code: DeviceCode, signal: AbortSignal): Promise<string> {
  const base = httpBase(rendezvous);
  let interval = Math.max(code.interval, 1) * 1000;
  const deadline = Date.now() + code.expires_in * 1000;
  while (Date.now() < deadline) {
    await sleep(interval, signal);
    const r = await post(base, "/auth/token", { device_code: code.device_code });
    if (typeof r.access_token === "string") return r.access_token;
    switch (r.error) {
      case "authorization_pending":
        break;
      case "slow_down":
        interval = (typeof r.interval === "number" ? r.interval : interval / 1000 + 5) * 1000;
        break;
      case "access_denied":
        throw new SignInError("Sign-in was cancelled on GitHub.");
      default:
        throw new SignInError("The code expired. Start the sign-in again.");
    }
  }
  throw new SignInError("The code expired. Start the sign-in again.");
}

/** The signed-in GitHub user, or null when GitHub no longer accepts the token. */
export async function fetchPlayer(token: string): Promise<Player | null> {
  const res = await fetch("https://api.github.com/user", {
    headers: { Authorization: `Bearer ${token}`, Accept: "application/vnd.github+json" },
  });
  if (res.status === 401) return null;
  if (!res.ok) throw new SignInError(`GitHub answered ${res.status}.`);
  const u = (await res.json()) as { login: string; id: number; name?: string | null; avatar_url?: string };
  return { login: u.login, github_id: u.id, name: u.name ?? undefined, avatar_url: u.avatar_url, guest: false };
}
