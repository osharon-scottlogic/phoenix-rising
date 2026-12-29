// Thin shell: page, menus, settings, loading screen. All game state lives in
// Rust; this file sends commands and renders the events Rust reports.

import init, { on_event, protocol_version, send_command, start } from "./wasm/phoenix_web.js";
import { recordFlight, recordTarget } from "./profile";
import { loadSettings, saveSettings, type Settings } from "./settings";

interface ScenarioInfo {
  id: string;
  name: string;
  description: string;
}

interface ShipInfo {
  id: string;
  name: string;
  class: "interceptor" | "fighter" | "corvette" | "frigate" | "carrier";
  description: string;
  crew: number;
  length: number;
  mass: number;
  max_speed: number;
  max_acceleration: number;
  shield: number;
  cost: number;
}

type GameEvent =
  | { type: "state"; state: "loading" | "menu" | "flying" | "paused" }
  | { type: "scenarios"; scenarios: ScenarioInfo[]; loaded: string }
  | { type: "ships"; ships: ShipInfo[]; default: string }
  | { type: "loading_progress"; fraction: number }
  | { type: "target_reached"; seconds: number }
  | { type: "destroyed" }
  | { type: "input_captured"; captured: boolean }
  | { type: "error"; message: string };

type Command =
  | { type: "start_flight"; scenario?: string; ship?: string }
  | { type: "pause" }
  | { type: "resume" }
  | { type: "restart" }
  | { type: "quit_to_menu" }
  | { type: "join_server"; url: string }
  | { type: "update_settings"; settings: Settings };

const $ = <T extends HTMLElement = HTMLElement>(sel: string): T => {
  const el = document.querySelector<T>(sel);
  if (!el) throw new Error(`missing element ${sel}`);
  return el;
};

const canvas = $<HTMLCanvasElement>("#phoenix");
const screens = { loading: $("#loading"), menu: $("#menu"), paused: $("#paused"), outcome: $("#outcome") };
let state: string = "loading";
let captured = true;
// The scenario being flown, for the player's best times.
let flying: string | undefined;

function send(c: Command): void {
  send_command(JSON.stringify(c));
}

function show(which: keyof typeof screens | null): void {
  for (const [name, el] of Object.entries(screens)) el.classList.toggle("hidden", name !== which);
}

function refreshChrome(): void {
  const flying = state === "flying";
  $("#pause-button").classList.toggle("hidden", !flying);
  $("#hint").classList.toggle("hidden", !flying || captured || !screens.outcome.classList.contains("hidden"));
}

let toastTimer: number | undefined;
function toast(message: string): void {
  const el = $("#toast");
  el.textContent = message;
  el.classList.remove("hidden");
  window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => el.classList.add("hidden"), 6000);
}

function focusGame(): void {
  canvas.focus();
}

function handle(e: GameEvent): void {
  switch (e.type) {
    case "state":
      state = e.state;
      if (e.state === "menu") show("menu");
      else if (e.state === "paused") show("paused");
      else if (e.state === "flying") {
        show(null);
        focusGame();
      } else show("loading");
      break;
    case "scenarios":
      showScenarios(e.scenarios, e.loaded);
      break;
    case "ships":
      showShips(e.ships, e.default);
      break;
    case "loading_progress":
      $("#loading-text").textContent = `Building the world… ${Math.round(e.fraction * 100)}%`;
      $("#loading-bar").style.width = `${e.fraction * 100}%`;
      break;
    case "target_reached":
      recordTarget(flying, e.seconds);
      $("#outcome-title").textContent = "Target reached!";
      $("#outcome-text").textContent = `You made it in ${e.seconds.toFixed(1)} seconds.`;
      show("outcome");
      break;
    case "destroyed":
      $("#outcome-title").textContent = "Ship destroyed";
      $("#outcome-text").textContent = "Too many hard knocks. Ease off near the ground, the walls and the acid.";
      show("outcome");
      break;
    case "input_captured":
      captured = e.captured;
      break;
    case "error":
      toast(e.message);
      break;
  }
  refreshChrome();
}

// The menu's scenario list, one radio button per scenario Rust offers.
function showScenarios(list: ScenarioInfo[], loaded: string): void {
  const box = $("#scenarios");
  box.querySelectorAll(".scenario").forEach((el) => el.remove());
  for (const s of list) {
    const label = document.createElement("label");
    label.className = "scenario";
    const input = document.createElement("input");
    input.type = "radio";
    input.name = "scenario";
    input.value = s.id;
    input.checked = s.id === loaded;
    const text = document.createElement("div");
    const name = document.createElement("strong");
    name.textContent = s.name;
    const description = document.createElement("span");
    description.textContent = s.description;
    text.append(name, description);
    label.append(input, text);
    box.append(label);
  }
}

// The menu's ship picker: one dropdown, grouped by class, smallest first.
const SHIP_KEY = "phoenix-rising.ship";
let ships: ShipInfo[] = [];

function showShips(list: ShipInfo[], fallback: string): void {
  ships = list;
  const select = $<HTMLSelectElement>("#ship");
  select.replaceChildren();
  const groups = new Map<string, HTMLOptGroupElement>();
  for (const s of list) {
    let group = groups.get(s.class);
    if (!group) {
      group = document.createElement("optgroup");
      group.label = s.class[0].toUpperCase() + s.class.slice(1) + "s";
      groups.set(s.class, group);
      select.append(group);
    }
    const option = document.createElement("option");
    option.value = s.id;
    option.textContent = s.name;
    group.append(option);
  }
  const saved = localStorage.getItem(SHIP_KEY);
  select.value = list.some((s) => s.id === saved) ? saved! : fallback;
  describeShip();
}

function describeShip(): void {
  const s = ships.find((x) => x.id === selectedShip());
  if (!s) return;
  const crew = s.crew === 1 ? "pilot only" : `crew ${s.crew}`;
  $("#ship-info").textContent =
    `${s.description} ${s.length} m, ${s.mass} t, ${crew}. Top speed ${s.max_speed} m/s, ` +
    `acceleration ${s.max_acceleration} m/s², shield ${s.shield}. ${s.cost.toLocaleString()} credits.`;
}

function selectedShip(): string | undefined {
  return $<HTMLSelectElement>("#ship").value || undefined;
}

function selectedScenario(): string | undefined {
  return document.querySelector<HTMLInputElement>('input[name="scenario"]:checked')?.value;
}

function wireUi(settings: Settings): void {
  $("#ship").addEventListener("change", () => {
    const ship = selectedShip();
    if (ship) localStorage.setItem(SHIP_KEY, ship);
    describeShip();
  });
  $("#start").addEventListener("click", () => {
    flying = selectedScenario();
    recordFlight();
    send({ type: "start_flight", scenario: flying, ship: selectedShip() });
  });
  $("#resume").addEventListener("click", () => send({ type: "resume" }));
  $("#pause-button").addEventListener("click", () => send({ type: "pause" }));
  document.querySelectorAll(".restart").forEach((b) =>
    b.addEventListener("click", () => {
      show(null);
      recordFlight();
      send({ type: "restart" });
      focusGame();
    }),
  );
  document.querySelectorAll(".quit").forEach((b) => b.addEventListener("click", () => send({ type: "quit_to_menu" })));
  $<HTMLFormElement>("#join").addEventListener("submit", (ev) => {
    ev.preventDefault();
    send({ type: "join_server", url: $<HTMLInputElement>("#join-url").value });
  });

  const invert = $<HTMLInputElement>("#invert-pitch");
  const blur = $<HTMLInputElement>("#speed-blur");
  invert.checked = settings.invert_pitch;
  blur.value = String(settings.speed_blur);
  const update = () => {
    const next: Settings = { invert_pitch: invert.checked, speed_blur: Number(blur.value) };
    saveSettings(next);
    send({ type: "update_settings", settings: next });
  };
  invert.addEventListener("change", update);
  blur.addEventListener("change", update);
  $("#about").textContent = `Protocol v${protocol_version()}`;
}

async function main(): Promise<void> {
  await init();
  const settings = loadSettings();
  on_event((json: string) => handle(JSON.parse(json) as GameEvent));
  wireUi(settings);
  start("#phoenix", JSON.stringify(settings));
}

main().catch((err: unknown) => {
  console.error(err);
  $("#loading-text").textContent = `Failed to start: ${String(err)}`;
});
