# Phoenix Rising: notes for AI assistants

Read `ARCHITECTURE.md`, `GAME_MECHANICS.md` and `SHIPS.md` before changing anything. They are
the agreed design; code follows them, not the other way round.

The game is being rebuilt in **Godot 4.8** (GDScript) under `godot/`. The old Rust + Bevy
version in `crates/` and `web/` is frozen: don't change it, except to delete it once the Godot
version matches it.

## Layer rules (enforced by `scripts/check-layers.py` in CI)

Each layer may use the layers above it in this list, never the ones below.

| Folder (under `godot/`) | Owns | Must not |
|---|---|---|
| `core/` | Flight model (`step(state, controls, env, dt)`, the only place ship physics lives; all tuning numbers in `Tuning`), terrain heights, maze geometry, sonar, protocol messages, `Controls`, scenario and ship data types, `PROTOCOL_VERSION` | Use nodes, the scene tree, rendering, input, file or network I/O, `OS`/`Time`/`Engine`, autoloads or global state |
| `sim/` | The authoritative world and the message-driven `Server`, bots | Use anything outside `core/`; same bans as `core/` |
| `net/` | `LocalTransport`, `WebRtcTransport`, the rendezvous client | Know any game rule; use `sim/`, `game/` or `ui/` |
| `game/` | Scenes, visuals, camera, instruments, HUD, input, `AppState` | Decide any game rule. Glue and visuals only |
| `ui/` | Menus, scenario picker, join screen, settings | Touch the world directly; it goes through `AppState` |
| `arena/` | The arena desktop app: its own window, `sim::Server` behind `WebRtcTransport`, registered with rendezvous | Reference `game/` or `ui/`, or load ship models or world textures and shaders |

`godot/data/` (scenario and ship files, and `ScenarioLibrary`, the one script that reads them)
may be used by any layer except `core/` and `sim/`, which are handed parsed data.

Outside `godot/`, `rendezvous/` is the Node + TypeScript rendezvous server; its spec is
`RENDEZVOUS.md`.

- Game rules run in `core/` / `sim/`, never only in the client.
- Single-player runs the same `sim` `Server` in-process behind `LocalTransport`. Never add a
  separate single-player code path.
- Scenarios and ships are data (`godot/data/scenarios/*.json`, `godot/data/ships/*.json`),
  not code.
- Bump `PROTOCOL_VERSION` when any message changes shape.
- Statically typed GDScript everywhere. Untyped declarations are warnings, and warnings
  are errors.
- Every visual effect has a graphics-quality switch (`ARCHITECTURE.md` section 9).
- Only CC0 assets or our own work. List third-party assets in `godot/assets/CREDITS.md`.
  Binaries go through Git LFS.
- Ship models are built by scripts in `tools/blender/`; change the script, then re-export.

## Checks before a PR

```sh
python3 scripts/check-layers.py
scripts/fetch-webrtc.sh                                    # once: the WebRTC extension
godot --headless --path godot --import                     # import assets, fail on errors
godot --headless --path godot -s addons/gut/gut_cmdln.gd -gexit   # unit and server tests
godot --headless --path godot -- --smoke-test              # load each scenario, fly, quit
scripts/test-multiplayer.sh                                # rendezvous + arena + a player over WebRTC
cd rendezvous && npm ci && npm run check && npm test         # when rendezvous/ changes
```

CI also exports the Windows, macOS and Linux builds (`scripts/export-desktop.sh`, needs the
export templates); an export failure blocks the merge.
