# Phoenix Rising: notes for AI assistants

Read `ARCHITECTURE.md`, `GAME_MECHANICS.md` and `SHIPS.md` before changing anything. They are
the agreed design; code follows them, not the other way round. Multiplayer hosting
(rendezvous and the in-browser arena) is specified in `RENDEZVOUS.md`.

This is the browser version (Rust + Bevy + WebAssembly), and it is the main line. A Godot 4
desktop rewrite was tried and dropped after user testing; it is kept on the `godot-version`
branch for reference only. Don't merge from it. Bring a piece across only when asked, and
rewrite it to fit this design.

## Dependency rules (enforced by `scripts/check-deps.py` in CI)

- `flight-model`, `terrain-gen` and `protocol` stay pure: no Bevy, no
  `wasm-bindgen` / `web-sys` / `js-sys`, no I/O crates. Not even indirectly.
- Only `crates/web` may depend on `wasm-bindgen` / `web-sys` / `js-sys`.
- `server` must not depend on `game` (no rendering on the server).

## Where things go

| Crate | Owns |
|---|---|
| `protocol` | Every message type, `Controls`, map/scenario data, `PROTOCOL_VERSION` |
| `flight-model` | `step(state, controls, env, dt)`: the only place ship physics lives. All tuning numbers are in `Tuning` |
| `terrain-gen` | Deterministic heights from seed + coordinates |
| `sim` | The authoritative world and the message-driven `Server` |
| `game` | Bevy plugins. Glue only: no game rules here |
| `server` | Native binary: `sim::Server` behind WebSockets |
| `web` | WASM entry, the JS command/event API, and browser networking: `WebRtcTransport`, `RendezvousClient`, `ArenaHost`, `GitHubAuth` |
| `web/` (TS) | Page, menus, settings, Host and Join screens. Talks to Rust only via commands and events |
| `rendezvous/` (TS, Node) | The rendezvous server. Lists arenas and passes WebRTC signalling; never game traffic |

- Game rules run in `sim` / `flight-model`, never only in the client.
- Single-player runs the same `sim::Server` in-process. Never add a separate
  single-player code path.
- The **arena** is the game in host mode in a browser tab: the same `sim::Server`,
  with remote players on WebRTC and the host on the in-process transport. Never add a
  separate arena build or a second copy of any rule.
- Scenarios are data (`assets/scenarios/*.json`), not code.
- No per-frame data crosses the WASM boundary. Game messages over WebRTC stay in Rust.
- Bump `PROTOCOL_VERSION` when any message changes shape.

## Checks before a PR

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 scripts/check-deps.py
scripts/build-wasm.sh && (cd web && npm run build && npx playwright test)
cd rendezvous && npm ci && npm run check && npm test         # when rendezvous/ changes
```
