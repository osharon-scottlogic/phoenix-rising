# Phoenix Rising: Software Architecture

Status: agreed design for the **browser version**. Multiplayer through rendezvous and an
in-browser arena (sections 10 and 11) is agreed but not built yet. Game mechanics are out of
scope for this document (see `GAME_MECHANICS.md` and `SHIPS.md`).

> **Back to the browser.** From December 2026 the project briefly moved to a Godot 4 desktop
> game. User testing showed players prefer a game in the browser, so this Rust + Bevy +
> WebAssembly version is the main line again. The Godot work is kept, unchanged, on the
> `godot-version` branch for reference; its design docs there describe the rendezvous
> server, the crosshair flight controls and the Hornet model, among other things.

## 1. Scope

- Arcade-style 3D flyer (spaceships) over procedurally generated terrain, running in the browser.
- Single-player and multiplayer (up to 12 players, player-vs-player combat).
- **Anyone can host a multiplayer game from the browser.** A player's own tab becomes the
  **arena**: it runs the authoritative simulation and other players connect to it directly.
  A short-lived **rendezvous** server lists arenas and introduces players to them (section
  10). There is no game server to deploy.
- Built mostly by one developer with AI assistance, expected to grow over months. Structure should resist drift.

## 2. Technology choices

| Concern | Choice |
|---|---|
| Simulation, rendering, game loop | Rust, compiled to WebAssembly |
| Engine | Bevy (ECS, fixed timestep, assets, input). WebGPU with WebGL2 fallback |
| Web shell | TypeScript + Vite |
| Multiplayer host | The **arena**: `sim::Server` running in a player's browser tab, the same build as the game |
| Transport | **WebRTC data channels** between each player and the arena, browser-native. Rendezvous (signalling and the arena list) over WebSockets (`wss://`) |
| Rendezvous | Small Node + TypeScript server in `rendezvous/`, spec in `RENDEZVOUS.md` |
| Assets | `.glb` models, KTX2 compressed textures, large binaries in Git LFS |

## 3. The core split

**Rust owns everything that runs per frame**: world state, physics, rendering, the game loop, the canvas, and in-world instruments (artificial horizon etc.).

**TypeScript is a thin shell**: page, menus, settings screens, loading screen, the Host and Join screens. It talks to Rust only through a small command/event API exposed by `crates/web`. No per-frame data crosses the WASM boundary.

The site has two pages. The **landing page** (`web/index.html`) loads no WASM: a pixel-art scene, the title, a short description, GitHub sign-in (or "Fly as guest") and the **main menu** (Training, Campaign, Multiplayer, Settings), greeting the player by rank ("Welcome back, ensign"). **Training** opens the game page (`web/play.html`), which loads the engine and offers the scenario list. Campaign, Multiplayer and Settings are shown disabled until they are built; the Host and Join screens will sit under Multiplayer.

## 4. Repository layout

```
crates/
  flight-model/   pure Rust: step(state, controls, dt) -> state. No Bevy, no I/O
  terrain-gen/    pure Rust: deterministic chunk generation from seed + coords. No Bevy, no I/O
  protocol/       all client/server message types + protocol version. Serialisation only
  sim/            authoritative simulation (world, ships, hits); uses flight-model, terrain-gen, protocol
  game/           Bevy client plugins: aircraft, terrain, camera, instruments, input, world-origin, net
  server/         native binary: hosts `sim` behind a WebSocket listener (to be retired, section 11)
  web/            WASM entry point, the JS-facing API, and the browser networking: WebRTC
                  transport, rendezvous client, arena host. Only crate that knows JavaScript exists
web/              Vite + TypeScript shell
rendezvous/       Node + TypeScript rendezvous server (RENDEZVOUS.md)
```

### Dependency rules (enforced in CI)

- `flight-model`, `terrain-gen`, `protocol` must not depend on Bevy, `wasm-bindgen`, `web-sys`, or any I/O crate.
- Only `crates/web` may depend on `wasm-bindgen` / `web-sys` / `js-sys`.
- `server` must not depend on `game` (no rendering on the server).
- A CI step checks the dependency graph (`cargo tree` / `cargo metadata` script) and fails the build on a violation. These rules are also stated in `CLAUDE.md` so AI assistants follow them.

## 5. Game loop and time

- Physics runs in Bevy `FixedUpdate` at **120 Hz**.
- Rendering runs at display rate and **interpolates** transforms between the last two fixed ticks, so high-refresh monitors don't stutter.
- The flight model is a pure function called once per fixed tick; Bevy systems are glue only.

## 6. World scale

- **Floating origin from day one.** The client shifts the world so the local player stays near (0,0,0), avoiding `f32` precision loss far from the origin.
- The server stores positions in a precision-safe form (`f64` or sector + local offset); the client converts to origin-relative `f32` for rendering.

## 7. Threading

- Single-threaded WASM (no `SharedArrayBuffer`, no COOP/COEP headers required, so GitHub Pages works).
- Terrain generation is time-sliced across frames. Because `terrain-gen` is a pure function, it can move to a Web Worker later without redesign.

## 8. State ownership

- **Rust is the single source of truth** for app state, modelled as Bevy `States`: `Loading`, `Menu`, `Flying`, `Paused` (single-player only).
- TS sends commands (`start_flight`, `pause`, `host_game`, `join_arena`, ...) and renders only what Rust reports via events.
- Exception: **settings** (including the last rendezvous URL and extra ICE servers) and the GitHub sign-in token are stored by TS in `localStorage` and passed to Rust at startup and on change.
- For now the **player's profile and stats** (visits, flights, targets reached, best times, rank) are kept by TS in `localStorage`, per GitHub login (or one shared "guest" record). The game page updates them from Rust's events (`target_reached`). They move to a server once there is one to keep them.

## 9. Input

- One input plugin converts keyboard, mouse and gamepad into a per-tick `Controls` value:
  - `pitch` (nose up/down), `roll` (left/right): analog axes, keyboard input smoothed
  - `gas`, `brake`: **separate** buttons, never merged into one axis (both held = drift, interpreted by the flight model)
  - `fire`, `switch_weapon`: buttons
  - `pause`: single-player only
- Gameplay input is active only while the canvas is focused and the player hasn't pressed Escape.
- On Escape or focus loss, `Controls` **snaps to neutral** (browsers may not deliver key-up events after focus leaves). The world keeps running; there is no auto-pause, because multiplayer can't pause.

## 10. Networking

- **Authoritative server.** Clients send `Controls` only; the server (`sim::Server`) decides positions, hits and outcomes.
- **Single-player uses the same server code**, running in-process inside the WASM build, behind the same message API. There is no separate single-player code path.
- **Client-side prediction** for the local ship with server reconciliation; remote ships are interpolated from snapshots.
- No bit-exact determinism. Small float differences between browsers and machines are corrected by the server. (Rollback netcode is explicitly not a goal.)
- **No pause in multiplayer.**
- `protocol` carries a version number checked on connect; mismatched clients (e.g. a stale cached Pages build) are refused with a clear message. **Bump `PROTOCOL_VERSION` whenever a message changes shape.**

### Rendezvous and arenas

`RENDEZVOUS.md` owns the details; this section records how the game plugs in.

```
  player ──wss──▶ rendezvous ◀──wss── arena        (sign in, arena list, signalling)
  player ◀════ WebRTC data channel ════▶ arena      (the game)
```

- **Arena**: a browser tab running the game in host mode. From the main menu,
  **Host a game** asks for an arena name, a scenario and a rendezvous URL. The tab then runs
  `sim::Server` in-process (exactly as in single-player), registers with rendezvous, and
  accepts players over WebRTC. **The host plays in the same tab** through the in-process
  transport, like single-player, while remote players reach the same `Server` over WebRTC.
  Closing the tab ends the game for everyone.
- **Rendezvous**: a small, short-lived server that anyone can start quickly (for example in
  a GitHub Codespace), reached over `wss://`. Players and arenas sign in with **GitHub**. It
  lists the connected arenas with how many players each has, and passes WebRTC signalling
  (SDP offers and answers, ICE candidates) between a player and the arena they pick.
- **Once a player is connected to an arena, the player leaves rendezvous**, and the game
  continues even if rendezvous goes away. The arena stays connected to rendezvous only to
  stay listed and accept new players.
- **Join**: the main menu's Join screen takes a rendezvous URL (remembered in settings),
  uses the GitHub sign-in from the landing page, lists arenas with player counts (full arenas and other game versions
  greyed out) and joins one.
- **Where the code lives**: the WebRTC transport, the rendezvous client and the arena host
  are Rust in `crates/web`, using `web-sys` (`RtcPeerConnection`, `RtcDataChannel`,
  `WebSocket`). Game messages never cross into TypeScript, keeping the "no per-frame data
  crosses the WASM boundary" rule. The TS shell only shows the Host and Join screens and
  sends commands (`host_game`, `find_arenas`, `join_arena`) and receives events (arena list,
  joined, failed). **GitHub sign-in** (the device flow) is TypeScript on the landing page,
  because it happens before the engine loads; the token goes to Rust like a setting.
- **Transport interface**: `game` sees one transport type for every case: in-process for
  single-player and for the host, WebRTC for a remote player. `sim::Server` sees one client
  per player whichever transport carries it.
- Snapshots and controls go over an **unreliable** data channel
  (`ordered: true, maxRetransmits: 0`: late packets are dropped, never resent); everything else over a reliable one.
- **Background tabs**: browsers throttle timers and stop `requestAnimationFrame` in hidden
  tabs, which would stall the arena's simulation. The arena warns its host to keep the tab
  visible. Moving the arena's `sim::Server` into a Web Worker is the planned fix (section 13).

## 11. Hosting and deployment

- **Client**: static build (WASM + JS + assets) deployed to **GitHub Pages**. Fully playable single-player there, and the same page hosts and joins multiplayer games.
- **Arena**: nothing to deploy. Any player's tab on the Pages build can be an arena. Because it only makes outbound connections (to rendezvous and, through WebRTC, to players), it works from home and office networks without opening ports.
- **Rendezvous**: run on demand, usually in a **GitHub Codespace** with its port forwarded as public HTTPS, giving a `wss://` URL. Codespaces stop after idle timeout (30 min default, 4 h max); rendezvous is meant to be disposable. Steps in `RENDEZVOUS.md`.
- The Pages client is served over HTTPS, so rendezvous must be `wss://` (or `ws://localhost` for local development).
- **NAT**: WebRTC connects directly when it can, using a public STUN server. There is no relay by default; settings accept extra ICE servers (for example a TURN server someone runs) for players behind strict NATs.
- **The native `server` crate** (WebSockets, Docker image on GHCR) predates the arena. It stays until the browser arena works, then is retired along with its image, unless we decide to keep a headless arena (section 13).
- **CI (GitHub Actions)** on merge to `main`: build and optimise WASM, deploy client to Pages, and publish the native server's Docker image while that crate exists.

## 12. Testing (merge bar)

1. Unit tests on pure crates (e.g. "neutral controls in level flight stay roughly level for 10 s"; terrain chunks are deterministic for a given seed).
2. Headless server test: scripted bot inputs fly 12 ships for a simulated minute with no errors or desyncs.
3. Browser smoke test (Playwright): page loads, canvas renders, no console errors.
4. Dependency-rule check from section 4.
5. **Multiplayer test** (Playwright, once the arena exists): start a rendezvous with dev sign-in, open one page as the arena and another as a player, join over WebRTC, fly for a few seconds, and check the arena lists two players.
6. Rendezvous unit tests (`cd rendezvous && npm test`) when `rendezvous/` changes.

## 13. Open questions

- Network snapshot rate and interpolation delay.
- Whether the in-process single-player server needs a different tick budget on low-end devices.
- Running the arena's `sim::Server` in a Web Worker so a hidden host tab keeps ticking, and how the host's own client talks to it then.
- Whether to keep a headless arena (for dedicated hosts and CI) or retire the native `server` crate entirely.
- What to do for players whose network blocks a direct WebRTC connection, given that rendezvous does not stay in the connection.
- Which pieces of the Godot work on `godot-version` (rendezvous server, crosshair flight with two engines, the Hornet model, realistic rendering) to bring across.
