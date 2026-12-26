extends GutTest
## Ported from crates/flight-model/src/tests.rs. Tolerances are looser where
## the Rust version used f64 vectors: Godot's Vector3 is 32-bit.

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


## Returns [end state, impacts].
func run(s: ShipState, c: Controls, m: MapDef, ground: float, seconds: float) -> Array:
	var env := FlightModel.Env.new(m, Ground.flat(ground), Tuning.new())
	var impacts: Array[FlightModel.Impact] = []
	for _i in roundi(seconds / DT):
		var r := FlightModel.step(s, c, env, DT)
		impacts.append_array(r.impacts)
		s = r.state
	return [s, impacts]


func ship_at(y: float, speed: float) -> ShipState:
	var s := ShipState.make(Vector3(0, y, 0), 0.0, Tuning.new(), 7)
	s.speed = speed
	return s


func gas() -> Controls:
	return Controls.make(0, 0, true)


func test_neutral_controls_in_level_flight_stay_level_for_10s() -> void:
	var start := ship_at(300, 50)
	var out := run(start, Controls.neutral(), make_map(0), 0, 10)
	var end: ShipState = out[0]
	assert_eq((out[1] as Array).size(), 0)
	assert_gt(end.forward().dot(start.forward()), 0.9999)
	assert_almost_eq(end.position.y, 300.0, 0.01)
	assert_almost_eq(end.velocity().length(), 50.0, EPS, "speed is kept")


func test_without_gas_the_ship_falls_under_gravity() -> void:
	var end: ShipState = run(ship_at(300, 0), Controls.neutral(), make_map(1), 0, 2)[0]
	assert_almost_eq(300.0 - end.position.y, 19.6, 0.5)


func test_half_gravity_falls_half_as_far() -> void:
	var end: ShipState = run(ship_at(300, 0), Controls.neutral(), make_map(0.5), 0, 2)[0]
	assert_almost_eq(300.0 - end.position.y, 9.8, 0.5)


func test_gas_with_nose_up_beats_gravity() -> void:
	var s := ship_at(100, 0)
	s.orientation = Quaternion(Vector3.RIGHT, PI / 2)
	var end: ShipState = run(s, gas(), make_map(1), 0, 3)[0]
	assert_gt(end.position.y, 130.0)


func test_gas_and_brake_burn_fuel_and_coasting_does_not() -> void:
	var coast: ShipState = run(ship_at(300, 20), Controls.neutral(), make_map(0), 0, 5)[0]
	assert_eq(coast.fuel, Tuning.new().fuel_capacity)
	var burn: ShipState = run(ship_at(300, 20), gas(), make_map(0), 0, 5)[0]
	assert_lt(burn.fuel, coast.fuel)


func test_empty_tank_means_no_thrust() -> void:
	var s := ship_at(300, 10)
	s.fuel = 0
	var end: ShipState = run(s, gas(), make_map(0), 0, 3)[0]
	assert_almost_eq(end.velocity().length(), 10.0, EPS)


func test_brake_stops_then_reverses_up_to_the_limit() -> void:
	var end: ShipState = run(ship_at(300, 30), Controls.make(0, 0, false, true), make_map(0), 0, 10)[0]
	assert_almost_eq(end.forward_speed(), -Tuning.new().max_reverse, EPS)


func test_speed_is_capped() -> void:
	var end: ShipState = run(ship_at(300, 0), gas(), make_map(0), 0, 20)[0]
	assert_lte(end.velocity().length(), Tuning.new().max_speed + EPS)


func test_turning_the_nose_turns_the_motion() -> void:
	var end: ShipState = run(ship_at(300, 40), Controls.make(1), make_map(0), 0, 0.5)[0]
	assert_gt(end.velocity().normalized().dot(end.forward()), 0.999)
	assert_gt(end.velocity().y, 10.0)


func test_drift_keeps_trajectory_while_the_nose_turns() -> void:
	var m := make_map(0)
	var drift_pull := Controls.make(1, 0, true, true)
	var start := ship_at(300, 40)
	var end: ShipState = run(start, drift_pull, m, 0, 0.5)[0]
	assert_true(end.drift_active)
	assert_lt((end.velocity() - start.velocity()).length(), EPS)
	assert_lt(end.forward().dot(start.forward()), 0.9)
	assert_eq(end.fuel, start.fuel, "drifting burns no fuel")

	var after: ShipState = run(end, Controls.neutral(), m, 0, 0.6)[0]
	assert_false(after.drift_active)
	assert_gt(after.velocity().normalized().dot(after.forward()), 0.999)
	assert_almost_eq(after.velocity().length(), 40.0, EPS, "speed is kept")
	assert_gt(after.drift_cooldown, 0.0)

	var again: ShipState = run(after, drift_pull, m, 0, 0.1)[0]
	assert_false(again.drift_active, "no drift during cooldown")


func test_hard_ground_impact_damages_and_bounces() -> void:
	var s := ship_at(20, 0)
	s.set_velocity(Vector3(0, -40, 0))
	var out := run(s, Controls.neutral(), make_map(0), 0, 0.5)
	var end: ShipState = out[0]
	var impacts: Array = out[1]
	assert_eq(impacts.size(), 1)
	var expected := FlightModel.impact_damage(40.0, Tuning.new())
	assert_almost_eq((impacts[0] as FlightModel.Impact).damage, expected, EPS)
	assert_gt(end.velocity().y, 0.0, "bounced")
	assert_almost_eq(end.health, 1.0 - expected, EPS)


func test_gentle_touchdown_does_no_damage() -> void:
	var end: ShipState = run(ship_at(4, 0), Controls.neutral(), make_map(1), 0, 3)[0]
	assert_eq(end.health, 1.0)
	assert_almost_eq(end.position.y, Tuning.new().hull_radius, 0.1)


func test_walls_reflect_the_ship() -> void:
	var s := ShipState.make(Vector3(990, 300, 0), deg_to_rad(90), Tuning.new(), 7)
	s.speed = 60
	var out := run(s, Controls.neutral(), make_map(0), 0, 1)
	var end: ShipState = out[0]
	assert_eq((out[1] as Array).size(), 1)
	assert_lt(end.velocity().x, 0.0)
	assert_lt(end.speed, 0.0, "the bounce is reverse speed along the nose")
	assert_lt(end.position.x, 1000.0)


func test_bouncing_off_a_wall_at_an_angle_leaves_no_sideways_slide() -> void:
	var s := ShipState.make(Vector3(990, 300, 0), deg_to_rad(60), Tuning.new(), 7)
	s.speed = 60
	var out := run(s, Controls.neutral(), make_map(0), 0, 0.5)
	var end: ShipState = out[0]
	assert_eq((out[1] as Array).size(), 1)
	assert_gt(absf(end.velocity().normalized().dot(end.forward())), 0.999)


func test_turning_after_a_fall_does_not_slide_sideways() -> void:
	var m := make_map(1)
	var fallen: ShipState = run(ship_at(400, 40), Controls.neutral(), m, 0, 2)[0]
	assert_lt(fallen.free.y, -15.0)
	var end: ShipState = run(fallen, Controls.make(1, 1), m, 0, 1)[0]
	assert_eq(end.free.x, 0.0)
	assert_eq(end.free.z, 0.0)
	var v := end.velocity() - end.free
	assert_gt(v.normalized().dot(end.forward()), 0.999)


func test_after_a_drift_any_sideways_motion_is_gone() -> void:
	var m := make_map(0)
	var drifted: ShipState = run(ship_at(300, 40), Controls.make(1, 0, true, true), m, 0, 0.5)[0]
	var end: ShipState = run(drifted, Controls.neutral(), m, 0, 1)[0]
	assert_lt(end.free.length(), EPS)
	assert_gt(end.velocity().normalized().dot(end.forward()), 0.999)


func test_ceiling_is_a_wall() -> void:
	var s := ship_at(590, 0)
	s.set_velocity(Vector3(0, 30, 0))
	var out := run(s, Controls.neutral(), make_map(0), 0, 1)
	assert_eq((out[1] as Array).size(), 1)
	assert_lt((out[0] as ShipState).velocity().y, 0.0)


func test_crashing_hard_enough_destroys_the_ship() -> void:
	var s := ship_at(20, 0)
	s.set_velocity(Vector3(0, -110, 0))
	var end: ShipState = run(s, Controls.neutral(), make_map(0), 0, 0.5)[0]
	assert_true(end.destroyed)
	assert_eq(end.health, 0.0)


func test_water_entry_is_gentler_than_ground_and_acid_hurts() -> void:
	var m := make_map(0, true, 50, 1.0)
	var s := ship_at(60, 0)
	s.set_velocity(Vector3(0, -40, 0))
	var out := run(s, Controls.neutral(), m, 0, 0.5)
	var end: ShipState = out[0]
	var impacts: Array = out[1]
	assert_eq(impacts.size(), 1)
	var hit: FlightModel.Impact = impacts[0]
	assert_true(hit.water)
	assert_lt(hit.damage, FlightModel.impact_damage(40, Tuning.new()) * 0.5)
	assert_true(end.underwater)
	assert_lt(end.velocity().length(), 40.0, "water drag")
	var later: ShipState = run(end, Controls.neutral(), m, 0, 1)[0]
	assert_lt(later.health, end.health - 0.05)


func test_jitter_kicks_in_near_top_speed_only() -> void:
	var m := make_map(0)
	var slow := ship_at(300, 50)
	var slow_end: ShipState = run(slow, Controls.neutral(), m, 0, 2)[0]
	assert_gt(slow_end.forward().dot(slow.forward()), 0.99999)
	var fast := ship_at(300, 110)
	var fast_end: ShipState = run(fast, Controls.neutral(), m, 0, 2)[0]
	assert_lt(fast_end.forward().dot(fast.forward()), 0.99999)


func test_impacts_report_the_direction_they_came_from() -> void:
	var s := ship_at(10, 0)
	s.free = Vector3(0, -40, 0)
	var impacts: Array = run(s, Controls.neutral(), make_map(1), 0, 0.5)[1]
	assert_gt(impacts.size(), 0)
	assert_gt((impacts[0] as FlightModel.Impact).from.dot(Vector3.DOWN), 0.999)

	var w := ShipState.make(Vector3(990, 300, 0), deg_to_rad(90), Tuning.new(), 7)
	w.speed = 60
	var wall_hits: Array = run(w, Controls.neutral(), make_map(0), 0, 0.5)[1]
	assert_gt((wall_hits[0] as FlightModel.Impact).from.dot(Vector3.RIGHT), 0.999)


func test_thrust_is_reported_along_the_nose() -> void:
	var t := Tuning.new()
	var env := FlightModel.Env.new(make_map(1), Ground.flat(0), t)
	var s := ship_at(300, 20)
	var r := FlightModel.step(s, gas(), env, DT)
	assert_lt((r.thrust - s.forward() * t.thrust).length(), EPS)
	r = FlightModel.step(s, Controls.make(0, 0, false, true), env, DT)
	assert_lt((r.thrust + s.forward() * t.brake).length(), EPS)
	r = FlightModel.step(s, Controls.neutral(), env, DT)
	assert_eq(r.thrust, Vector3.ZERO)
	r = FlightModel.step(s, Controls.make(0, 0, true, true), env, DT)
	assert_eq(r.thrust, Vector3.ZERO, "drifting is not thrusting")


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
	var s := ShipState.make(Vector3(0, 60, 0), deg_to_rad(90), Tuning.new(), 7)
	s.speed = 40
	var out := run(s, Controls.neutral(), tunnel_map(), 0, 0.8)
	var end: ShipState = out[0]
	var impacts: Array = out[1]
	assert_gt(impacts.size(), 0, "hit the wall")
	assert_gt((impacts[0] as FlightModel.Impact).from.dot(Vector3.RIGHT), 0.999)
	assert_lte(absf(end.position.x), 20.0 - Tuning.new().hull_radius + EPS)
	assert_lt(end.velocity().x, 0.0, "bounced back west")


func test_maze_tunnel_lets_the_ship_through() -> void:
	var s := ShipState.make(Vector3(0, 60, -50), deg_to_rad(180), Tuning.new(), 7)
	s.speed = 40
	var out := run(s, Controls.neutral(), tunnel_map(), 0, 2)
	assert_eq((out[1] as Array).size(), 0)
	assert_gt((out[0] as ShipState).position.z, 29.9)


func test_controls_are_sanitised() -> void:
	var c := Controls.make(NAN, 4.0).sanitised()
	assert_eq(c.pitch, 0.0)
	assert_eq(c.roll, 1.0)
