# Phoenix Rising: Rendezvous and arenas

Status: agreed design for the browser version. The rendezvous server and its GitHub sign-in
endpoints are built; the arena, the WebRTC transport and the Host and Join screens are not yet. How players
find an arena and get a direct connection to it. The game side is summarised in
`ARCHITECTURE.md` section 10; this document owns the details.

The rendezvous server, its Codespace setup and tests were brought across from the Godot
version (`godot-version` branch) with the sign-in endpoints of section 4 added.

## 1. The pieces

| Piece | What it is | Lifetime |
|---|---|---|
| **Rendezvous** | Small Node + TypeScript server (`rendezvous/`). Lists arenas and passes WebRTC signalling. | Short-lived, started for an ad-hoc session (usually in a Codespace) |
| **Arena** | A browser tab running the game in host mode (main menu > Host a game). Runs the authoritative `sim::Server`, and its host plays in the same tab. | As long as the tab stays open |
| **Player** | The game in a browser tab (main menu > Join). | One game |

Rendezvous never carries game traffic. It is only a meeting point.

```
  player ──wss──▶ rendezvous ◀──wss── arena        (sign in, list, signalling)
  player ◀════ WebRTC data channel ════▶ arena      (the game)
```

## 2. Rules

- Players and arenas connect to rendezvous over WebSocket (`wss://` in a
  Codespace, `ws://` on localhost) and sign in with GitHub. The game is served
  from HTTPS (GitHub Pages), so browsers only allow `wss://` or `ws://localhost`.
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
  the browser's `RTCPeerConnection`; rendezvous is not involved.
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
  opens `https://github.com/login/device` in a new tab; the player types the
  code there. The device flow needs only the OAuth App's **client ID** (no
  secret). The app must have "Enable Device Flow" ticked.
- GitHub's device-flow endpoints (`github.com/login/device/code` and
  `github.com/login/oauth/access_token`) don't allow calls from a web page
  (no CORS), so **rendezvous makes those two calls for the browser**:
  `POST /auth/device` returns the user code and a device code, and
  `POST /auth/token` with the device code returns the token once the player
  has approved it. Rendezvous holds the client ID (`GITHUB_CLIENT_ID`, or the
  default in `rendezvous/src/main.ts`); it passes the token back and keeps
  nothing. Both endpoints answer on the same port as the WebSocket, with CORS
  open (`Access-Control-Allow-Origin: *`). Without a client ID they answer
  503 `sign_in_not_configured`.
- Sign-in happens on the **landing page**, before the engine loads, so it is
  TypeScript (`web/src/github-auth.ts`), not Rust. The landing page's
  "Sign-in server" field holds the rendezvous address (remembered; default
  `VITE_RENDEZVOUS_URL` at build time, else `ws://localhost:8787`). With no
  rendezvous running, players can still **fly as a guest**.
- **Setting up the OAuth App** (once): GitHub > Settings > Developer settings >
  OAuth Apps > New OAuth App. Any homepage and callback URL will do (the device
  flow doesn't use the callback); tick **Enable Device Flow**; copy the
  **Client ID** into `DEFAULT_CLIENT_ID` in `rendezvous/src/main.ts` (it is not
  a secret). No client secret is needed.
- The token is requested with **no scopes**, so it can only read public
  profile information. That matters because the rendezvous host, who could be
  anyone, sees the token.
- The game stores the token in `localStorage` and reuses it until GitHub
  rejects it.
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
 "players":3,"max_players":12,"game_protocol":3}
// ← once, after the first register
{"type":"registered","arena_id":"a7"}

// ← a player wants in
{"type":"join_request","session":"s12","login":"octocat","github_id":583231}
// → accept: the client id the arena gives this player (2..; the host is 1), then the offer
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
   "scenario":"hollow-core","players":3,"max_players":12,"game_protocol":3}]}

// → ask to join
{"type":"join","arena_id":"a7"}
// ← the arena accepted; this is the player's client id in the arena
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
and `name` carry a browser `RTCIceCandidate`'s `sdpMid`, `sdpMLineIndex` and
`candidate` (the names are kept from the Godot version so the server needs no
change).

A session ends when the player closes its socket (normally right after its data
channel opens), when either side disconnects, or after **30 s**, whichever
comes first. On a timeout or disconnect, the remaining side gets
`{"type":"session_ended","session":"s12","reason":"..."}`. The arena gets one
for every session, including after a player that connected fine closes its
socket; it ignores it when that peer's data channel is already open, and
otherwise drops the half-made connection.

## 6. The browser side

Both the arena and the player use the browser's `RTCPeerConnection`, one per
player, through `web-sys` in `crates/web`. Each connection carries two data
channels, created by the arena with fixed ids (`negotiated: true`):

| Channel | Options | Carries |
|---|---|---|
| `reliable` (id 0) | ordered, reliable | hello, welcome, scenario, hits, kills, everything except the two below |
| `fast` (id 1) | `ordered: true, maxRetransmits: 0` | snapshots (arena to player) and controls (player to arena) |

Messages are the game protocol from `crates/protocol`, encoded the same way as
in single-player. The player sends `hello` with `PROTOCOL_VERSION` once
`reliable` opens; the arena refuses a mismatch with a clear message, as
`ARCHITECTURE.md` section 10 says.

### In `crates/web`

- **`RendezvousClient`** (player): connect to a URL with a token, list arenas,
  join one. Hands over a connected `WebRtcTransport` and closes its
  rendezvous socket.
- **`WebRtcTransport`**: send and receive protocol messages over the two
  channels. `game` uses it exactly like the in-process transport.
- **`ArenaHost`** (arena): register, keep the listing's player count current,
  answer join requests (full, wrong version, allow list), make offers, and map
  each peer connection to a `sim::Server` client. The host's own ship is
  client 1, on the in-process transport.
- (GitHub sign-in is not here: it is TypeScript on the landing page, section 4.)

All of them are polled once per frame, so no per-frame data crosses into
TypeScript. The TS shell only drives the Host and Join screens through
commands and events.

### Host a game (`web/` + `crates/web`)

Main menu > **Host a game**: rendezvous URL (remembered), arena name,
scenario, GitHub sign-in. Starting it begins the flight at once for the host
and lists the arena. A small panel in the pause menu shows the rendezvous
connection and the players in the arena, with a kick button. If rendezvous
goes away the panel says so and the game carries on.

Browsers throttle hidden tabs, so the arena asks its host to keep the tab
visible (`ARCHITECTURE.md` section 13).

### Join (`web/` + `crates/web`)

Main menu > **Join**: rendezvous URL (remembered), the GitHub sign-in from the
landing page (the code is copied to the clipboard and github.com/login/device
opens in a new tab; guests sign in here), and the arena list. Arenas that are full or run a different game version are
greyed out. After the data channels open the flight starts. In multiplayer the
pause key opens the menu without pausing the world, and if the arena
connection drops, the game returns to the main menu and says so.

### Tests

- Rust unit tests for the arena's admission rules and message routing, with a
  fake transport.
- **Playwright multiplayer test** (`web/tests/`): starts a rendezvous with
  `RENDEZVOUS_DEV_AUTH=1`, opens one page that hosts an arena and one that
  joins it over WebRTC with a `dev:` token, flies for two seconds, and checks
  that the arena lists two players. Both pages run in the same Chromium, so
  no STUN is needed.
