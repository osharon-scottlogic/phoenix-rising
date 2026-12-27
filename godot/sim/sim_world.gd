class_name SimWorld
extends RefCounted
## The authoritative world: the map, the terrain and every ship, advanced one
## fixed tick at a time. Uses core/ only.

const TICK_HZ: int = 120
const TICK_DT: float = 1.0 / TICK_HZ


class Seat:
	extends RefCounted
	## "pilot" or "gunner".
	var kind: String = "pilot"
	## Player id, or 0 when empty.
	var occupant: int = 0
	var controls: Controls = Controls.new()


class Ship:
	extends RefCounted
	var id: int
	var def: ShipDef
	## The world as this ship's flight model sees it (its own tuning).
	var env: FlightModel.Env
	var state: ShipState
	var seats: Array[Seat] = []
	var spawned_at_tick: int = 0
	var finished: bool = false
	## Engine accelerations on the last tick, for the thrust instrument.
	var lift: Vector3 = Vector3.ZERO
	var push: Vector3 = Vector3.ZERO

	func tuning() -> Tuning:
		return def.tuning

	func snapshot() -> ShipSnapshot:
		var s := ShipSnapshot.new()
		s.id = id
		s.type = def.id
		s.position = state.position
		s.velocity = state.velocity
		s.rotation = state.orientation
		s.aim_yaw = _q(state.aim_yaw)
		s.aim_pitch = _q(state.aim_pitch)
		s.speed_cmd = _q(state.speed_cmd)
		s.engine = state.engine
		s.switching = state.switch_timer > 0.0
		s.fuel = _q(state.fuel / def.tuning.fuel_capacity)
		s.health = _q(state.health)
		s.drifting = state.drift_active
		s.drift_cooldown = _q(state.drift_cooldown)
		s.underwater = state.underwater
		s.destroyed = state.destroyed
		s.lift = lift
		s.push = push
		return s

	## Rounded to a multiple of 2^-12, which JSON carries exactly (few enough
	## digits for the parser to read back exactly), so every
	## client sees the same number as the server.
	static func _q(x: float) -> float:
		return snappedf(x, 1.0 / 4096.0)

	## The controls that fly the ship come from its pilot seat.
	func pilot_controls() -> Controls:
		for seat: Seat in seats:
			if seat.kind == "pilot":
				return seat.controls
		return Controls.neutral()


var scenario: ScenarioDef
var terrain: Terrain
## Ship types by id, as handed in by the caller (data/ships/).
var ship_defs: Dictionary[String, ShipDef] = {}
## Ships by id, in id order.
var ships: Dictionary[int, Ship] = {}
var tick: int = 0
var target: Vector3 = Vector3.ZERO
var _next_ship: int = 1


## `p_ship_defs` are the ship types players may pick from. Without any, every
## ship is the baseline Hornet.
func _init(p_scenario: ScenarioDef, p_ship_defs: Dictionary[String, ShipDef] = {}) -> void:
	scenario = p_scenario
	terrain = Terrain.new(scenario.map.terrain)
	ship_defs = p_ship_defs.duplicate()
	if ship_defs.is_empty():
		var hornet := ShipDef.baseline()
		ship_defs[hornet.id] = hornet
	var y := scenario.goal_y
	if is_nan(y):
		y = terrain.height(scenario.goal_x, scenario.goal_z) + scenario.goal_hover
	target = Vector3(scenario.goal_x, y, scenario.goal_z)


## The ship type to fly for a player's pick: the pick if it exists and the
## scenario allows it, otherwise the scenario's first ship, the Hornet, or
## any ship at all.
func pick_ship(wanted: String) -> ShipDef:
	if ship_defs.has(wanted) and scenario.allows(wanted):
		return ship_defs[wanted]
	for id: String in scenario.ships:
		if ship_defs.has(id):
			return ship_defs[id]
	if ship_defs.has("hornet") and scenario.allows("hornet"):
		return ship_defs["hornet"]
	return ship_defs.values()[0]


## Add a ship of type `ship_type` (see pick_ship) with a single pilot seat
## at the spawn point (spread sideways when several ships spawn).
func spawn_ship(ship_type: String = "") -> int:
	var id := _next_ship
	_next_ship += 1
	var ship := Ship.new()
	ship.id = id
	ship.def = pick_ship(ship_type)
	ship.env = FlightModel.Env.new(scenario.map, terrain, ship.def.tuning)
	ship.state = _spawn_state(id, ship.def.tuning)
	ship.seats.append(Seat.new())
	ship.spawned_at_tick = tick
	ships[id] = ship
	return id


func respawn(id: int) -> void:
	var ship: Ship = ships.get(id)
	if ship == null:
		return
	ship.state = _spawn_state(id, ship.def.tuning)
	ship.spawned_at_tick = tick
	ship.finished = false
	ship.lift = Vector3.ZERO
	ship.push = Vector3.ZERO
	for seat: Seat in ship.seats:
		seat.controls = Controls.neutral()


func remove_ship(id: int) -> void:
	ships.erase(id)


func _spawn_state(id: int, tuning: Tuning) -> ShipState:
	var heading := deg_to_rad(scenario.spawn_heading_deg)
	var above := scenario.spawn.z
	# Spread extra ships along the line perpendicular to the heading.
	var slot := (id - 1) * 25.0
	var side := Quaternion(Vector3.UP, -heading) * Vector3.RIGHT
	var x := scenario.spawn.x + side.x * slot
	var z := scenario.spawn.y + side.z * slot
	var maze := scenario.map.maze
	if maze != null:
		# A ship that would start inside the rock starts at the spawn itself.
		var y0 := maxf(terrain.height(x, z), scenario.map.water_or_floor()) + above
		if not maze.sphere_contact(Vector3(x, y0, z), tuning.hull_radius).is_empty():
			x = scenario.spawn.x
			z = scenario.spawn.y
	# Clear the highest ground nearby, so nobody spawns facing a ridge.
	var ground := terrain.height(x, z)
	for ring in range(1, 5):
		var r := ring * 75.0
		for k in 12:
			var a := k * TAU / 12.0
			ground = maxf(ground, terrain.height(x + r * cos(a), z + r * sin(a)))
	var y := maxf(ground, scenario.map.water_or_floor()) + above
	var state := ShipState.make(Vector3(x, y, z), heading, tuning, 0x5eed ^ id)
	state.launch(scenario.spawn_speed, tuning)
	return state


func set_controls(ship_id: int, seat_index: int, player: int, controls: Controls) -> bool:
	var ship: Ship = ships.get(ship_id)
	if ship == null or seat_index < 0 or seat_index >= ship.seats.size():
		return false
	var seat := ship.seats[seat_index]
	if seat.occupant != player:
		return false
	seat.controls = controls.sanitised()
	return true


## Advance every ship by one fixed tick. Returns event messages.
func step() -> Array[Dictionary]:
	tick += 1
	var events: Array[Dictionary] = []
	for id: int in ships:
		var ship := ships[id]
		var report := FlightModel.step(ship.state, ship.pilot_controls(), ship.env, TICK_DT)
		ship.state = report.state
		ship.lift = report.lift
		ship.push = report.push
		for impact: FlightModel.Impact in report.impacts:
			events.append(Protocol.impact(id, impact.damage, impact.water, impact.from))
		if report.destroyed_now and not ship.finished:
			ship.finished = true
			events.append(Protocol.destroyed(id))
		if not ship.finished and ship.state.position.distance_to(target) <= scenario.goal_radius:
			ship.finished = true
			events.append(Protocol.target_reached(id, (tick - ship.spawned_at_tick) * TICK_DT))
	return events


## What a ship's sonar picks up right now, or null for an unknown ship.
func sonar(id: int) -> Sonar.Scan:
	var ship: Ship = ships.get(id)
	if ship == null:
		return null
	var others: Array[Sonar.Contact] = []
	for other_id: int in ships:
		var other := ships[other_id]
		if other_id != id and not other.state.destroyed:
			others.append(Sonar.Contact.new(Sonar.ContactKind.SHIP, other_id, other.state.position))
	return Sonar.scan(scenario.map, terrain, ship.state.position, Sonar.range_of(ship.tuning()),
		others)


func snapshots() -> Array[ShipSnapshot]:
	var out: Array[ShipSnapshot] = []
	for id: int in ships:
		out.append(ships[id].snapshot())
	return out
