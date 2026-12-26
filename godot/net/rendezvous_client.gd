class_name RendezvousClient
extends RefCounted
## The player's side of rendezvous (RENDEZVOUS.md): sign in, watch the arena
## list, join one, and get back a WebRtcTransport to it. After `joined` the
## rendezvous connection is closed; the game no longer needs it.
##
## Call poll() every frame. Signals are emitted from inside poll().

signal signed_in(login: String)
## Each entry: arena_id, name, host, scenario, players, max_players, game_protocol.
signal arenas_changed(arenas: Array[Dictionary])
## The data channel to the arena is open and rendezvous is closed.
signal joined(transport: WebRtcTransport)
## Join failed; still signed in, so another join can be tried.
signal join_failed(reason: String)
## The rendezvous connection is gone (refused, lost, or never reached).
signal disconnected(reason: String)

enum State { IDLE, CONNECTING, SIGNED_IN, JOINING, JOINED, CLOSED }

var state: State = State.IDLE
var login: String = ""
var arenas: Array[Dictionary] = []

var _link: RendezvousLink = RendezvousLink.new()
var _ice_servers: Array[Dictionary] = WebRtcTransport.DEFAULT_ICE_SERVERS
var _session: String = ""
var _mp: WebRTCMultiplayerPeer
var _conn: WebRTCPeerConnection


## `ice_servers` in the shape WebRTCPeerConnection.initialize() takes; an empty
## list means none (fine on one machine or LAN).
func connect_to(url: String, token: String, ice_servers: Array[Dictionary] = WebRtcTransport.DEFAULT_ICE_SERVERS) -> void:
	_ice_servers = ice_servers
	state = State.CONNECTING
	_link.open(url, "player", token)


func join(arena_id: String) -> void:
	if state != State.SIGNED_IN:
		join_failed.emit("Not ready to join yet.")
		return
	state = State.JOINING
	_session = ""
	_link.send({"type": "join", "arena_id": arena_id})


func leave() -> void:
	_drop_webrtc()
	_link.close()
	state = State.CLOSED


func poll() -> void:
	if state == State.IDLE or state == State.CLOSED or state == State.JOINED:
		return
	for msg in _link.poll():
		_handle(msg)
	if _mp != null:
		_mp.poll()
		if _conn != null and _conn.get_connection_state() == WebRTCPeerConnection.STATE_FAILED:
			_fail_join("Couldn't connect directly to the arena. A firewall or strict NAT may be in the way.")
		elif _mp.get_connection_status() == MultiplayerPeer.CONNECTION_CONNECTED \
				and _mp.has_peer(WebRtcTransport.ARENA_PEER):
			var transport := WebRtcTransport.new(_mp)
			_mp = null
			_conn = null
			_link.close()
			state = State.JOINED
			joined.emit(transport)
			return
	if _link.state == RendezvousLink.State.CLOSED and state != State.JOINED:
		_drop_webrtc()
		state = State.CLOSED
		disconnected.emit(_link.close_reason)


func _handle(msg: Dictionary) -> void:
	match str(msg.get("type", "")):
		"welcome":
			login = str(msg.get("login", ""))
			state = State.SIGNED_IN
			signed_in.emit(login)
		"arenas":
			arenas.clear()
			var list: Variant = msg.get("arenas")
			if list is Array:
				for a: Variant in list:
					if a is Dictionary:
						arenas.append(a)
			arenas_changed.emit(arenas)
		"accepted":
			if state == State.JOINING:
				_session = str(msg.get("session", ""))
				_start_webrtc(int(msg.get("peer_id", 0)))
		"rejected":
			if state == State.JOINING:
				_fail_join(str(msg.get("reason", "The arena said no.")))
		"signal":
			if state == State.JOINING and str(msg.get("session")) == _session and _conn != null:
				_apply_signal(msg.get("data"))
		"session_ended":
			if state == State.JOINING and str(msg.get("session")) == _session:
				_fail_join(str(msg.get("reason", "The join timed out.")))
		"error":
			if state == State.JOINING and _session == "":
				_fail_join(str(msg.get("reason", "Rendezvous refused the join.")))
			else:
				push_warning("rendezvous: %s" % msg.get("reason", ""))


func _start_webrtc(peer_id: int) -> void:
	_mp = WebRTCMultiplayerPeer.new()
	var err := _mp.create_client(peer_id)
	_conn = WebRTCPeerConnection.new()
	if err == OK:
		err = _conn.initialize({"iceServers": _ice_servers})
	if err != OK:
		_fail_join("WebRTC isn't available in this build (error %d)." % err)
		return
	var conn := _conn
	_conn.session_description_created.connect(func(kind: String, sdp: String) -> void:
		conn.set_local_description(kind, sdp)
		_link.send({"type": "signal", "session": _session, "data": {"kind": kind, "sdp": sdp}}))
	_conn.ice_candidate_created.connect(func(media: String, index: int, name: String) -> void:
		_link.send({"type": "signal", "session": _session,
			"data": {"kind": "candidate", "media": media, "index": index, "name": name}}))
	_mp.add_peer(_conn, WebRtcTransport.ARENA_PEER)


func _apply_signal(data: Variant) -> void:
	if not data is Dictionary:
		return
	var d: Dictionary = data
	var kind := str(d.get("kind", ""))
	if kind == "offer" or kind == "answer":
		_conn.set_remote_description(kind, str(d.get("sdp", "")))
	elif kind == "candidate":
		_conn.add_ice_candidate(str(d.get("media", "")), int(d.get("index", 0)), str(d.get("name", "")))


func _fail_join(reason: String) -> void:
	_drop_webrtc()
	_session = ""
	if state == State.JOINING:
		state = State.SIGNED_IN
	join_failed.emit(reason)


func _drop_webrtc() -> void:
	if _mp != null:
		_mp.close()
	_mp = null
	_conn = null
