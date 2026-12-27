extends GutTest
## The flight model (GAME_MECHANICS.md sections 4 to 6): the crosshair, the
## autopilot, the two engines, drift, and collisions. Collision tests fly
## with an empty tank so the autopilot can't interfere.

const DT: float = 1.0 / 120.0
const EPS: float = 1e-3


func make_map(gravity: float, water: bool = false, water_h: float = 0.0,
		acidity: float = 0.0) -> MapDef:
	var m := MapDef.new()
	m.size = Vector3(2000, 600, 2000)
	m.gravity = gravity
	m.has_water = water
	m.water_height = water_h
	m.water_acidity = acidity
	m.terrain = TerrainParams.make(0, 8.0, 0.0, 100.0)
	return m


func ship(id: String) -> Tuning:
	var def := ScenarioLibrary.load_ship(id)
	assert_not_null(def, id)
	return def.tuning


## Returns [end state, impacts, reports].
func run(s: ShipState, c: Controls, m: MapDef, ground: float, seconds: float,
		t: Tuning = Tuning.new()) -> Array:
	var env := FlightModel.Env.new(m, Ground.flat(ground), t)
	var impacts: Array[FlightModel.Impact] = []
	var reports: Array[FlightModel.Report] = []
	for _i in roundi(seconds / DT):
		var r := FlightModel.step(s, c, env, DT)
		impacts.append_array(r.impacts)
		reports.append(r)
		s = r.state
	return [s, impacts, reports]


## A ship heading north (-Z), moving at `speed` along its nose on the engine
## that suits the speed.
func ship_at(y: float, speed: float, t: Tuning = Tuning.new()) -> ShipState:
	var s := ShipState.make(Vector3(0, y, 0), 0.0, t, 7)
	s.launch(speed, t)
	return s


## Same, with an empty tank: no thrust, so only physics acts.
func coasting(y: float, velocity: Vector3) -> ShipState:
	var s := ship_at(y, 0)
	s.fuel = 0.0
	s.velocity = velocity
	return s


func gas() -> Controls:
	return Controls.make(0, 0, true)


func brake() -> Controls:
	return Controls.make(0, 0, false, true)


# --- The crosshair and the autopilot ---


func test_the_crosshair_turns_right_and_up_and_stops_at_85_degrees() -> void:
	var s := ship_at(300, 0)
	var right: ShipState = run(s, Controls.make(0, 1), make_map(0), 0, 0.5)[0]
	assert_gt(right.aim().x, 0.5, "right turns the crosshair east")
	var up: ShipState = run(s, Controls.make(1, 0), make_map(0), 0, 3)[0]
	assert_almost_eq(up.aim_pitch, deg_to_rad(85.0), EPS)
	assert_gt(up.aim().y, 0.99)


func test_neutral_controls_hover_in_gravity_and_burn_fuel() -> void:
	var start := ship_at(300, 0)
	var end: ShipState = run(start, Controls.neutral(), make_map(1), 0, 5)[0]
	assert_almost_eq(end.position.y, 300.0, 0.5)
	assert_lt(end.velocity.length(), 0.5)
	assert_gt(end.up().y, 0.99, "hovering upright")
	assert_eq(end.engine, ShipState.Drive.LIFT)
	assert_lt(end.fuel, start.fuel, "hovering costs fuel")


func test_neutral_controls_in_zero_g_keep_speed_and_heading_for_free() -> void:
	var start := ship_at(300, 50)
	var out := run(start, Controls.neutral(), make_map(0), 0, 10)
	var end: ShipState = out[0]
	assert_eq((out[1] as Array).size(), 0)
	assert_almost_eq(end.velocity.length(), 50.0, 0.1, "speed is kept")
	assert_gt(end.velocity.normalized().dot(start.aim()), 0.9999)
	assert_almost_eq(end.position.y, 300.0, 0.1)
	assert_almost_eq(end.fuel, start.fuel, 0.01, "coasting is free")


func test_level_flight_in_gravity_holds_height_with_the_nose_a_little_up() -> void:
	var t := ship("hornet")
	var end: ShipState = run(ship_at(300, 80, t), Controls.neutral(), make_map(0.7), 0, 8, t)[0]
	assert_eq(end.engine, ShipState.Drive.FORWARD)
	assert_almost_eq(end.position.y, 300.0, 10.0)
	assert_gt(end.forward().y, 0.05, "nose raised to hold height")
	assert_almost_eq(end.velocity.length(), 80.0, 2.0)


func test_without_fuel_the_ship_falls_under_gravity() -> void:
	var end: ShipState = run(coasting(300, Vector3.ZERO), Controls.neutral(), make_map(1), 0, 2)[0]
	assert_almost_eq(300.0 - end.position.y, 19.6, 0.5)


func test_half_gravity_falls_half_as_far() -> void:
	var end: ShipState = run(coasting(300, Vector3.ZERO), Controls.neutral(), make_map(0.5), 0, 2)[0]
	assert_almost_eq(300.0 - end.position.y, 9.8, 0.5)


func test_turning_the_crosshair_turns_the_motion() -> void:
	# Slow, on engine 1: the ship follows the crosshair round.
	var s := ship_at(300, 15)
	s.speed_cmd = 15
	var turned: ShipState = run(s, Controls.make(0, 1), make_map(0), 0, 0.6)[0]
	var end: ShipState = run(turned, Controls.neutral(), make_map(0), 0, 4)[0]
	assert_gt(end.velocity.normalized().dot(end.aim()), 0.99)
	assert_gt(end.velocity.x, 10.0, "now heading east-ish")


func test_motion_is_momentum_a_fast_ship_turns_wide() -> void:
	var t := ship("hornet")
	var m := make_map(0)
	var fast := ship_at(300, 100, t)
	var slow := ship_at(300, 20, t)
	var fast_end: ShipState = run(fast, Controls.make(0, 1), m, 0, 1, t)[0]
	var slow_end: ShipState = run(slow, Controls.make(0, 1), m, 0, 1, t)[0]
	var fast_turn := fast_end.velocity.normalized().angle_to(fast.velocity.normalized())
	var slow_turn := slow_end.velocity.normalized().angle_to(slow.velocity.normalized())
	assert_gt(slow_turn, fast_turn * 2.0)


func test_speed_is_capped() -> void:
	var t := ship("hornet")
	var m := make_map(0)
	m.size = Vector3(8000, 600, 8000)
	var end: ShipState = run(ship_at(300, 0, t), gas(), m, 0, 20, t)[0]
	assert_lte(end.velocity.length(), t.max_speed + EPS)
	assert_gt(end.velocity.length(), t.max_speed - 5.0)


func test_empty_tank_means_no_thrust() -> void:
	var s := coasting(300, Vector3(0, 0, -10))
	var end: ShipState = run(s, gas(), make_map(0), 0, 3)[0]
	assert_almost_eq(end.velocity.length(), 10.0, EPS)


# --- The two engines ---


func test_taking_off_tilts_the_lift_forward_then_changes_to_engine_2() -> void:
	var t := ship("hornet")
	var reports: Array = run(ship_at(300, 0, t), gas(), make_map(0.7), 0, 6, t)[2]
	var tilted := false
	var switched_at := -1
	for i in reports.size():
		var r: FlightModel.Report = reports[i]
		if r.state.engine == ShipState.Drive.LIFT and r.state.up().dot(Vector3.FORWARD) > 0.3:
			tilted = true
		if switched_at < 0 and r.state.engine == ShipState.Drive.FORWARD:
			switched_at = i
			assert_gte(r.state.velocity.length(), t.forward_min_speed - 1.0)
	assert_true(tilted, "engine 1 leans forward to get going")
	assert_gt(switched_at, 0, "engine 2 takes over")
	var end: ShipState = (reports[-1] as FlightModel.Report).state
	assert_gt(end.position.y, 280.0, "height held through the change-over")
	assert_gt(end.velocity.length(), t.lift_top_speed + 10.0)


func test_one_engine_ships_have_a_gap_when_changing_over_and_the_phoenix_does_not() -> void:
	for id: String in ["hornet", "phoenix"]:
		var t := ship(id)
		var reports: Array = run(ship_at(300, 0, t), gas(), make_map(0.7), 0, 6, t)[2]
		var gap := 0
		var changed := false
		for r: FlightModel.Report in reports:
			if r.state.engine == ShipState.Drive.FORWARD:
				changed = true
			if changed and r.thrust.length() < 1e-6:
				gap += 1
		assert_true(changed, id)
		if id == "phoenix":
			assert_eq(gap, 0, "the Phoenix changes over without a gap")
		else:
			assert_almost_eq(gap * DT, t.engine_switch_time, 2 * DT, "%s has a gap" % id)


func test_only_the_phoenix_lifts_while_on_engine_2() -> void:
	for id: String in ["hornet", "phoenix"]:
		var t := ship(id)
		var reports: Array = run(ship_at(300, 70, t), Controls.neutral(), make_map(0.7), 0, 3, t)[2]
		var r: FlightModel.Report = reports[-1]
		assert_eq(r.state.engine, ShipState.Drive.FORWARD, id)
		if id == "phoenix":
			assert_gt(r.lift.length(), 3.0, "the Phoenix runs both engines")
			assert_lt(absf(r.state.forward().y), 0.1, "and keeps its nose level")
		else:
			assert_eq(r.lift, Vector3.ZERO, "%s runs one engine at a time" % id)


func test_engine_1_backs_up_slowly_but_no_further_than_top_reverse() -> void:
	var t := ship("hornet")
	var end: ShipState = run(ship_at(300, 0, t), brake(), make_map(0), 0, 10, t)[0]
	assert_eq(end.engine, ShipState.Drive.LIFT)
	assert_almost_eq(end.aim_speed(), -t.max_reverse, 0.5)


func test_engine_2_never_reverses_a_gentle_brake_slows_to_engine_1() -> void:
	var t := ship("hornet")
	# Below the flip speed.
	var reports: Array = run(ship_at(300, 50, t), brake(), make_map(0), 0, 8, t)[2]
	for r: FlightModel.Report in reports:
		assert_gte(r.push.dot(r.state.forward()), -EPS, "engine 2 only pushes forward")
		assert_ne(r.state.engine, ShipState.Drive.FLIP, "a gentle brake doesn't flip")
	var end: ShipState = (reports[-1] as FlightModel.Report).state
	assert_eq(end.engine, ShipState.Drive.LIFT)
	assert_lt(end.velocity.length(), t.forward_min_speed)


func test_a_hard_brake_at_speed_flips_the_ship_then_it_flips_back_to_engine_1() -> void:
	var t := ship("hornet")
	var m := make_map(0.7)
	var env := FlightModel.Env.new(m, Ground.flat(0), t)
	var s := ship_at(300, 100, t)
	var start_v := s.velocity
	var faced_back := false
	var first := true
	# Brake until engine 1 takes over.
	for _i in 8 * 120:
		var r := FlightModel.step(s, brake(), env, DT)
		s = r.state
		if first:
			assert_eq(s.engine, ShipState.Drive.FLIP)
			first = false
		if s.engine == ShipState.Drive.FLIP and s.forward().dot(start_v.normalized()) < -0.9:
			faced_back = true
			assert_lt(r.push.dot(start_v), 0.0, "engine 2 brakes against the motion")
		if s.engine == ShipState.Drive.LIFT:
			break
	assert_true(faced_back, "flipped end for end")
	assert_eq(s.engine, ShipState.Drive.LIFT)
	assert_lt(s.velocity.length(), t.lift_top_speed)
	var end: ShipState = run(s, Controls.neutral(), m, 0, 3, t)[0]
	assert_gt(end.forward().dot(end.aim()), 0.9, "flipped back to face the crosshair")
	assert_gt(end.position.y, 200.0)


func test_the_flip_is_quick_and_gas_cancels_it() -> void:
	var t := ship("hornet")
	var start := ship_at(300, 100, t)
	var flipped: ShipState = run(start, brake(), make_map(0), 0, 1, t)[0]
	assert_lt(flipped.forward().dot(start.forward()), -0.9, "about 180 degrees in a second")
	var back: ShipState = run(flipped, gas(), make_map(0), 0, 2.5, t)[0]
	assert_eq(back.engine, ShipState.Drive.FORWARD)
	assert_gt(back.forward().dot(back.aim()), 0.9)


# --- Drift ---


func test_drift_cuts_the_engines_and_keeps_the_trajectory_while_the_crosshair_turns() -> void:
	var m := make_map(0)
	var drift_turn := Controls.make(0, 1, true, true)
	var start := ship_at(300, 40)
	var out := run(start, drift_turn, m, 0, 0.5)
	var end: ShipState = out[0]
	assert_true(end.drift_active)
	assert_lt((end.velocity - start.velocity).length(), EPS)
	assert_lt(end.aim().dot(start.aim()), 0.9, "the crosshair swung")
	assert_eq(end.fuel, start.fuel, "drifting burns no fuel")
	for r: FlightModel.Report in out[2]:
		assert_eq(r.thrust, Vector3.ZERO, "drifting is not thrusting")

	var after: ShipState = run(end, Controls.neutral(), m, 0, 0.2)[0]
	assert_false(after.drift_active)
	assert_gt(after.drift_cooldown, 0.0)
	var again: ShipState = run(after, drift_turn, m, 0, 0.1)[0]
	assert_false(again.drift_active, "no drift during cooldown")


# --- Collisions, water and damage ---


func test_hard_ground_impact_damages_and_bounces() -> void:
	var out := run(coasting(20, Vector3(0, -40, 0)), Controls.neutral(), make_map(0), 0, 0.5)
	var end: ShipState = out[0]
	var impacts: Array = out[1]
	assert_eq(impacts.size(), 1)
	var expected := FlightModel.impact_damage(40.0, Tuning.new())
	assert_almost_eq((impacts[0] as FlightModel.Impact).damage, expected, EPS)
	assert_gt(end.velocity.y, 0.0, "bounced")
	assert_almost_eq(end.health, 1.0 - expected, EPS)


func test_tougher_hulls_take_less_damage() -> void:
	var t := Tuning.new()
	t.health = 2.0
	assert_almost_eq(FlightModel.impact_damage(40.0, t), FlightModel.impact_damage(40.0, Tuning.new()) / 2.0, EPS)


func test_gentle_touchdown_does_no_damage() -> void:
	var end: ShipState = run(coasting(4, Vector3.ZERO), Controls.neutral(), make_map(1), 0, 3)[0]
	assert_eq(end.health, 1.0)
	assert_almost_eq(end.position.y, Tuning.new().hull_radius, 0.1)


func test_walls_reflect_the_ship() -> void:
	var s := coasting(300, Vector3(60, 0, 0))
	s.position.x = 990
	var out := run(s, Controls.neutral(), make_map(0), 0, 1)
	var end: ShipState = out[0]
	assert_eq((out[1] as Array).size(), 1)
	assert_lt(end.velocity.x, 0.0)
	assert_lt(end.position.x, 1000.0)


func test_the_autopilot_steers_back_after_a_bounce() -> void:
	var s := ShipState.make(Vector3(950, 300, 0), deg_to_rad(90), Tuning.new(), 7)
	s.launch(20, Tuning.new())
	var out := run(s, Controls.neutral(), make_map(0), 0, 10)
	var end: ShipState = out[0]
	assert_gt((out[1] as Array).size(), 0, "hit the wall")
	assert_false(end.destroyed)
	assert_lt(end.position.x, 1000.0 - Tuning.new().hull_radius + EPS)


func test_ceiling_is_a_wall() -> void:
	var out := run(coasting(590, Vector3(0, 30, 0)), Controls.neutral(), make_map(0), 0, 1)
	assert_eq((out[1] as Array).size(), 1)
	assert_lt((out[0] as ShipState).velocity.y, 0.0)


func test_crashing_hard_enough_destroys_the_ship() -> void:
	var end: ShipState = run(coasting(20, Vector3(0, -110, 0)), Controls.neutral(), make_map(0), 0, 0.5)[0]
	assert_true(end.destroyed)
	assert_eq(end.health, 0.0)


func test_water_entry_is_gentler_than_ground_and_acid_hurts() -> void:
	var m := make_map(0, true, 50, 1.0)
	var out := run(coasting(60, Vector3(0, -40, 0)), Controls.neutral(), m, 0, 0.5)
	var end: ShipState = out[0]
	var impacts: Array = out[1]
	assert_eq(impacts.size(), 1)
	var hit: FlightModel.Impact = impacts[0]
	assert_true(hit.water)
	assert_lt(hit.damage, FlightModel.impact_damage(40, Tuning.new()) * 0.5)
	assert_true(end.underwater)
	assert_lt(end.velocity.length(), 40.0, "water drag")
	var later: ShipState = run(end, Controls.neutral(), m, 0, 1)[0]
	assert_lt(later.health, end.health - 0.05)


func test_jitter_kicks_in_near_top_speed_only() -> void:
	var t := ship("hornet")
	var m := make_map(0)
	var slow := ship_at(300, 50, t)
	var slow_end: ShipState = run(slow, Controls.neutral(), m, 0, 2, t)[0]
	assert_eq(slow_end.aim(), slow.aim())
	var fast := ship_at(300, t.max_speed, t)
	var fast_end: ShipState = run(fast, Controls.neutral(), m, 0, 2, t)[0]
	assert_lt(fast_end.aim().dot(fast.aim()), 0.99999, "the crosshair shakes")


func test_impacts_report_the_direction_they_came_from() -> void:
	var impacts: Array = run(coasting(10, Vector3(0, -40, 0)), Controls.neutral(), make_map(1), 0, 0.5)[1]
	assert_gt(impacts.size(), 0)
	assert_gt((impacts[0] as FlightModel.Impact).from.dot(Vector3.DOWN), 0.999)

	var w := coasting(300, Vector3(60, 0, 0))
	w.position.x = 990
	var wall_hits: Array = run(w, Controls.neutral(), make_map(0), 0, 0.5)[1]
	assert_gt((wall_hits[0] as FlightModel.Impact).from.dot(Vector3.RIGHT), 0.999)


func test_step_does_not_change_its_input() -> void:
	var s := ship_at(300, 20)
	var before := s.position
	FlightModel.step(s, gas(), FlightModel.Env.new(make_map(1), Ground.flat(0), Tuning.new()), DT)
	assert_eq(s.position, before)


## A straight tunnel along z through rock: 3 x 3 cells of 40 m, open only in
## the middle column.
func tunnel_map() -> MapDef:
	var m := make_map(0)
	m.size = Vector3(120, 120, 120)
	var rock := ["###", "###", "###"]
	var open := ["#.#", "#.#", "#.#"]
	m.maze = Maze.make(40.0, [rock, open, rock])
	m.maze.place(m.size)
	return m


func test_maze_walls_bounce_the_ship_back_into_the_tunnel() -> void:
	var s := coasting(60, Vector3(40, 0, 0))
	var out := run(s, Controls.neutral(), tunnel_map(), 0, 0.8)
	var end: ShipState = out[0]
	var impacts: Array = out[1]
	assert_gt(impacts.size(), 0, "hit the wall")
	assert_gt((impacts[0] as FlightModel.Impact).from.dot(Vector3.RIGHT), 0.999)
	assert_lte(absf(end.position.x), 20.0 - Tuning.new().hull_radius + EPS)
	assert_lt(end.velocity.x, 0.0, "bounced back west")


func test_maze_tunnel_lets_the_ship_through() -> void:
	var s := ShipState.make(Vector3(0, 60, -50), deg_to_rad(180), Tuning.new(), 7)
	s.launch(40, Tuning.new())
	var out := run(s, Controls.neutral(), tunnel_map(), 0, 2)
	assert_eq((out[1] as Array).size(), 0)
	assert_gt((out[0] as ShipState).position.z, 29.9)


func test_controls_are_sanitised() -> void:
	var c := Controls.make(NAN, 4.0).sanitised()
	assert_eq(c.pitch, 0.0)
	assert_eq(c.yaw, 1.0)


# --- Ship data ---


func test_every_ship_file_loads_and_smaller_ships_are_faster() -> void:
	var defs := ScenarioLibrary.ships()
	assert_eq(defs.size(), ScenarioLibrary.SHIP_IDS.size())
	var last_length := 0.0
	var last_speed := INF
	for id: String in ScenarioLibrary.SHIP_IDS:
		var t := defs[id].tuning
		assert_gt(t.length, last_length, "%s is listed smallest first" % id)
		assert_lt(t.max_speed, last_speed, "%s: the smaller the ship, the faster" % id)
		assert_gt(t.lift_thrust, FlightModel.G, "%s can hover at gravity 1" % id)
		assert_lte(t.forward_min_speed, t.lift_top_speed, "%s can change engines" % id)
		assert_eq(t.both_engines, id == "phoenix", "%s: only the Phoenix runs both engines" % id)
		last_length = t.length
		last_speed = t.max_speed


func test_ship_def_rejects_bad_data_and_keeps_defaults_for_missing_numbers() -> void:
	assert_null(ShipDef.from_dict("x", {"name": "X"}))
	assert_null(ShipDef.from_dict("x", {"hull": {}}))
	var d := ShipDef.from_dict("x", {"name": "X", "hull": {"max_speed": 70.0, "turn_rate": -3}})
	assert_eq(d.tuning.max_speed, 70.0)
	assert_eq(d.tuning.turn_rate, Tuning.new().turn_rate, "a bad number keeps the default")
