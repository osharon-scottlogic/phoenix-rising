class_name RendezvousLink
extends RefCounted
## A WebSocket to a rendezvous server carrying JSON messages (RENDEZVOUS.md
## section 5). Used by RendezvousClient (players) and ArenaHost (arenas).
## Call poll() every frame.

## Must match rendezvous/src/protocol.ts.
const RENDEZVOUS_PROTOCOL: int = 1

enum State { IDLE, CONNECTING, OPEN, CLOSED }

var state: State = State.IDLE
## Why the link closed, for showing to the person.
var close_reason: String = ""

var _ws: WebSocketPeer = WebSocketPeer.new()
var _role: String = ""
var _token: String = ""


## Connects and signs in as `role` ("player" or "arena") once the socket opens.
func open(url: String, role: String, token: String) -> Error:
	_role = role
	_token = token
	close_reason = ""
	_ws = WebSocketPeer.new()
	var err := _ws.connect_to_url(url)
	state = State.CONNECTING if err == OK else State.CLOSED
	if err != OK:
		close_reason = "Can't reach %s (error %d). Check the address." % [url, err]
	return err


func send(msg: Dictionary) -> void:
	if state == State.OPEN:
		_ws.send_text(JSON.stringify(msg))


## Messages received since the last poll, oldest first.
func poll() -> Array[Dictionary]:
	var out: Array[Dictionary] = []
	if state == State.IDLE or state == State.CLOSED:
		return out
	_ws.poll()
	var ws_state := _ws.get_ready_state()
	if ws_state == WebSocketPeer.STATE_OPEN and state == State.CONNECTING:
		state = State.OPEN
		send({"type": "hello", "protocol": RENDEZVOUS_PROTOCOL, "role": _role, "token": _token})
	while _ws.get_available_packet_count() > 0:
		var parsed: Variant = JSON.parse_string(_ws.get_packet().get_string_from_utf8())
		if parsed is Dictionary:
			var msg: Dictionary = parsed
			if msg.get("type") == "refused":
				close_reason = str(msg.get("reason", "refused"))
			out.append(msg)
	if ws_state == WebSocketPeer.STATE_CLOSED:
		if close_reason == "":
			var was_open := state == State.OPEN
			close_reason = "Lost the connection to rendezvous." if was_open \
				else "Can't reach rendezvous. Check the address, and that it is still running."
		state = State.CLOSED
	return out


func close() -> void:
	if state == State.CONNECTING or state == State.OPEN:
		_ws.close()
	state = State.CLOSED
