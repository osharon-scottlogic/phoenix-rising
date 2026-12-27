class_name Protocol
extends RefCounted
## Every message that crosses the client/server boundary.
##
## Messages are plain Dictionaries with a "type" key, sent as JSON text. Each
## message has a builder here so the shape is written down once. The data
## types they carry (Controls, ScenarioDef, ShipSnapshot) have their own
## scripts in core/.
##
## Rules: pure. No nodes, no I/O. Bump PROTOCOL_VERSION whenever a message
## changes shape.

## Checked on connect. The Bevy version ended at 3. 5: crosshair controls,
## two engines, ship types.
const PROTOCOL_VERSION: int = 5

# Client -> server
const HELLO := "hello"
const CONTROLS := "controls"
const RESTART := "restart"
const LEAVE := "leave"

# Server -> client
const WELCOME := "welcome"
const REFUSED := "refused"
const SNAPSHOT := "snapshot"
const EVENT := "event"

# Events
const IMPACT := "impact"
const TARGET_REACHED := "target_reached"
const DESTROYED := "destroyed"


## `ship` is the ship type the player picked (data/ships/<ship>.json); the
## server falls back to the scenario's first ship if it isn't allowed.
static func hello(name: String, protocol: int = PROTOCOL_VERSION, ship: String = "") -> Dictionary:
	return {"type": HELLO, "protocol": protocol, "name": name, "ship": ship}


static func controls(tick: int, ship: int, seat: int, c: Controls) -> Dictionary:
	return {"type": CONTROLS, "tick": tick, "ship": ship, "seat": seat, "controls": c.to_dict()}


static func restart() -> Dictionary:
	return {"type": RESTART}


static func leave() -> Dictionary:
	return {"type": LEAVE}


## `ship_def` is the flown ship type's data file, as parsed JSON, so the
## client shows the server's numbers.
static func welcome(player: int, ship: int, seat: int, seat_kind: String, scenario: Dictionary,
		target: Vector3, tick_hz: int, ship_type: String = "", ship_def: Dictionary = {}) -> Dictionary:
	return {
		"type": WELCOME,
		"protocol": PROTOCOL_VERSION,
		"player": player,
		"ship": ship,
		"seat": seat,
		"seat_kind": seat_kind,
		"scenario": scenario,
		"target": vec_to_array(target),
		"tick_hz": tick_hz,
		"ship_type": ship_type,
		"ship_def": ship_def,
	}


static func refused(reason: String) -> Dictionary:
	return {"type": REFUSED, "reason": reason}


static func snapshot(tick: int, ships: Array[ShipSnapshot]) -> Dictionary:
	var list: Array = []
	for s: ShipSnapshot in ships:
		list.append(s.to_dict())
	return {"type": SNAPSHOT, "tick": tick, "ships": list}


## `from` is a world-space unit vector from the ship towards what hit it.
static func impact(ship: int, damage: float, water: bool, from: Vector3) -> Dictionary:
	return {"type": EVENT, "event": IMPACT, "ship": ship, "damage": damage, "water": water,
		"from": vec_to_array(from)}


static func target_reached(ship: int, seconds: float) -> Dictionary:
	return {"type": EVENT, "event": TARGET_REACHED, "ship": ship, "seconds": seconds}


static func destroyed(ship: int) -> Dictionary:
	return {"type": EVENT, "event": DESTROYED, "ship": ship}


static func encode(msg: Dictionary) -> String:
	return JSON.stringify(msg, "", false, true)


## Returns an empty Dictionary when the text is not a message.
static func decode(text: String) -> Dictionary:
	var parsed: Variant = JSON.parse_string(text)
	if parsed is Dictionary and (parsed as Dictionary).has("type"):
		return parsed
	return {}


static func vec_to_array(v: Vector3) -> Array:
	return [v.x, v.y, v.z]


static func array_to_vec(a: Variant) -> Vector3:
	if a is Array and (a as Array).size() == 3:
		var arr: Array = a
		return Vector3(float(arr[0]), float(arr[1]), float(arr[2]))
	return Vector3.ZERO


static func quat_to_array(q: Quaternion) -> Array:
	return [q.x, q.y, q.z, q.w]


static func array_to_quat(a: Variant) -> Quaternion:
	if a is Array and (a as Array).size() == 4:
		var arr: Array = a
		return Quaternion(float(arr[0]), float(arr[1]), float(arr[2]), float(arr[3]))
	return Quaternion.IDENTITY
