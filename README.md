# Phoenix Rising

A vibe-coded arcade 3D flyer over procedurally generated terrain, in the browser.
Rust + Bevy compiled to WebAssembly, with a thin TypeScript shell. Play alone, host a
multiplayer game from your own browser tab, or join someone else's.

> A Godot 4 desktop version was tried and set aside after user testing showed players
> prefer the browser. It is kept on the [`godot-version`](https://github.com/osharon-scottlogic/phoenix-rising/tree/godot-version) branch
> for reference.

- Design: [ARCHITECTURE.md](ARCHITECTURE.md), [GAME_MECHANICS.md](GAME_MECHANICS.md),
  [SHIPS.md](SHIPS.md) and, for multiplayer, [RENDEZVOUS.md](RENDEZVOUS.md)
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

The site opens on the landing page. Pick **Fly as guest** (or sign in with GitHub, below),
then **Training** to fly. The game page itself is `http://localhost:5173/play.html`.

### Signing in with GitHub locally

Sign-in goes through a rendezvous server ([RENDEZVOUS.md](RENDEZVOUS.md) section 4), which
needs the game's GitHub OAuth App client ID:

```sh
cd rendezvous && npm ci
GITHUB_CLIENT_ID=<client id> npm start     # ws://localhost:8787, the landing page's default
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

## Multiplayer

Planned (see [RENDEZVOUS.md](RENDEZVOUS.md)); not built yet.

1. Someone starts a **rendezvous** server, usually in a GitHub Codespace, and shares its
   `wss://` address.
2. A player picks **Host a game** in the main menu. Their tab becomes the **arena**: it runs
   the game for everyone and they play in it too. Keep that tab open and visible.
3. Others pick **Join**, enter the rendezvous address, sign in with GitHub and pick the arena.

The old native WebSocket server (`cargo run -p phoenix-server`) still builds but can't be
joined from the client; it is retired once the browser arena works.

## Checks

See [CLAUDE.md](CLAUDE.md#checks-before-a-pr). CI runs all of them on every pull
request; merging to `main` deploys the client to GitHub Pages and, until the native server is
retired, publishes its image to GHCR.
