class_name Session
extends RefCounted
## The client's view of a game: a transport to a server, and what the server
## has reported. Single-player runs a SimServer in-process behind
## LocalTransport; multiplayer swaps in a network transport. There is no
## other single-player path (CLAUDE.md).

signal welcomed
signal refused(reason: String)
## For the local ship only. `from` points from the ship towards the hit.
signal impact(damage: float, water: bool, from: Vector3)
signal target_reached(seconds: float)
signal destroyed

## Any object with send(Dictionary), poll() -> Array[Dictionary] and close().
var transport: Object
## Only for single-player: the in-process server this session ticks.
var local_server: SimServer
var scenario: ScenarioDef
var target: Vector3 = Vector3.ZERO
var ship_id: int = 0
var seat: int = 0
## The ship type the player asks for when joining.
var ship_choice: String = ""
## The ship type the server gave us, with the server's numbers.
var ship_def: ShipDef = ShipDef.baseline()
## Latest snapshot of every ship, by id.
var ships: Dictionary[int, ShipSnapshot] = {}
var finished: bool = false
var input_tick: int = 0


static func local(id: String) -> Session:
	var scenario_def := ScenarioLibrary.load_scenario(id)
	if scenario_def == null:
		return null
	var s := Session.new()
	s.scenario = scenario_def
	var server := SimServer.new(scenario_def, 1, ScenarioLibrary.ships())
	var c := server.connect_client()
	s.local_server = server
	s.transport = LocalTransport.new(
		func(m: Dictionary) -> void: server.handle(c, m),
		func() -> Array[Dictionary]: return server.take_outbox(c))
	return s


## A session over a network transport that is already connected.
static func remote(p_transport: Object) -> Session:
	var s := Session.new()
	s.transport = p_transport
	return s


func join(display_name: String) -> void:
	_send(Protocol.hello(display_name, Protocol.PROTOCOL_VERSION, ship_choice))
	receive()


func restart() -> void:
	finished = false
	_send(Protocol.restart())


func me() -> ShipSnapshot:
	return ships.get(ship_id)


## One fixed tick: send controls, run the local server if any, take replies.
func tick(controls: Controls) -> void:
	if ship_id != 0:
		input_tick += 1
		_send(Protocol.controls(input_tick, ship_id, seat, controls))
	if local_server != null:
		local_server.tick()
	receive()


func receive() -> void:
	var msgs: Array[Dictionary] = transport.call("poll")
	for msg in msgs:
		_apply(msg)


func close() -> void:
	transport.call("close")


func _send(msg: Dictionary) -> void:
	transport.call("send", msg)


func _apply(msg: Dictionary) -> void:
	match str(msg.get("type", "")):
		Protocol.WELCOME:
			ship_id = int(msg.get("ship", 0))
			seat = int(msg.get("seat", 0))
			var sd: Variant = msg.get("scenario")
			if sd is Dictionary:
				var parsed := ScenarioDef.from_dict(sd)
				if parsed != null:
					scenario = parsed
			target = Protocol.array_to_vec(msg.get("target"))
			var def_dict: Variant = msg.get("ship_def")
			if def_dict is Dictionary:
				var def := ShipDef.from_dict(str(msg.get("ship_type", "")), def_dict)
				if def != null:
					ship_def = def
			welcomed.emit()
		Protocol.REFUSED:
			refused.emit(str(msg.get("reason", "Refused by the server.")))
		Protocol.SNAPSHOT:
			var seen: Dictionary[int, ShipSnapshot] = {}
			var list: Variant = msg.get("ships", [])
			if list is Array:
				for sd: Variant in list:
					if sd is Dictionary:
						var snap := ShipSnapshot.from_dict(sd)
						seen[snap.id] = snap
			ships = seen
		Protocol.EVENT:
			if int(msg.get("ship", 0)) != ship_id:
				return
			match str(msg.get("event", "")):
				Protocol.IMPACT:
					impact.emit(float(msg.get("damage", 0.0)), msg.get("water") == true,
						Protocol.array_to_vec(msg.get("from")))
				Protocol.TARGET_REACHED:
					if not finished:
						finished = true
						target_reached.emit(float(msg.get("seconds", 0.0)))
				Protocol.DESTROYED:
					if not finished:
						finished = true
						destroyed.emit()
