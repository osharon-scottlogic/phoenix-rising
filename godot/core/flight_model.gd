class_name FlightModel
extends RefCounted
## The flight model, as one pure function: step(). The only place ship physics
## lives (GAME_MECHANICS.md sections 4 to 6).
##
## The simulation calls step() once per fixed tick (120 Hz) for every ship.
## The pilot steers a crosshair and picks a speed; an autopilot works out the
## thrust that gets the ship there, picks the engine for the speed, and turns
## the hull so that engine pushes the right way. Motion is real momentum.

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
	## World-space engine acceleration this step, m/s²: both engines together.
	## Zero when drifting, changing engines or out of fuel.
	var thrust: Vector3 = Vector3.ZERO
	## The part of `thrust` from engine 1 (lift).
	var lift: Vector3 = Vector3.ZERO
	## The part of `thrust` from engine 2 (forward).
	var push: Vector3 = Vector3.ZERO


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
	var g := Vector3(0.0, -G * map.gravity, 0.0)

	# 1. The crosshair. Right turns the heading clockwise seen from above.
	s.aim_yaw = wrapf(s.aim_yaw - c.yaw * t.aim_rate * dt, -PI, PI)
	s.aim_pitch = clampf(s.aim_pitch + c.pitch * t.aim_rate * dt, -t.aim_pitch_limit,
		t.aim_pitch_limit)
	# Near top speed the crosshair shakes: navigation gets less accurate.
	var speed_ratio := s.velocity.length() / t.max_speed
	if speed_ratio > t.jitter_start:
		var k := minf((speed_ratio - t.jitter_start) / (1.0 - t.jitter_start), 1.0)
		s.aim_yaw += _next_signed(s) * k * t.jitter_rate * dt
		s.aim_pitch = clampf(s.aim_pitch + _next_signed(s) * k * t.jitter_rate * dt,
			-t.aim_pitch_limit, t.aim_pitch_limit)
	var aim := s.aim()

	# 2. Drift: both pedals held cuts the engines and keeps the trajectory.
	var both := c.gas and c.brake
	s.drift_cooldown = maxf(s.drift_cooldown - dt, 0.0)
	if s.drift_active and not both:
		s.drift_active = false
		s.drift_cooldown = t.drift_cooldown
	elif not s.drift_active and both and s.drift_cooldown <= 0.0:
		s.drift_active = true
	var gas := c.gas and not both
	var brake := c.brake and not both

	# 3. The chosen speed. Gas raises it, brake lowers it, neither keeps it.
	#    It never runs far ahead of the real speed.
	var speed := s.velocity.length()
	var along := s.velocity.dot(aim)
	if not s.drift_active:
		var up_rate := t.lift_thrust if s.engine == ShipState.Drive.LIFT else t.forward_thrust
		var down_rate := t.lift_thrust if s.engine == ShipState.Drive.LIFT else t.air_brake
		if gas:
			s.speed_cmd += up_rate * dt
		if brake:
			s.speed_cmd -= down_rate * dt
		var ref := speed if s.speed_cmd >= 0.0 else -speed
		s.speed_cmd = clampf(minf(s.speed_cmd, ref + t.speed_lead), -t.max_reverse, t.max_speed)

	# 4. Engine changes (GAME_MECHANICS.md section 4, Engines).
	match s.engine:
		ShipState.Drive.LIFT:
			if s.speed_cmd > t.lift_top_speed and along >= t.forward_min_speed:
				_change_engine(s, ShipState.Drive.FORWARD, t)
		ShipState.Drive.FORWARD:
			if brake and speed > t.flip_speed_fraction * t.max_speed:
				s.engine = ShipState.Drive.FLIP
			elif s.speed_cmd < t.forward_min_speed or speed < 0.8 * t.forward_min_speed:
				s.speed_cmd = minf(s.speed_cmd, t.forward_min_speed)
				_change_engine(s, ShipState.Drive.LIFT, t)
		ShipState.Drive.FLIP:
			s.speed_cmd = speed
			if gas:
				s.engine = ShipState.Drive.FORWARD
			elif speed < t.lift_top_speed:
				s.speed_cmd = clampf(along, -t.max_reverse, t.lift_top_speed)
				_change_engine(s, ShipState.Drive.LIFT, t)

	# 5. The acceleration the autopilot wants from the engines: hold up
	#    against gravity first, then steer the velocity onto the crosshair at
	#    the chosen speed.
	var target := s.speed_cmd
	if s.engine == ShipState.Drive.LIFT:
		target = clampf(target, -t.max_reverse, t.lift_top_speed)
	var vdir := aim if target >= 0.0 else -aim
	var steer := (vdir * speed - s.velocity) * t.autopilot_gain
	var speed_err := (absf(target) - speed) * t.autopilot_gain
	var air_brake := 0.0
	var capacity := t.lift_thrust
	match s.engine:
		ShipState.Drive.FORWARD:
			# Engine 2 can't push backwards: slowing down is for the air brakes.
			if speed_err < 0.0:
				air_brake = -speed_err
				speed_err = 0.0
			capacity = t.forward_thrust
			if t.both_engines:
				capacity = Vector2(t.forward_thrust, t.lift_thrust).length()
		ShipState.Drive.FLIP:
			steer = -s.velocity * t.autopilot_gain
			speed_err = 0.0
			capacity = t.forward_thrust
	var want := _fit(-g, steer + vdir * speed_err, capacity)
	if s.engine == ShipState.Drive.FORWARD and not t.both_engines:
		want = _fit(-g, _turn_instead_of_braking(s, want, aim, map.gravity > 0.0) + g, capacity)

	# 6. Turn the hull toward the attitude that points the engine along
	#    `want`, at the hull's turn rate (faster for big swings such as a
	#    flip).
	var wanted := _attitude(s, want, steer, aim, t, map.gravity > 0.0)
	var angle := s.orientation.angle_to(wanted)
	if angle > 1e-6:
		var rate := t.turn_rate * (t.flip_rate_factor if angle > PI / 2.0 else 1.0)
		s.orientation = s.orientation.slerp(wanted, minf(rate * dt / angle, 1.0)).normalized()

	# 7. Thrust from the engines the hull now points. Fuel burns in
	#    proportion to thrust.
	if s.switch_timer > 0.0:
		s.switch_timer = maxf(s.switch_timer - dt, 0.0)
	elif not s.drift_active and s.fuel > 0.0:
		var fwd := s.forward()
		var up := s.up()
		match s.engine:
			ShipState.Drive.LIFT:
				report.lift = up * _engine_output(want, up, t.lift_thrust, map.gravity > 0.0)
			ShipState.Drive.FORWARD:
				if t.both_engines:
					report.push = fwd * _engine_output(want, fwd, t.forward_thrust, false)
				else:
					report.push = fwd * _push_near_path(s, want, fwd, t)
				if t.both_engines:
					report.lift = up * clampf((want - report.push).dot(up), 0.0, t.lift_thrust)
			ShipState.Drive.FLIP:
				report.push = fwd * clampf(want.dot(fwd), 0.0, t.forward_thrust)
		report.thrust = report.lift + report.push
		s.velocity += report.thrust * dt
		s.fuel = maxf(s.fuel - t.fuel_burn * report.thrust.length() / t.max_thrust() * dt, 0.0)
		# With the nose raised, engine 2 also pushes along the motion more
		# than wanted; the autopilot trims that off (as if throttling back).
		if s.engine == ShipState.Drive.FORWARD and speed > 1.0:
			var vhat := s.velocity.normalized()
			var extra := report.thrust.dot(vhat) - maxf(want.dot(vhat), 0.0)
			if extra > 0.0:
				s.velocity -= vhat * minf(extra * dt, s.velocity.length())
	if air_brake > 0.0 and not s.drift_active and speed > 1.0:
		var vhat := s.velocity.normalized()
		s.velocity -= vhat * minf(minf(air_brake, t.air_brake) * dt, s.velocity.length())

	# 8. Gravity, scaled by the map, and the top speed (also the terminal
	#    speed of a fall).
	s.velocity += g * dt
	if s.velocity.length() > t.max_speed:
		s.velocity = s.velocity.normalized() * t.max_speed

	# 9. Water: drag and acid below the surface.
	var was_underwater := s.underwater
	if map.has_water and s.underwater:
		s.velocity *= exp(-t.water_drag * dt)
		s.health -= map.water_acidity * t.acid_damage_per_second * dt / t.health

	# 10. Move.
	s.position += s.velocity * dt

	# 11. Water entry: the impact rule with a much smaller multiplier.
	if map.has_water:
		s.underwater = s.position.y < map.water_height
		var vy := s.velocity.y
		if s.underwater and not was_underwater and vy < 0.0:
			var damage := impact_damage(-vy, t) * t.water_impact_multiplier
			s.health -= damage
			report.impacts.append(Impact.new(damage, -vy, true, Vector3.DOWN))
	else:
		s.underwater = false

	# 12. Collisions with the ground, the maze rock, the side walls and the
	#     ceiling.
	var r := t.hull_radius
	var ground_h := env.ground.height(s.position.x, s.position.z)
	if s.position.y - r < ground_h:
		s.position.y = ground_h + r
		var n := env.ground.normal(s.position.x, s.position.z)
		var v := _collide(s.velocity, s, n, t, report)
		var tangential := v - n * v.dot(n)
		s.velocity = v - tangential * (1.0 - exp(-t.ground_friction * dt))
	if map.maze != null:
		# A few passes settle the ship into a corner, one surface at a time.
		for _pass in 4:
			var contact := map.maze.sphere_contact(s.position, r)
			if contact.is_empty():
				break
			var n: Vector3 = contact[0]
			s.position += n * float(contact[1])
			s.velocity = _collide(s.velocity, s, n, t, report)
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
			s.velocity = _collide(s.velocity, s, n, t, report)

	if s.health <= 0.0:
		s.health = 0.0
		s.destroyed = true
		s.velocity = Vector3.ZERO
		s.speed_cmd = 0.0
		report.destroyed_now = true
	return report


static func _change_engine(s: ShipState, to: ShipState.Drive, t: Tuning) -> void:
	s.engine = to
	s.switch_timer = 0.0 if t.both_engines else t.engine_switch_time


## `hold + k * steer` for the largest k in 0..1 that the engines can give
## (at most `capacity` m/s²). Holding up against gravity comes first.
static func _fit(hold: Vector3, steer: Vector3, capacity: float) -> Vector3:
	var total := hold + steer
	if total.length() <= capacity:
		return total
	if hold.length() >= capacity:
		return hold.normalized() * capacity
	# Solve |hold + k steer| = capacity for k.
	var a := steer.length_squared()
	var b := 2.0 * hold.dot(steer)
	var cc := hold.length_squared() - capacity * capacity
	var k := (-b + sqrt(maxf(b * b - 4.0 * a * cc, 0.0))) / (2.0 * a)
	return hold + steer * clampf(k, 0.0, 1.0)


## How hard an engine pushing along `axis` fires to give `want`. While the
## hull is still turning, it pushes just enough to give the wanted
## acceleration along `want` (the vertical part, for a tilted lift engine in
## gravity), never more than `full`.
static func _engine_output(want: Vector3, axis: Vector3, full: float, vertical_first: bool) -> float:
	var w := want.length()
	if w < 1e-6:
		return 0.0
	if vertical_first and axis.y > 0.2 and want.y > 0.0:
		return clampf(want.y / axis.y, 0.0, full)
	var cos_a := axis.dot(want / w)
	if cos_a <= 0.0:
		return 0.0
	return clampf(w / maxf(cos_a, 0.5), 0.0, full)


## The hull attitude the autopilot wants this tick.
static func _attitude(s: ShipState, want: Vector3, steer: Vector3, aim: Vector3, t: Tuning,
		gravity_on: bool) -> Quaternion:
	var speed := s.velocity.length()
	if s.drift_active:
		return _look(aim, Vector3.UP, s)
	match s.engine:
		ShipState.Drive.FORWARD:
			if t.both_engines:
				# Engine 2 pushes along the crosshair; engine 1 lifts and
				# banks the ship into the turn.
				var f := aim if s.velocity.dot(aim) >= 0.0 else s.velocity.normalized()
				return _look(f, want - f * want.dot(f) + Vector3.UP * 0.5, s)
			# One engine: the nose along the wanted thrust, kept near the
			# path; bank so the turn pulls toward the roof.
			var f := _nose_near_path(s, want, aim, t)
			var lateral := steer - f * steer.dot(f)
			return _look(f, Vector3.UP * G + lateral, s)
		ShipState.Drive.FLIP:
			# Turn end for end, staying upright, so engine 2 faces the motion.
			var f := -s.velocity / speed if speed > 1.0 else s.forward()
			return _look(f, Vector3.UP, s)
	# Engine 1: the belly faces down the wanted thrust; the nose follows the
	# crosshair's heading.
	var up := want.normalized() if want.length() > 0.5 else Vector3.UP
	if gravity_on:
		var tilt := up.angle_to(Vector3.UP)
		if tilt > t.lift_max_tilt:
			up = Vector3.UP.slerp(up, t.lift_max_tilt / tilt).normalized()
	if up.y < -0.999:
		return s.orientation
	# Lean the crosshair's heading the same way the belly leans, so leaning
	# forward pitches the nose down, as a helicopter does.
	return _look(Quaternion(Vector3.UP, up) * s.aim_heading(), up, s)


## Engine 2 alone can't push backwards. Any wanted acceleration against the
## motion becomes a pull toward the crosshair's side of the path instead (or
## the roof's, when the crosshair is dead behind), so the ship turns. With
## `level` (gravity) the pull stays horizontal: a flat turn, not a loop.
static func _turn_instead_of_braking(s: ShipState, want: Vector3, aim: Vector3,
		level: bool) -> Vector3:
	var speed := s.velocity.length()
	if speed <= 1.0:
		return want
	var vhat := s.velocity / speed
	var along := want.dot(vhat)
	if along >= 0.0:
		return want
	var side := aim - vhat * aim.dot(vhat)
	if level:
		# In gravity, turn flat rather than loop.
		side.y = 0.0
		side -= vhat * side.dot(vhat)
	if side.length() < 0.05:
		side = s.up() - vhat * s.up().dot(vhat)
	if side.length() < 1e-4:
		return want - vhat * along
	return want - vhat * along + side.normalized() * -along


## Where a single engine 2 points: the nose leans off the path toward the
## wanted pull across it, never more than `nose_off_path_max`, and small
## pulls lean it only a little (no wings, but an aeroplane's nose stays near
## its path).
static func _nose_near_path(s: ShipState, want: Vector3, aim: Vector3, t: Tuning) -> Vector3:
	var speed := s.velocity.length()
	if speed <= 1.0:
		return want.normalized() if want.length() > 0.5 else aim
	var vhat := s.velocity / speed
	var along := want.dot(vhat)
	var across := want - vhat * along
	var lean := maxf(maxf(along, across.length() / tan(t.nose_off_path_max)),
		t.forward_thrust * 0.5)
	return (vhat * lean + across).normalized()


## How hard a single engine 2 pushes along `fwd` to give the wanted pull
## across the path and at least the wanted push along it.
static func _push_near_path(s: ShipState, want: Vector3, fwd: Vector3, t: Tuning) -> float:
	var speed := s.velocity.length()
	if speed <= 1.0:
		return clampf(want.dot(fwd), 0.0, t.forward_thrust)
	var vhat := s.velocity / speed
	var cos_t := fwd.dot(vhat)
	var out := 0.0
	var along := want.dot(vhat)
	if along > 0.0 and cos_t > 0.1:
		out = along / cos_t
	var lean := fwd - vhat * cos_t
	if lean.length() > 1e-3:
		out = maxf(out, (want - vhat * along).dot(lean.normalized()) / lean.length())
	return clampf(out, 0.0, t.forward_thrust)


## Rotation with the nose along `f` and the roof as close to `up` as allowed.
## Falls back to the current attitude when the two are parallel.
static func _look(f: Vector3, up: Vector3, s: ShipState) -> Quaternion:
	if f.length() < 1e-6:
		return s.orientation
	var fn := f.normalized()
	var u := up - fn * up.dot(fn)
	if u.length() < 1e-4:
		u = s.up() - fn * s.up().dot(fn)
		if u.length() < 1e-4:
			return s.orientation
	return Quaternion(Basis.looking_at(fn, u.normalized()))


## Health lost for hitting a surface at `into` m/s along its normal.
static func impact_damage(into: float, t: Tuning) -> float:
	return maxf(into - t.safe_impact_speed, 0.0) * t.impact_damage_per_mps / t.health


## Bounce off a surface with normal `n`: damage from the speed into it, and
## what survives is reflected. Returns the new velocity; a contact that is
## slow enough settles onto the surface instead of bouncing.
static func _collide(v: Vector3, s: ShipState, n: Vector3, t: Tuning, report: Report) -> Vector3:
	var vn := v.dot(n)
	if vn >= 0.0:
		return v
	var into := -vn
	if into < t.rest_speed:
		return v - n * vn
	var damage := impact_damage(into, t)
	s.health -= damage
	report.impacts.append(Impact.new(damage, into, false, -n))
	return v - n * ((1.0 + t.restitution) * vn)


## Xorshift64 on the state's seed, mapped to -1..1.
static func _next_signed(s: ShipState) -> float:
	var x := s.rng
	x ^= x << 13
	x ^= (x >> 7) & 0x01FFFFFFFFFFFFFF
	x ^= x << 17
	s.rng = x
	var top := (x >> 11) & 0x001FFFFFFFFFFFFF
	return float(top) / 9007199254740992.0 * 2.0 - 1.0
