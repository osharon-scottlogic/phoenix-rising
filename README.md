# Phoenix Rising

A vibe-coded arcade 3D flyer over procedurally generated terrain, in the browser.
Rust + Bevy compiled to WebAssembly, with a thin TypeScript shell.

- Design: [ARCHITECTURE.md](ARCHITECTURE.md) and [GAME_MECHANICS.md](GAME_MECHANICS.md)
- Rules for contributors and AI assistants: [CLAUDE.md](CLAUDE.md)

## Play locally

Needs Rust (the toolchain in `rust-toolchain.toml` installs itself), Node 22 and
`wasm-bindgen-cli` 0.2.131 (`cargo install wasm-bindgen-cli --version 0.2.131 --locked`).
Or open the repo in a GitHub Codespace, which sets all of that up.

```sh
(cd web && npm ci)
scripts/build-wasm.sh --dev      # faster build; drop --dev for an optimised one
cd web && npm run dev            # http://localhost:5173
```

### Controls

| Keys | Action |
|---|---|
| W / S or ↑ / ↓ | Nose down / up |
| A / D or ← / → | Roll left / right |
| Space or K | Gas |
| Shift or J | Brake (and reverse) |
| Gas + brake | Drift |
| P | Pause |
| Esc | Release the controls (click the view to take them back) |
| Gamepad | Left stick, RT gas, LT brake |

## Run the multiplayer server

```sh
cargo run -p phoenix-server          # ws://0.0.0.0:9001
PHOENIX_SCENARIO=hollow-core cargo run -p phoenix-server   # another bundled scenario
```

In a Codespace, make port 9001 public to get a `wss://` URL. The client's
"Join server" field is in place; joining a remote server lands in the next
milestone.

## Rendezvous (finding multiplayer games)

Players and arenas meet through a small, short-lived rendezvous server, then
connect directly. To start one, [create a Codespace with the **Rendezvous** dev
container configuration](https://codespaces.new/osharon-scottlogic/phoenix-rising?devcontainer_path=.devcontainer/rendezvous/devcontainer.json); it prints a `wss://` address to share. Details, the
message protocol and running it locally: [RENDEZVOUS.md](RENDEZVOUS.md).

## Checks

See [CLAUDE.md](CLAUDE.md#checks-before-a-pr). CI runs all of them on every pull
request; merging to `main` deploys the client to GitHub Pages and publishes the
server image to GHCR.
