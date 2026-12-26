class_name FlightModel
extends RefCounted
## The flight model, as one pure function: step(). The only place ship physics
## lives (GAME_MECHANICS.md sections 4 to 6).
##
## The simulation calls step() once per fixed tick (120 Hz) for every ship.
## Apart from gravity and drift, a ship only ever moves along its nose: there
## is no sideways slide.

## Standard gravity at map gravity 1.0, m/s².
const G: float = 9.81


## Everything about the world a step needs, apart from the ship itself.
class Env:
	extends RefCounted
	var map: MapDef
	var ground: Ground
	var tuning: Tuning

	func _init(p_map: MapDef, p_ground: Ground, p_tuning: Tuning) -> void:
		map = p_map
		ground = p_ground
		tuning = p_tuning


class Impact:
	extends RefCounted
	var damage: float
	var speed: float
	var water: bool
	## World-space unit vector from the ship towards what it hit.
	var from: Vector3

	func _init(p_damage: float, p_speed: float, p_water: bool, p_from: Vector3) -> void:
		damage = p_damage
		speed = p_speed
		water = p_water
		from = p_from


## What happened during a step, for events and effects.
class Report:
	extends RefCounted
	var state: ShipState
	var impacts: Array[Impact] = []
	var destroyed_now: bool = false
	## World-space engine acceleration this step, m/s². Zero when coasting,
	## drifting or out of fuel.
	var thrust: Vector3 = Vector3.ZERO


## Advance one ship by `dt` seconds. Returns a Report whose `state` is the new
## state; the input state is not changed.
static func step(state: ShipState, controls: Controls, env: Env, dt: float) -> Report:
	var t := env.tuning
	var map := env.map
	var s := state.copy()
	var report := Report.new()
	report.state = s
	if s.destroyed:
		return report
	var c := controls.sanitised()

	# 1. Drift: both pedals held keeps the trajectory while the nose turns.
	var both := c.gas and c.brake
	s.drift_cooldown = maxf(s.drift_cooldown - dt, 0.0)
	if s.drift_active:
		if not both:
			s.drift_active = false
			s.drift_cooldown = t.drift_cooldown
			s.drift_blend = t.drift_blend
	elif both and s.drift_cooldown <= 0.0:
		s.free += s.forward() * s.speed
		s.speed = 0.0
		s.drift_active = true
		s.drift_blend = 0.0

	# 2. Rotate. No yaw: turning is bank and pull.
	var pitch_rate := c.pitch * t.pitch_rate
	var roll_rate := c.roll * t.roll_rate
	var speed_ratio := s.velocity().length() / t.max_speed
	if speed_ratio > t.jitter_start:
		var k := minf((speed_ratio - t.jitter_start) / (1.0 - t.jitter_start), 1.0)
		pitch_rate += _next_signed(s) * k * t.jitter_rate
		roll_rate += _next_signed(s) * k * t.jitter_rate
	s.orientation = (s.orientation
		* Quaternion(Vector3.RIGHT, pitch_rate * dt)
		* Quaternion(Vector3.BACK, -roll_rate * dt)).normalized()
	var fwd := s.forward()

	# 3. After a drift, hand the free motion back to the nose over a short
	#    time, keeping the speed.
	if not s.drift_active and s.drift_blend > 0.0:
		var k := minf(dt / s.drift_blend, 1.0)
		var moved := s.free * k
		s.free -= moved
		var sign := 1.0 if moved.dot(fwd) >= 0.0 else -1.0
		s.speed += sign * moved.length()
		s.drift_blend = maxf(s.drift_blend - dt, 0.0)

	# 4. No sideways slide: outside a drift, free motion is vertical only.
	if not s.sideways_allowed():
		s.free.x = 0.0
		s.free.z = 0.0

	# 5. Gravity, scaled by the map.
	s.free.y -= G * map.gravity * dt

	# 6. Thrust. Gas and brake burn fuel; coasting and drifting do not.
	#    Thrust pointed against the free motion also cancels it.
	if not both and s.fuel > 0.0 and (c.gas or c.brake):
		var dir := fwd if c.gas else -fwd
		var accel := t.thrust if c.gas else t.brake
		report.thrust = dir * accel
		if c.gas:
			s.speed += t.thrust * dt
		else:
			s.speed = maxf(s.speed - t.brake * dt, minf(-t.max_reverse, s.speed))
		var free_len := s.free.length()
		if free_len > 1e-9:
			var against := -dir.dot(s.free / free_len)
			if against > 0.0:
				var cancel := minf(accel * against * dt, free_len)
				s.free *= 1.0 - cancel / free_len
		s.fuel = maxf(s.fuel - t.fuel_burn * dt, 0.0)

	# 7. Speed limits: top forward and reverse speed along the nose, and a
	#    terminal speed overall.
	s.speed = clampf(s.speed, -t.max_reverse, t.max_speed)
	var total_len := s.velocity().length()
	if total_len > t.max_speed:
		# Scale both parts so a vertical fall stays vertical.
		var k := t.max_speed / total_len
		s.speed *= k
		s.free *= k

	# 8. Water: drag and acid below the surface.
	var was_underwater := s.underwater
	if map.has_water and s.underwater:
		var drag := exp(-t.water_drag * dt)
		s.speed *= drag
		s.free *= drag
		s.health -= map.water_acidity * t.acid_damage_per_second * dt

	# 9. Move.
	s.position += s.velocity() * dt

	# 10. Water entry: the impact rule with a much smaller multiplier.
	if map.has_water:
		s.underwater = s.position.y < map.water_height
		var vy := s.velocity().y
		if s.underwater and not was_underwater and vy < 0.0:
			var damage := impact_damage(-vy, t) * t.water_impact_multiplier
			s.health -= damage
			report.impacts.append(Impact.new(damage, -vy, true, Vector3.DOWN))
	else:
		s.underwater = false

	# 11. Collisions with the ground, the maze rock, the side walls and the
	#     ceiling.
	var r := t.hull_radius
	var ground_h := env.ground.height(s.position.x, s.position.z)
	if s.position.y - r < ground_h:
		s.position.y = ground_h + r
		var n := env.ground.normal(s.position.x, s.position.z)
		var hit := _collide(s.velocity(), s, n, t, report)
		var v: Vector3 = hit[0]
		var tangential := v - n * v.dot(n)
		v -= tangential * (1.0 - exp(-t.ground_friction * dt))
		_apply_contact(s, v, hit[1])
	if map.maze != null:
		# A few passes settle the ship into a corner, one surface at a time.
		for _pass in 4:
			var contact := map.maze.sphere_contact(s.position, r)
			if contact.is_empty():
				break
			var n: Vector3 = contact[0]
			s.position += n * float(contact[1])
			var hit := _collide(s.velocity(), s, n, t, report)
			_apply_contact(s, hit[0], hit[1])
	var half_x := map.size.x / 2.0
	var half_z := map.size.z / 2.0
	var walls: Array = [
		[s.position.x + r - half_x, Vector3.LEFT],
		[-half_x - (s.position.x - r), Vector3.RIGHT],
		[s.position.z + r - half_z, Vector3.FORWARD],
		[-half_z - (s.position.z - r), Vector3.BACK],
		[s.position.y + r - map.size.y, Vector3.DOWN],
	]
	for wall: Array in walls:
		var penetration: float = wall[0]
		if penetration > 0.0:
			var n: Vector3 = wall[1]
			s.position += n * penetration
			var hit := _collide(s.velocity(), s, n, t, report)
			_apply_contact(s, hit[0], hit[1])

	if s.health <= 0.0:
		s.health = 0.0
		s.destroyed = true
		s.speed = 0.0
		s.free = Vector3.ZERO
		report.destroyed_now = true
	return report


## Health lost for hitting a surface at `into` m/s along its normal.
static func impact_damage(into: float, t: Tuning) -> float:
	return maxf(into - t.safe_impact_speed, 0.0) * t.impact_damage_per_mps


## Bounce off a surface with normal `n`: damage from the speed into it, and
## what survives is reflected. Returns [new velocity, bounced]; a contact that
## is slow enough settles onto the surface instead of bouncing.
static func _collide(v: Vector3, s: ShipState, n: Vector3, t: Tuning, report: Report) -> Array:
	var vn := v.dot(n)
	if vn >= 0.0:
		return [v, false]
	var into := -vn
	if into < t.rest_speed:
		return [v - n * vn, false]
	var damage := impact_damage(into, t)
	s.health -= damage
	report.impacts.append(Impact.new(damage, into, false, -n))
	return [v - n * ((1.0 + t.restitution) * vn), true]


## Hand the velocity after a contact back to the ship. Outside a drift a
## bounce becomes forward or reverse speed along the nose plus an up or down
## kick, so the pilot keeps control. During a drift a bounce throws the ship
## along its new trajectory.
static func _apply_contact(s: ShipState, v: Vector3, bounced: bool) -> void:
	if not s.sideways_allowed():
		s.set_velocity_on_nose(v)
	elif bounced:
		s.speed = 0.0
		s.free = v
	else:
		s.set_velocity(v)


## Xorshift64 on the state's seed, mapped to -1..1.
static func _next_signed(s: ShipState) -> float:
	var x := s.rng
	x ^= x << 13
	x ^= (x >> 7) & 0x01FFFFFFFFFFFFFF
	x ^= x << 17
	s.rng = x
	var top := (x >> 11) & 0x001FFFFFFFFFFFFF
	return float(top) / 9007199254740992.0 * 2.0 - 1.0
