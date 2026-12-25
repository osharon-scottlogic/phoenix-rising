# Phoenix Rising: notes for AI assistants

Read `ARCHITECTURE.md`, `GAME_MECHANICS.md` and `SHIPS.md` before changing anything. They are
the agreed design; code follows them, not the other way round.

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
| `web` | WASM entry and the JS command/event API |
| `web/` (TS) | Page, menus, settings. Talks to Rust only via commands and events |

- Game rules run in `sim` / `flight-model`, never only in the client.
- Single-player runs the same `sim::Server` in-process. Never add a separate
  single-player code path.
- Scenarios are data (`assets/scenarios/*.json`), not code.
- No per-frame data crosses the WASM boundary.
- Bump `PROTOCOL_VERSION` when any message changes shape.

## Checks before a PR

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 scripts/check-deps.py
scripts/build-wasm.sh && (cd web && npm run build && npx playwright test)
```
