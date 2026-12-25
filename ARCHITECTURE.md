# Phoenix Rising: Software Architecture

Status: agreed design, no code yet. Game mechanics are out of scope for this document.

## 1. Scope

- Arcade-style 3D flyer (spaceships) over procedurally generated terrain, running in the browser.
- Single-player and multiplayer (up to 12 players, player-vs-player combat).
- Built mostly by one developer with AI assistance, expected to grow over months. Structure should resist drift.

## 2. Technology choices

| Concern | Choice |
|---|---|
| Simulation, rendering, game loop | Rust, compiled to WebAssembly |
| Engine | Bevy (ECS, fixed timestep, assets, input). WebGPU with WebGL2 fallback |
| Web shell | TypeScript + Vite |
| Multiplayer server | Native Rust binary (headless), same simulation crates as the client |
| Transport | WebSockets (`wss://`). WebRTC data channels deferred |
| Assets | `.glb` models, KTX2 compressed textures, large binaries in Git LFS |

## 3. The core split

**Rust owns everything that runs per frame**: world state, physics, rendering, the game loop, the canvas, and in-world instruments (artificial horizon etc.).

**TypeScript is a thin shell**: page, menus, settings screens, loading screen, "join server by URL". It talks to Rust only through a small command/event API exposed by `crates/web`. No per-frame data crosses the WASM boundary.

## 4. Repository layout

```
crates/
  flight-model/   pure Rust: step(state, controls, dt) -> state. No Bevy, no I/O
  terrain-gen/    pure Rust: deterministic chunk generation from seed + coords. No Bevy, no I/O
  protocol/       all client/server message types + protocol version. Serialisation only
  sim/            authoritative simulation (world, ships, hits); uses flight-model, terrain-gen, protocol
  game/           Bevy client plugins: aircraft, terrain, camera, instruments, input, world-origin, net
  server/         native binary: hosts `sim` behind a WebSocket listener
  web/            WASM entry point and the JS-facing API. Only crate that knows JavaScript exists
web/              Vite + TypeScript shell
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
- TS sends commands (`start_flight`, `pause`, `join_server(url)`, ...) and renders only what Rust reports via events.
- Exception: **settings** are stored by TS in `localStorage` and passed to Rust at startup and on change.

## 9. Input

- One input plugin converts keyboard, mouse and gamepad into a per-tick `Controls` value:
  - `pitch` (nose up/down), `roll` (left/right): analog axes, keyboard input smoothed
  - `gas`, `brake`: **separate** buttons, never merged into one axis (both held = drift, interpreted by the flight model)
  - `fire`, `switch_weapon`: buttons
  - `pause`: single-player only
- Gameplay input is active only while the canvas is focused and the player hasn't pressed Escape.
- On Escape or focus loss, `Controls` **snaps to neutral** (browsers may not deliver key-up events after focus leaves). The world keeps running; there is no auto-pause, because multiplayer can't pause.

## 10. Networking

- **Authoritative dedicated server.** Clients send `Controls` only; the server decides positions, hits and outcomes.
- **Single-player uses the same server code**, running in-process inside the WASM build, behind the same message API. There is no separate single-player code path.
- **Client-side prediction** for the local ship with server reconciliation; remote ships are interpolated from snapshots.
- No bit-exact determinism. Small native-vs-WASM float differences are corrected by the server. (Rollback netcode is explicitly not a goal.)
- **No pause in multiplayer.**
- `protocol` carries a version number checked on connect; mismatched clients (e.g. a stale cached Pages build) are refused with a clear message. Client and server are released and versioned together.
- Transport: WebSockets only for now. WebRTC needs a TURN relay to work through tunnels, so it's deferred until latency demands it.

## 11. Hosting and deployment

- **Client**: static build (WASM + JS + assets) deployed to **GitHub Pages**. Fully playable single-player there.
- **Server (development)**: run in **GitHub Codespaces** with the port forwarded as public HTTPS, giving a `wss://` URL. Codespaces stop after idle timeout (30 min default, 4 h max), so this is for test sessions only.
- The client has a "join server by URL" field since the address changes per session.
- A plain `ws://` LAN address won't work from the HTTPS Pages client (mixed content), so any non-Codespaces host also needs `wss://` (e.g. via a tunnel).
- **Production hosting**: undecided, to be chosen later. The server is packaged as a Docker image so it can move anywhere.
- **CI (GitHub Actions)** on merge to `main`: build and optimise WASM, deploy client to Pages, publish server Docker image.

## 12. Testing (merge bar)

1. Unit tests on pure crates (e.g. "neutral controls in level flight stay roughly level for 10 s"; terrain chunks are deterministic for a given seed).
2. Headless server test: scripted bot inputs fly 12 ships for a simulated minute with no errors or desyncs.
3. Browser smoke test (Playwright): page loads, canvas renders, no console errors.
4. Dependency-rule check from section 4.

## 13. Open questions

- Production server hosting and budget.
- Network snapshot rate and interpolation delay.
- Whether the in-process single-player server needs a different tick budget on low-end devices.
