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
{"type":"arena","name":"Oded's den","scenario":"hollow-core",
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
  {"arena_id":"a7","name":"Oded's den","host":"osharon-scottlogic",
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

The arena and the player both use Godot's `WebRTCMultiplayerPeer` with one
`WebRTCPeerConnection` per player (on desktop through the bundled
`webrtc-native` GDExtension). The arena calls `create_server()`; a player calls
`create_client(peer_id)` with the id from `accepted`.

`net/` exposes these to the rest of the game:

```gdscript
# net/rendezvous_client.gd: player side
class_name RendezvousClient extends Node
signal signed_in(login: String)
signal arenas_changed(arenas: Array[Dictionary])   # shapes as in "arenas"
signal joined(peer: WebRTCMultiplayerPeer)         # data channel open; rendezvous closed
signal failed(reason: String)                       # refused, rejected, timeout, NAT
func connect_to(url: String, token: String) -> void
func join(arena_id: String) -> void
func leave() -> void

# net/arena_host.gd: arena side
class_name ArenaHost extends Node
signal registered(arena_id: String)
signal player_connected(peer_id: int, login: String)
signal player_disconnected(peer_id: int)
signal rendezvous_lost(reason: String)              # games carry on, no new joins
var peer: WebRTCMultiplayerPeer                     # hand to the transport once
func start(url: String, token: String, info: Dictionary) -> void
func update_info(info: Dictionary) -> void          # e.g. player count changed

# net/github_auth.gd: device flow
class_name GitHubAuth extends Node
signal code_ready(user_code: String, verification_uri: String)
signal signed_in(token: String)
signal failed(reason: String)
func sign_in(client_id: String) -> void
```

`ArenaHost` decides who gets in (full, game version) and tells rendezvous to
`accept` or `reject`. It knows each player's GitHub login from
`join_request`, so the arena can store per-player data later.
