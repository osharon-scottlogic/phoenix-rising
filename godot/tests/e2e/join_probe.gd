extends SceneTree
## End-to-end multiplayer probe, run by scripts/test-multiplayer.sh:
##   godot --headless --path godot -s res://tests/e2e/join_probe.gd -- --rendezvous <url>
## Signs in to rendezvous, waits for an arena, joins it over WebRTC, says
## hello, flies for a few seconds, then checks the arena list shows a player.
## Exits 0 on success, 1 with a reason on failure. Not a GUT test: it needs a
## running rendezvous and arena.

const TIMEOUT_MS: int = 30000

var _url: String = ""
var _client: RendezvousClient = RendezvousClient.new()
var _watcher: RendezvousClient
var _transport: WebRtcTransport
var _ship: int = 0
var _snapshots: int = 0
var _tick: int = 0
var _start_ms: int = 0
var _phase: String = "find arena"


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	var i := args.find("--rendezvous")
	if i < 0 or i + 1 >= args.size():
		_finish(false, "usage: -- --rendezvous <url>")
		return
	_url = args[i + 1]
	_start_ms = Time.get_ticks_msec()
	_client.arenas_changed.connect(_on_arenas)
	_client.joined.connect(func(t: WebRtcTransport) -> void:
		_transport = t
		_phase = "hello"
		print("probe: WebRTC connected, rendezvous closed")
		_transport.send(Protocol.hello("probe")))
	_client.join_failed.connect(func(r: String) -> void: _finish(false, "join failed: " + r))
	_client.disconnected.connect(func(r: String) -> void:
		if _transport == null:
			_finish(false, "rendezvous: " + r))
	# Everything is on this machine, so no STUN server is needed.
	_client.connect_to(_url, "dev:probe", [])


func _on_arenas(arenas: Array[Dictionary]) -> void:
	if _phase == "find arena" and not arenas.is_empty():
		_phase = "join"
		print("probe: joining arena %s (%s)" % [arenas[0]["arena_id"], arenas[0]["name"]])
		_client.join(str(arenas[0]["arena_id"]))


func _process(_delta: float) -> bool:
	if Time.get_ticks_msec() - _start_ms > TIMEOUT_MS:
		_finish(false, "timed out in phase: " + _phase)
		return true
	_client.poll()
	if _watcher != null:
		_watcher.poll()
	if _transport != null:
		for msg in _transport.poll():
			match str(msg.get("type")):
				Protocol.WELCOME:
					_ship = int(msg["ship"])
					_phase = "fly"
					print("probe: welcome, ship %d" % _ship)
				Protocol.REFUSED:
					_finish(false, "refused: %s" % msg.get("reason"))
				Protocol.SNAPSHOT:
					_snapshots += 1
		if _ship != 0:
			_tick += 1
			_transport.send(Protocol.controls(_tick, _ship, 0, Controls.neutral()))
		if _snapshots >= 60 and _watcher == null:
			_phase = "check list"
			_watcher = RendezvousClient.new()
			_watcher.arenas_changed.connect(func(arenas: Array[Dictionary]) -> void:
				if not arenas.is_empty() and int(arenas[0]["players"]) == 1:
					_transport.close()
					_finish(true, "joined, flew with %d snapshots, list shows 1 player" % _snapshots))
			_watcher.connect_to(_url, "dev:watcher")
	return false


func _finish(ok: bool, why: String) -> void:
	print("probe: %s: %s" % ["PASS" if ok else "FAIL", why])
	quit(0 if ok else 1)
