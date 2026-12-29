// The landing page: title, pixel-art scene, GitHub sign-in and the main menu.
// It loads no WASM; Training goes to the game page (play.html).

import "./landing.css";
import { fetchPlayer, loadRendezvousUrl, requestCode, saveRendezvousUrl, SignInError, waitForToken } from "./github-auth";
import { startScene } from "./pixel-art";
import { countVisit, currentSession, greeting, rankOf, signIn, signOut, type Player } from "./profile";

const $ = <T extends HTMLElement = HTMLElement>(sel: string): T => {
  const el = document.querySelector<T>(sel);
  if (!el) throw new Error(`missing element ${sel}`);
  return el;
};

const views = { "signed-out": $("#signed-out"), "signing-in": $("#signing-in"), "main-menu": $("#main-menu") };
let pending: AbortController | null = null;

function show(which: keyof typeof views): void {
  for (const [name, el] of Object.entries(views)) el.classList.toggle("hidden", name !== which);
}

function showError(message: string | null): void {
  const el = $("#sign-in-error");
  el.textContent = message ?? "";
  el.classList.toggle("hidden", !message);
}

function showMenu(player: Player): void {
  const stats = countVisit(player);
  $("#greeting").textContent = greeting(stats);
  const avatar = $<HTMLImageElement>("#avatar");
  if (player.avatar_url) avatar.src = player.avatar_url;
  else avatar.removeAttribute("src");
  $("#pilot-name").textContent = player.guest
    ? "Flying as a guest. Sign in to keep your record."
    : `${player.name ?? player.login} · ${rankOf(stats).flies}`;
  show("main-menu");
  $("#training").focus();
}

async function startSignIn(): Promise<void> {
  showError(null);
  const url = $<HTMLInputElement>("#rendezvous-url").value.trim();
  saveRendezvousUrl(url);
  const button = $<HTMLButtonElement>("#sign-in");
  button.disabled = true;
  pending?.abort();
  const abort = new AbortController();
  pending = abort;
  try {
    const code = await requestCode(url);
    $("#user-code").textContent = code.user_code;
    $<HTMLAnchorElement>("#open-github").href = code.verification_uri;
    const copied = await navigator.clipboard?.writeText(code.user_code).then(
      () => true,
      () => false,
    );
    $("#copied").classList.toggle("hidden", !copied);
    show("signing-in");
    const token = await waitForToken(url, code, abort.signal);
    const player = await fetchPlayer(token);
    if (!player) throw new SignInError("GitHub didn't accept the sign-in. Try again.");
    signIn(player, token);
    showMenu(player);
  } catch (e) {
    if ((e as Error).name === "AbortError") return;
    show("signed-out");
    showError(e instanceof SignInError ? e.message : `Sign-in failed: ${String(e)}`);
  } finally {
    button.disabled = false;
    if (pending === abort) pending = null;
  }
}

/** A stored GitHub sign-in is checked quietly; if GitHub has revoked it, sign out. */
async function recheck(token: string): Promise<void> {
  try {
    const player = await fetchPlayer(token);
    if (player) signIn(player, token);
    else {
      signOut();
      show("signed-out");
      showError("Your GitHub sign-in has expired. Sign in again.");
    }
  } catch {
    // Offline or GitHub is busy: keep the stored sign-in.
  }
}

function main(): void {
  startScene($<HTMLCanvasElement>("#sky"));
  $<HTMLInputElement>("#rendezvous-url").value = loadRendezvousUrl();

  $("#sign-in").addEventListener("click", () => void startSignIn());
  $("#cancel-sign-in").addEventListener("click", () => {
    pending?.abort();
    show("signed-out");
  });
  $("#guest").addEventListener("click", () => {
    const guest: Player = { login: "guest", guest: true };
    signIn(guest);
    showMenu(guest);
  });
  $("#sign-out").addEventListener("click", () => {
    signOut();
    show("signed-out");
  });

  const session = currentSession();
  if (session) {
    showMenu(session.player);
    if (session.token) void recheck(session.token);
  } else show("signed-out");
}

main();
