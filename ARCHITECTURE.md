# Phoenix Rising: Software Architecture

Status: agreed design for the **Godot 4 version**. It replaces the Rust + Bevy
browser build, which stays in `crates/` and `web/`, frozen, until the Godot
version matches it and is then deleted. Game mechanics are out of scope for
this document (see `GAME_MECHANICS.md` and `SHIPS.md`).

## 1. Scope

- 3D flyer (spaceships) over procedurally generated terrain and through tunnel
  mazes, with a **realistic look** (reference: Star Citizen).
- A **desktop game** for Windows, macOS and Linux.
- Single-player and multiplayer (up to 12 players, player-vs-player combat).
- Multiplayer goes through a **randevu** server that lists players and arenas
  and connects players directly to an **arena** that hosts the game, so arenas
  can run inside private networks.
- Built mostly by one developer with AI assistance, expected to grow over
  months. The structure should resist drift.

## 2. Technology choices

| Concern | Choice |
|---|---|
| Engine | **Godot 4.8** (latest stable). Upgrade minor versions deliberately, one PR at a time |
| Language | **GDScript, statically typed** (every variable, argument and return value has a type; the project treats untyped code as a warning, and warnings as errors) |
| Renderer | **Forward+** (Vulkan on Windows and Linux, Metal on macOS, D3D12 optional). See section 9 for a later web build |
| Physics | Our own flight model (section 5). Godot's physics engine is not used for ships |
| Transport | **WebRTC** data channels (`WebRTCMultiplayerPeer`), signalled through randevu. Desktop builds bundle the `webrtc-native` GDExtension. Single-player uses an in-process transport |
| Assets | `.glb` models, PBR textures, HDR skies. Large binaries in **Git LFS**. Only CC0 assets or our own work |
| Tests | **GUT** (Godot Unit Test), run headless in CI |

## 3. The core split

The project is split into layers. Each layer may use the ones above it in this
list, never the ones below.

1. **`core/`**: pure rules. Flight model, terrain heights, maze geometry,
   sonar, protocol messages, scenario and ship data. Plain `RefCounted`
   classes and static functions. **No nodes, no scene tree, no rendering, no
   file or network I/O, no `Engine`/`OS`/`Time` calls, no global state.**
   Deterministic for the same inputs. This is the part a later web build or
   another tool can reuse unchanged.
2. **`sim/`**: the authoritative world and the message-driven `Server`. Runs
   `core` once per fixed tick for every ship, decides hits and outcomes.
   No rendering, no input, no transport details. Data files are loaded by the
   caller and passed in.
3. **`net/`**: transports. `LocalTransport` (in-process, single-player),
   `WebRtcTransport` (multiplayer) and the randevu client. Moves protocol
   messages; knows no game rules.
4. **`game/`**: the client. Scenes and nodes for ships, terrain, water, sky,
   tunnels, camera, instruments, HUD, input and effects. **Glue and visuals
   only: no game rules.** It predicts the local ship with `core` (section 10)
   but never decides outcomes.
5. **`ui/`**: main menu, scenario picker, join screen, settings, pause.
6. **`arena/`**: the headless entry point. Runs `sim::Server` behind
   `WebRtcTransport` and registers with randevu. Never touches `game/` or
   `ui/`.

### Layer rules (enforced in CI)

`scripts/check-layers.py` reads every `.gd` file and fails the build on a
violation:

- `core/` must not `extends` any `Node`, and must not reference `Node`,
  `SceneTree`, `RenderingServer`, `Input`, `FileAccess`, `DirAccess`,
  `ResourceLoader`, `OS`, `Time`, `Engine`, `HTTPRequest`, `WebSocketPeer`,
  `WebRTC*`, `MultiplayerPeer` or autoload singletons.
- `sim/` may only use `core/`. Same banned list as `core/`, except that a
  `Server` may be driven by a node owned by its caller.
- `net/` may only use `core/` (for messages). No `sim/`, `game/`, `ui/`.
- `arena/` must not reference `game/` or `ui/`, nor load `.glb`, textures or
  shaders.
- No layer uses a class or loads a script from a layer later in the list
  (for example, `core/` may never use anything in `sim/`).

These rules are also stated in `CLAUDE.md` so AI assistants follow them.

## 4. Repository layout

```
godot/                     the Godot project (res://)
  project.godot
  core/                    pure rules (layer 1)
  sim/                     world, Server, bots (layer 2)
  net/                     transports, randevu client (layer 3)
  game/                    client scenes and scripts (layer 4)
  ui/                      menus and settings (layer 5)
  arena/                   headless server entry (layer 6)
  data/
    scenarios/*.json       maps and goals (data, not code)
    ships/*.json           hull stats, seats, collision shapes
  assets/                  models, textures, skies, sounds (Git LFS)
  addons/                  gut, webrtc-native (pinned versions)
  tests/                   GUT tests, mirroring the folders above
tools/blender/             Python scripts that build ship models in Blender
scripts/                   check-layers.py, export helpers
site/                      the GitHub Pages download page
crates/, web/              the frozen Rust + Bevy version (to be deleted)
```

Scenario files move from `assets/scenarios/` into `godot/data/scenarios/`
(Godot can only read inside its project). The JSON shape stays the same.

## 5. Game loop and time

- The simulation runs in `_physics_process` at **120 Hz**
  (`physics/common/physics_ticks_per_second = 120`). The flight model is a
  pure function called once per tick per ship.
- Rendering runs at display rate. **Physics interpolation** is on, so moving
  nodes are drawn between the last two ticks and high-refresh monitors don't
  stutter.
- The camera is updated after interpolation, so the chase camera stays locked
  to the drawn ship.

## 6. World scale and precision

- GDScript `float` is 64-bit, but `Vector3` is 32-bit in standard Godot
  builds. `core` and `sim` store positions as `Vector3`. At a 1 m hull scale
  that is accurate to well under a millimetre up to about 16 km from the
  origin, which covers every planned map (the biggest today is 2 km).
- Maps are limited to **16 km** on a side. If a future map needs more, we
  switch to a floating origin in `game/` and sector + offset positions in
  `sim/`, or to a double-precision engine build. Not before.

## 7. Threading

- Terrain meshes and collision height lookups for a chunk are built on worker
  threads (`WorkerThreadPool`) and handed to the scene on the main thread.
  `core/` is pure, so this needs no locks.
- The simulation itself is single-threaded and deterministic in order.

## 8. State ownership

- App state is a single `AppState` autoload in `game/` with the states
  `Loading`, `Menu`, `Flying`, `Paused` (single-player only).
- `ui/` scenes ask `AppState` to change state (start flight, pause, join) and
  show what it reports. They never touch the world directly.
- **Settings** (graphics quality, key bindings, display name, last randevu
  URL) are stored in `user://settings.cfg` via `ConfigFile` and applied on
  start and on change.

## 9. Rendering (realistic look)

The aim is a believable, physically lit world, readable at speed. Every effect
below is switched by the graphics quality setting (Low / Medium / High /
Ultra), so mid-range hardware holds 60 fps at 1080p on Medium.

| Area | Approach |
|---|---|
| Lighting | One directional sun with cascaded shadows, physically based sky (`PhysicalSkyMaterial` or a sky shader) and image-based lighting from it. SDFGI for outdoor bounce light on High and above, SSIL/SSAO below that |
| Post | AgX tonemapping, auto exposure, glow/bloom for engines and lights, TAA or FSR, light motion blur at high speed (strength is a setting, see `GAME_MECHANICS.md` 4) |
| Atmosphere | Volumetric fog for distance haze and low cloud, a cloud layer in the sky shader |
| Terrain | Chunked height-field meshes from `core` terrain with LOD rings; a triplanar splat shader blending rock, grass, scree, sand and snow by height and slope, with detail normals up close |
| Water | Custom shader: depth-based colour and transparency (from the map's water transparency), screen-space refraction and reflection, shore foam. Acidity tints it sickly green and adds rising bubbles |
| Tunnels (maze) | Rock walls built from the maze grid with chamfered edges, triplanar rock material with displacement on High, dust particles, ship spotlights; the glowing core lights the shafts around it |
| Ships | Detailed PBR models (section 13), emissive engines with heat haze, landing lights, a per-player `paint` tint |
| HUD and instruments | 2D overlay plus the two instrument spheres, each rendered in its own `SubViewport` (`GAME_MECHANICS.md` 11). They keep a clean, legible instrument style rather than a realistic one |

**Later web build.** Godot's browser export only offers the Compatibility
(WebGL2) renderer. Because rules live in `core/` and `sim/` and every effect
has a quality switch, a lighter web version can be exported from the same
project later by adding a "Web" quality tier that turns off SDFGI, volumetric
fog and SSR. WebRTC works in browsers natively. Not in scope now.

## 10. Networking

- **Authoritative server.** Clients send `Controls` only; the server decides
  positions, hits and outcomes.
- **Single-player uses the same server code**: `sim::Server` runs in-process
  behind `LocalTransport`, with the same messages. There is no separate
  single-player code path.
- **Client-side prediction** for the local ship (with `core` flight model) and
  server reconciliation; remote ships are interpolated from snapshots.
- No bit-exact determinism. Small differences between machines are corrected
  by the server. Rollback netcode is not a goal.
- **No pause in multiplayer.**
- Messages are defined once in `core/protocol.gd` and carry a
  `PROTOCOL_VERSION` checked on connect; mismatched clients are refused with a
  clear message. **Bump `PROTOCOL_VERSION` whenever a message changes shape.**
  The Godot version starts at 4 (the Bevy version ended at 3).

### Randevu and arenas

Owned by the multiplayer work; this section records how the game plugs in.

- **Randevu**: a small server, run in a GitHub Codespace, reached over
  `wss://`. It lists connected players and arenas and passes WebRTC signalling
  (SDP offers and answers, ICE candidates) between them. Players identify with
  a typed display name; an arena may require a join code. When a direct
  connection fails (strict NAT), randevu relays the traffic.
- **Arena**: this Godot project exported for Linux (and runnable on any
  desktop) with `--headless`, entering at `arena/`. It registers with randevu,
  accepts players over WebRTC and runs `sim::Server`. Because it only makes
  outbound connections to randevu, it can run inside a private network.
- **Client**: `ui/` has a Join screen (randevu URL, display name, list of
  arenas, join code). `net/` exposes one interface to `game/`: connect to a
  randevu URL, list arenas, join one, and receive a connected transport that
  carries protocol messages exactly like `LocalTransport`.
- The randevu message shapes are specified by the multiplayer work and
  recorded in its own document.

## 11. Input

- One input script converts keyboard, mouse and gamepad into a per-tick
  `Controls` value, using Godot input actions so keys can be rebound:
  - `pitch` (nose up/down), `roll` (left/right): analog axes, keyboard input
    smoothed
  - `gas`, `brake`: **separate** buttons, never merged into one axis (both
    held = drift, interpreted by the flight model)
  - `fire`, `switch_weapon`: buttons
  - `pause`: single-player only
- Default bindings are the ones in `README.md`, unchanged from the Bevy
  version.
- Gameplay input is active only while the game window has focus and the
  player hasn't pressed Escape. On Escape or focus loss, `Controls` **snaps to
  neutral**. The world keeps running; there is no auto-pause, because
  multiplayer can't pause.

## 12. Builds, releases and hosting

- **CI (GitHub Actions)** on every pull request: layer check, GUT tests,
  headless smoke run, and test exports for Windows, macOS and Linux (using the
  official Godot export templates, pinned).
- **On merge to `main`**: export all three desktop builds and the Linux arena,
  publish them as a GitHub Release, and deploy `site/` to **GitHub Pages** as a
  download page linking to the latest release. The Bevy browser build is no
  longer deployed.
- **macOS**: universal build (Apple Silicon and Intel). Until we have an Apple
  Developer ID it is only ad-hoc signed and not notarised, so macOS blocks the
  first launch. Players allow it once in System Settings > Privacy & Security
  > Open Anyway (since macOS 15 the right-click > Open shortcut no longer
  works).
- **Arena image**: the Linux headless arena is also published as a Docker
  image to GHCR, so it can run anywhere.

## 13. Assets

- Ships are built by **Python scripts for Blender** in `tools/blender/`, so a
  model can be regenerated and changed by editing code. The exported `.glb`
  and its baked textures are committed (Git LFS). Conventions and budgets are
  in `SHIPS.md` section 8.
- Textures and skies come from **CC0 libraries** (Poly Haven, ambientCG) or
  are made by us. Each third-party asset is listed in `godot/assets/CREDITS.md`
  with its source and licence, even when CC0.
- The arena never loads models, textures or shaders. Collision shapes come
  from ship data files.

## 14. Testing (merge bar)

1. **Unit tests** (GUT) on `core/`: the existing Rust tests ported first, so
   the flight model behaves as it does today (e.g. "neutral controls in level
   flight stay roughly level for 10 s"; terrain is deterministic for a seed;
   sonar cannot see through walls).
2. **Headless server test**: scripted bots fly 12 ships for a simulated minute
   in each bundled scenario with no errors or desyncs.
3. **Smoke test**: the game starts headless, loads each scenario, flies a
   few hundred ticks and quits with no script errors.
4. **Layer check** from section 3.
5. **Exports succeed** for Windows, macOS and Linux.

## 15. Open questions

- Apple Developer ID for signed and notarised macOS builds (costs money).
- Network snapshot rate and interpolation delay.
- Which randevu relay limits apply (bandwidth, number of relayed games).
- When to delete `crates/` and `web/`.
