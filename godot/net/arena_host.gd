class_name ArenaHost
extends RefCounted
## The arena's side of rendezvous and WebRTC (RENDEZVOUS.md). Registers with
## rendezvous, answers join requests, and carries protocol messages to and
## from every connected player. Knows no game rules: whoever owns it decides
## who gets in (`admit`) and what the messages mean.
##
## Call poll() every frame. Signals are emitted from inside poll().
## Players stay connected if rendezvous goes away; call start() again (with
## the same or a new address) to be listed again.

signal registered(arena_id: String)
signal player_connected(peer_id: int, login: String)
signal player_disconnected(peer_id: int)
## Rendezvous refused us or went away. Games carry on; nobody new can join.
signal rendezvous_lost(reason: String)

## Called with the joining player's GitHub login. Return "" to let them in, or
## the reason they can't join.
var admit: Callable = func(_login: String) -> String: return ""

var arena_id: String = ""
var rendezvous_login: String = ""

var _link: RendezvousLink = RendezvousLink.new()
var _info: Dictionary = {}
var _ice_servers: Array[Dictionary] = WebRtcTransport.DEFAULT_ICE_SERVERS
var _mp: WebRTCMultiplayerPeer = WebRTCMultiplayerPeer.new()
var _next_peer: int = 2
## Joins still being set up: session id -> {peer: int, login: String}.
var _pending: Dictionary[String, Dictionary] = {}
## Connected players: peer id -> GitHub login.
var _logins: Dictionary[int, String] = {}
var _lost_reported: bool = false


func _init() -> void:
	_mp.create_server()
	_mp.peer_connected.connect(_on_peer_connected)
	_mp.peer_disconnected.connect(_on_peer_disconnected)


## `info`: name, scenario, players, max_players, game_protocol (RENDEZVOUS.md
## section 5). `ice_servers` as for RendezvousClient.connect_to().
func start(url: String, token: String, info: Dictionary, ice_servers: Array[Dictionary] = WebRtcTransport.DEFAULT_ICE_SERVERS) -> void:
	_ice_servers = ice_servers
	_info = info
	arena_id = ""
	_lost_reported = false
	_drop_pending()
	_link.close()
	_link = RendezvousLink.new()
	_link.open(url, "arena", token)


## Send whenever something in `info` changes, such as the player count.
func update_info(info: Dictionary) -> void:
	_info = info
	if rendezvous_login != "" and _link.state == RendezvousLink.State.OPEN:
		_send_info()


func is_listed() -> bool:
	return arena_id != "" and _link.state == RendezvousLink.State.OPEN


func send_to(peer_id: int, msg: Dictionary) -> void:
	if _logins.has(peer_id):
		WebRtcTransport.put(_mp, peer_id, msg)


func kick(peer_id: int) -> void:
	if _mp.has_peer(peer_id):
		_mp.disconnect_peer(peer_id)


func login_of(peer_id: int) -> String:
	return _logins.get(peer_id, "")


## Protocol messages from players since the last poll, as {"peer": int, "msg": Dictionary}.
func poll() -> Array[Dictionary]:
	for msg in _link.poll():
		_handle(msg)
	if _link.state == RendezvousLink.State.CLOSED and not _lost_reported \
			and (_link.close_reason != "" or arena_id != ""):
		_lost_reported = true
		arena_id = ""
		rendezvous_login = ""
		_drop_pending()
		rendezvous_lost.emit(_link.close_reason)
	_mp.poll()
	var out: Array[Dictionary] = []
	for entry in WebRtcTransport.take(_mp):
		if _logins.has(int(entry["peer"])):
			out.append(entry)
	return out


func stop() -> void:
	_link.close()
	_drop_pending()
	_mp.close()
	_logins.clear()


func _handle(msg: Dictionary) -> void:
	match str(msg.get("type", "")):
		"welcome":
			rendezvous_login = str(msg.get("login", ""))
			_send_info()
		"registered":
			arena_id = str(msg.get("arena_id", ""))
			registered.emit(arena_id)
		"join_request":
			_join_request(str(msg.get("session", "")), str(msg.get("login", "")))
		"signal":
			var p: Variant = _pending.get(str(msg.get("session", "")))
			if p is Dictionary:
				_apply_signal((p as Dictionary)["conn"], msg.get("data"))
		"session_ended":
			var session := str(msg.get("session", ""))
			var p: Variant = _pending.get(session)
			# A player that connected fine also ends its session; keep that one.
			if p is Dictionary and not _logins.has(int((p as Dictionary)["peer"])):
				_mp.remove_peer(int((p as Dictionary)["peer"]))
			_pending.erase(session)
		"error":
			push_warning("rendezvous: %s" % msg.get("reason", ""))


func _send_info() -> void:
	var msg := _info.duplicate()
	msg["type"] = "arena"
	_link.send(msg)


func _join_request(session: String, login: String) -> void:
	var reason: String = admit.call(login)
	if reason != "":
		_link.send({"type": "reject", "session": session, "reason": reason})
		return
	var peer_id := _next_peer
	_next_peer += 1
	var conn := WebRTCPeerConnection.new()
	if conn.initialize({"iceServers": _ice_servers}) != OK:
		_link.send({"type": "reject", "session": session, "reason": "The arena can't use WebRTC."})
		return
	conn.session_description_created.connect(func(kind: String, sdp: String) -> void:
		conn.set_local_description(kind, sdp)
		_link.send({"type": "signal", "session": session, "data": {"kind": kind, "sdp": sdp}}))
	conn.ice_candidate_created.connect(func(media: String, index: int, name: String) -> void:
		_link.send({"type": "signal", "session": session,
			"data": {"kind": "candidate", "media": media, "index": index, "name": name}}))
	_pending[session] = {"peer": peer_id, "login": login, "conn": conn}
	_mp.add_peer(conn, peer_id)
	_link.send({"type": "accept", "session": session, "peer_id": peer_id})
	conn.create_offer()


func _apply_signal(conn: WebRTCPeerConnection, data: Variant) -> void:
	if not data is Dictionary:
		return
	var d: Dictionary = data
	var kind := str(d.get("kind", ""))
	if kind == "offer" or kind == "answer":
		conn.set_remote_description(kind, str(d.get("sdp", "")))
	elif kind == "candidate":
		conn.add_ice_candidate(str(d.get("media", "")), int(d.get("index", 0)), str(d.get("name", "")))


func _on_peer_connected(peer_id: int) -> void:
	for session: String in _pending:
		var p := _pending[session]
		if int(p["peer"]) == peer_id:
			_logins[peer_id] = str(p["login"])
			player_connected.emit(peer_id, _logins[peer_id])
			return


func _on_peer_disconnected(peer_id: int) -> void:
	if _logins.erase(peer_id):
		player_disconnected.emit(peer_id)


## Joins that never finished: drop their half-made connections.
func _drop_pending() -> void:
	for session: String in _pending:
		var peer_id := int(_pending[session]["peer"])
		if not _logins.has(peer_id) and _mp.has_peer(peer_id):
			_mp.remove_peer(peer_id)
	_pending.clear()
