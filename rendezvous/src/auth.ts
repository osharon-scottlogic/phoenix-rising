// Turning a token into a GitHub identity. RENDEZVOUS.md section 4.

export interface Identity {
  login: string;
  github_id: number;
}

/** Resolves to the identity, or null when the token is not valid. Throws when it can't tell. */
export type Verifier = (token: string) => Promise<Identity | null>;

/** Asks GitHub who owns the token. Tokens are never stored. */
export function githubVerifier(api = "https://api.github.com"): Verifier {
  return async (token) => {
    const res = await fetch(`${api}/user`, {
      headers: {
        Authorization: `Bearer ${token}`,
        Accept: "application/vnd.github+json",
        "User-Agent": "phoenix-rendezvous",
        "X-GitHub-Api-Version": "2022-11-28",
      },
      signal: AbortSignal.timeout(8000),
    });
    if (res.status === 401) return null;
    if (!res.ok) throw new Error(`GitHub answered ${res.status}`);
    const body = (await res.json()) as { login?: unknown; id?: unknown };
    if (typeof body.login !== "string" || typeof body.id !== "number") {
      throw new Error("GitHub's answer had no login");
    }
    return { login: body.login, github_id: body.id };
  };
}

const LOGIN = /^[A-Za-z0-9](?:[A-Za-z0-9-]{0,38})$/;

/** Accepts `dev:<login>` without asking GitHub. For tests and local play only. */
export const devVerifier: Verifier = async (token) => {
  const login = token.startsWith("dev:") ? token.slice(4) : "";
  return LOGIN.test(login) ? { login, github_id: 0 } : null;
};
