# Phoenix Rising: Rendezvous and arenas

Status: agreed design. How players find an arena and get a direct connection
to it. The game side is summarised in `ARCHITECTURE.md` section 10; this
document owns the details.

## 1. The pieces

| Piece | What it is | Lifetime |
|---|---|---|
| **Rendezvous** | Small Node + TypeScript server (`rendezvous/`). Lists arenas and passes WebRTC signalling. | Short-lived, started for an ad-hoc session (usually in a Codespace) |
| **Arena** | The Godot game in arena mode (`-- --arena --rendezvous <url>`). Runs the authoritative sim. | As long as its host wants |
| **Player** | The Godot game. | One game |

Rendezvous never carries game traffic. It is only a meeting point.

```
  player ──wss──▶ rendezvous ◀──wss── arena        (sign in, list, signalling)
  player ◀════ WebRTC data channel ════▶ arena      (the game)
```

## 2. Rules

- Players and arenas connect to rendezvous over WebSocket (`wss://` in a
  Codespace, `ws://` on localhost) and sign in with GitHub.
- Rendezvous lists arenas with how many players each has.
- A player picks an arena. Rendezvous passes the WebRTC offer, answer and ICE
  candidates between them. Once the data channel is open **the player closes
  its rendezvous connection**, and the game no longer depends on rendezvous.
- The **arena stays connected** to rendezvous only to stay listed and to
  receive new joiners. If rendezvous goes away, games in progress carry on, but
  nobody new can join until the arena connects to a new rendezvous.
- There is no relay. If WebRTC can't punch through both NATs (strict or
  symmetric NAT, some mobile and corporate networks), the join fails with a
  clear message. The game's settings accept extra ICE servers (for example a
  TURN server someone runs), which the player and the arena pass straight to
  WebRTC; rendezvous is not involved.
- Default ICE server: `stun:stun.l.google.com:19302`.

## 3. Running a rendezvous in a Codespace

Codespaces forward TCP only, over HTTPS at
`https://<codespace-name>-<port>.app.github.dev`. A port marked Public needs no
GitHub login to reach, and WebSockets work through it. No UDP, which is why
rendezvous can't be a STUN or TURN server.

1. [Create a Codespace with the **Rendezvous** dev container configuration](https://codespaces.new/osharon-scottlogic/phoenix-rising?devcontainer_path=.devcontainer/rendezvous/devcontainer.json)
   (`.devcontainer/rendezvous/devcontainer.json`). It is small (2 cores) and
   starts in about a minute.
2. On start it runs `rendezvous/start-codespace.sh`, which starts the server on
   port 8787, makes the port Public and prints the `wss://` URL to share.
3. A Codespace stops after its idle timeout (30 minutes by default, 4 hours at
   most). Traffic on a shared port does not count as activity; terminal
   output does. Rendezvous logs a line for each sign-in and join, so it stays
   up while people use it and stops on its own once they don't. That's
   intended: a rendezvous is disposable.

To start it again by hand (after Ctrl+C, or in any Codespace of this repo):
`bash rendezvous/start-codespace.sh`.

Locally: `cd rendezvous && npm ci && npm start` (port 8787, or `PORT`), then
use `ws://localhost:8787`.

## 4. GitHub sign-in

- The game uses GitHub's **OAuth device flow**: it shows a short code and
  opens `https://github.com/login/device`; the player types the code there.
  The device flow needs only the OAuth App's **client ID** (no secret), so the
  ID can ship inside the game. The app must have "Enable Device Flow" ticked.
- The token is requested with **no scopes**, so it can only read public
  profile information. That matters because the rendezvous host, who could be
  anyone, sees the token.
- The game stores the token in `user://` and reuses it until GitHub rejects it.
- Rendezvous checks a token by calling `GET https://api.github.com/user` and
  uses the returned `login` and `id`. It never stores tokens.
- Optional allow list: `RENDEZVOUS_ALLOW=alice,bob` lets only those logins in.
- For tests and local play, `RENDEZVOUS_DEV_AUTH=1` accepts tokens of the form
  `dev:<login>` without calling GitHub. Never set it on a public rendezvous.

## 5. Messages

JSON text frames, one message per frame, each with a `type`. Rendezvous checks
`protocol` in `hello` against `RENDEZVOUS_PROTOCOL` (currently **1**) and
refuses a mismatch. Bump it whenever a message changes shape. This version is
separate from the game's `PROTOCOL_VERSION`, which the arena checks itself.

Any message may be answered with `{"type":"error","reason":"..."}`. A fatal
error (`refused`) is followed by the server closing the socket.

### Sign in (both roles)

```jsonc
// → rendezvous
{"type":"hello","protocol":1,"role":"player","token":"gho_..."}   // role: "player" | "arena"
// ← rendezvous
{"type":"welcome","login":"octocat","github_id":583231}
{"type":"refused","reason":"rendezvous protocol 2, you have 1: update the game"}
```

Nothing else is accepted before `welcome`. Sign-in must finish within 10 s.

### Arena

```jsonc
// → register once after welcome, then send again whenever anything changes
{"type":"arena","name":"Canyon run","scenario":"hollow-core",
 "players":3,"max_players":12,"game_protocol":4}
// ← once, after the first register
{"type":"registered","arena_id":"a7"}

// ← a player wants in
{"type":"join_request","session":"s12","login":"octocat","github_id":583231}
// → accept: the Godot peer id the player must use (2..), then the offer
{"type":"accept","session":"s12","peer_id":5}
{"type":"signal","session":"s12","data":{"kind":"offer","sdp":"v=0..."}}
// → or reject (full, banned, wrong game version...)
{"type":"reject","session":"s12","reason":"arena is full"}
```

The arena is listed as soon as it registers and unlisted when its socket
closes.

### Player

```jsonc
// ← sent right after welcome, then again whenever the list changes
{"type":"arenas","arenas":[
  {"arena_id":"a7","name":"Canyon run","host":"octocat",
   "scenario":"hollow-core","players":3,"max_players":12,"game_protocol":4}]}

// → ask to join
{"type":"join","arena_id":"a7"}
// ← the arena accepted; create the WebRTC client with this peer id
{"type":"accepted","session":"s12","peer_id":5}
// ← or not
{"type":"rejected","session":"s12","reason":"arena is full"}
```

A player has at most one join in progress at a time.

### Signalling (both roles, after `accepted`)

```jsonc
{"type":"signal","session":"s12","data":{"kind":"offer","sdp":"..."}}
{"type":"signal","session":"s12","data":{"kind":"answer","sdp":"..."}}
{"type":"signal","session":"s12","data":{"kind":"candidate","media":"0","index":0,"name":"candidate:..."}}
```

Rendezvous forwards `signal` messages unchanged to the other side of the
session. The arena makes the offer and the player answers. `media`, `index`
and `name` are the three values Godot's `ice_candidate_created` signal gives
and `add_ice_candidate()` takes.

A session ends when the player closes its socket (normally right after its data
channel opens), when either side disconnects, or after **30 s**, whichever
comes first. On a timeout or disconnect, the remaining side gets
`{"type":"session_ended","session":"s12","reason":"..."}`. The arena gets one
for every session, including after a player that connected fine closes its
socket; it ignores it when that peer's data channel is already open, and
otherwise drops the half-made connection.

## 6. The Godot side

The arena and the player both use Godot's `WebRTCMultiplayerPeer` as a plain
packet pipe (no RPCs), with one `WebRTCPeerConnection` per player. The arena
calls `create_server()`; a player calls `create_client(peer_id)` with the id
from `accepted`. Snapshots and controls go unreliable-ordered, everything else
reliable. Messages are the game protocol from `core/protocol.gd`, as JSON.

Desktop Godot needs the `webrtc-native` GDExtension for this. It is ~130 MB in
full, so it isn't committed: `scripts/fetch-webrtc.sh` downloads the pinned
release into `godot/addons/webrtc/` (Windows x86_64, macOS, Linux x86_64,
about 28 MB). Run it once before opening the project, and before any export.

### `net/` (players and arenas)

All three are polled by their owner every frame and emit signals from inside
`poll()`, so they work without the scene tree (except `GitHubAuth`, which
needs `HTTPRequest`).

```gdscript
# net/rendezvous_client.gd: player side
class_name RendezvousClient extends RefCounted
signal signed_in(login: String)
signal arenas_changed(arenas: Array[Dictionary])   # shapes as in "arenas"
signal joined(transport: WebRtcTransport)          # data channel open; rendezvous closed
signal join_failed(reason: String)                 # rejected, timeout, NAT; still signed in
signal disconnected(reason: String)                # refused, lost, unreachable
func connect_to(url: String, token: String, ice_servers := WebRtcTransport.DEFAULT_ICE_SERVERS) -> void
func join(arena_id: String) -> void
func leave() -> void
func poll() -> void

# net/webrtc_transport.gd: what `joined` hands over; same calls as LocalTransport
class_name WebRtcTransport extends RefCounted
func send(msg: Dictionary) -> void
func poll() -> Array[Dictionary]
func close() -> void
func is_open() -> bool

# net/arena_host.gd: arena side
class_name ArenaHost extends RefCounted
signal registered(arena_id: String)
signal player_connected(peer_id: int, login: String)
signal player_disconnected(peer_id: int)
signal rendezvous_lost(reason: String)             # games carry on, no new joins
var admit: Callable                                # (login) -> "" to let in, or the reason not
func start(url: String, token: String, info: Dictionary, ice_servers := ...) -> void
func update_info(info: Dictionary) -> void         # e.g. player count changed
func poll() -> Array[Dictionary]                   # [{"peer": int, "msg": Dictionary}]
func send_to(peer_id: int, msg: Dictionary) -> void
func kick(peer_id: int) -> void

# net/github_auth.gd: device flow, token kept in user://github.json
class_name GitHubAuth extends Node
signal code_ready(user_code: String, verification_uri: String)
signal signed_in(token: String)
signal failed(reason: String)
func sign_in(client_id := CLIENT_ID) -> void
static func load_token() -> String
static func forget_token() -> void
```

### The arena app (`arena/`)

`arena/arena.tscn` is the arena desktop app: a window with the rendezvous
address, arena name, scenario, GitHub sign-in, status and the player list. It
runs `SimServer` at 120 Hz with 30 snapshots a second, maps each WebRTC peer
to a sim client, and keeps the rendezvous listing's player count current. Its
last settings are saved in `user://arena.json`.

```sh
godot --path godot res://arena/arena.tscn                 # with a window
godot --headless --path godot res://arena/arena.tscn -- \
  --rendezvous wss://... --name "Den" --scenario hollow-core --token <token>
```

An exported arena build uses an export preset with the custom feature `arena`
and `application/run/main_scene.arena="res://arena/arena.tscn"` in
`project.godot`, so it opens straight into the arena.

### Tests

- `tests/net/test_webrtc_transport.gd` (GUT): a real WebRTC connection on one
  machine, signalled directly.
- `scripts/test-multiplayer.sh`: starts a rendezvous with dev sign-in, a
  headless arena and `tests/e2e/join_probe.gd`, which finds the arena, joins
  over WebRTC, flies for two seconds and checks the listing shows one player.
  It then runs `tests/e2e/join_screen_probe.gd`, which does the same through
  the game's own menus (Multiplayer, Find arenas, pick the arena) and checks a
  remote flight starts. CI runs all of these.

### The Join screen (`ui/join_screen.gd`)

Main menu > Multiplayer. It takes the rendezvous address (remembered in
settings), GitHub sign-in (the code is copied to the clipboard and the browser
opens github.com/login/device), and the arena list. Arenas that are full or run
a different game version are greyed out. After `joined`, it says hello over
the new transport and waits for the arena's `welcome`, then hands the session
to `ui/main.gd` (`start_remote`), which starts the flight with it.
`PHOENIX_DEV_TOKEN=dev:<login>` skips GitHub when testing against a rendezvous
with `RENDEZVOUS_DEV_AUTH=1`.

In multiplayer the pause key opens the menu without pausing the world, and if
the arena connection drops, the game returns to the main menu and says so.
