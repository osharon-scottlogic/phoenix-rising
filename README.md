# Phoenix Rising

A 3D spaceship flyer over procedurally generated terrain and through tunnel mazes,
with a realistic look. A desktop game for Windows, macOS and Linux, built with
Godot 4.

> **In progress.** The game is being rebuilt in Godot 4 under `godot/`. The previous
> Rust + Bevy browser version still lives in `crates/` and `web/` until the Godot
> version catches up.

- Design: [ARCHITECTURE.md](ARCHITECTURE.md), [GAME_MECHANICS.md](GAME_MECHANICS.md) and [SHIPS.md](SHIPS.md)
- Rules for contributors and AI assistants: [CLAUDE.md](CLAUDE.md)

## Play

Download the latest build for your system from the project's download page (GitHub
Pages) or the latest GitHub Release.

- **Windows**: unzip and run `PhoenixRising.exe`.
- **macOS**: unzip and move the app to Applications. The build isn't notarised yet, so
  macOS blocks the first launch. Try to open it once, then go to System Settings >
  Privacy & Security and click **Open Anyway**.
- **Linux**: unzip and run `PhoenixRising.x86_64`.

### Controls

| Keys | Action |
|---|---|
| W / S or ↑ / ↓ | Crosshair down / up |
| A / D or ← / → | Crosshair left / right |
| Space or K | Gas |
| Shift or J | Brake (reverse at low speed; a hard brake at high speed flips the ship) |
| Gas + brake | Drift |
| P | Pause |
| Esc | Release the controls (click the view to take them back) |
| Gamepad | Left stick, RT gas, LT brake |

## Develop

Install [Godot 4.8](https://godotengine.org/download) (the standard build, not .NET) and
[Git LFS](https://git-lfs.com), then:

```sh
git lfs pull
godot --path godot            # open the editor; F5 runs the game
```

## Multiplayer

Players sign in with GitHub to a short-lived **rendezvous** server, which lists the open
arenas and their player counts and connects players directly to the one they pick. After
that, rendezvous is no longer needed. An **arena** is a desktop app that hosts the game.
Download it from the same page, or run it from source:

```sh
scripts/fetch-webrtc.sh                     # once: the WebRTC extension (not committed)
godot --path godot res://arena/arena.tscn -- --rendezvous wss://<rendezvous-url>
```

## Rendezvous (finding multiplayer games)

Players and arenas meet through a small, short-lived rendezvous server, then
connect directly. To start one, [create a Codespace with the **Rendezvous** dev
container configuration](https://codespaces.new/osharon-scottlogic/phoenix-rising?devcontainer_path=.devcontainer/rendezvous/devcontainer.json); it prints a `wss://` address to share. Details, the
message protocol and running it locally: [RENDEZVOUS.md](RENDEZVOUS.md).

## Checks

See [CLAUDE.md](CLAUDE.md#checks-before-a-pr). CI runs all of them on every pull request;
merging to `main` publishes the desktop builds as a GitHub Release, updates the download
page and the arena app.

To build the downloads yourself, install the export templates and run the export script.
The zips land in `build/dist/`:

```sh
scripts/install-godot.sh --templates   # Linux; elsewhere use the editor's template manager
scripts/fetch-webrtc.sh
scripts/export-desktop.sh
```
