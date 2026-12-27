extends GutTest
## Ported from crates/sim/tests: the scenarios are sound, the server keeps its
## rules, and twelve bots fly a simulated minute through the full message API
## (merge-bar test 2 in ARCHITECTURE.md).


func joined(id: String = "first-flight") -> Array:
	var server := SimServer.new(ScenarioLibrary.load_scenario(id), 1)
	var c := server.connect_client()
	server.handle(c, Protocol.hello("p"))
	server.take_outbox(c)
	return [server, c]


## Push a message through the real wire encoding.
func wire(msg: Dictionary) -> Dictionary:
	return Protocol.decode(Protocol.encode(msg))


func test_every_bundled_scenario_loads_with_a_name_and_description() -> void:
	for id in ScenarioLibrary.IDS:
		var s := ScenarioLibrary.load_scenario(id)
		assert_not_null(s, id)
		assert_true(s.name != "" and s.description != "", id)


func test_spawn_and_target_sit_inside_the_map_above_ground_and_water() -> void:
	var server: SimServer = joined()[0]
	var w := server.world
	var m := w.scenario.map
	for p: Vector3 in [w.ships[1].state.position, w.target]:
		assert_true(absf(p.x) < m.size.x / 2 and absf(p.z) < m.size.z / 2)
		assert_gt(p.y, w.terrain.height(p.x, p.z) + 10.0)
		assert_true(p.y > m.water_or_floor() and p.y < m.size.y)
	assert_gt(w.ships[1].state.position.distance_to(w.target), 1000.0)


func test_flying_into_the_target_wins_and_restart_resets() -> void:
	var j := joined()
	var server: SimServer = j[0]
	var c: int = j[1]
	var target := server.world.target
	var s := server.world.ships[1].state
	s.position = target + Vector3(0, 0, 60)
	s.orientation = Quaternion.IDENTITY
	s.aim_yaw = 0.0
	s.aim_pitch = 0.0
	s.launch(50, server.world.ships[1].tuning())
	var won := false
	for _i in 240:
		server.tick()
		for msg in server.take_outbox(c):
			if msg.get("event") == Protocol.TARGET_REACHED:
				won = true
	assert_true(won, "reaching the target must win")
	server.handle(c, Protocol.restart())
	var ship := server.world.ships[1]
	assert_false(ship.finished)
	assert_gt(ship.state.position.distance_to(target), 1000.0, "back at the spawn")


func test_ships_side_by_side_see_each_other_on_sonar() -> void:
	var server: SimServer = joined()[0]
	var c2 := server.connect_client()
	server.handle(c2, Protocol.hello("q"))
	var scan := server.world.sonar(1)
	assert_eq(scan.contacts.size(), 1)
	assert_eq(scan.contacts[0].id, 2)
	assert_null(server.world.sonar(99))


func test_stale_clients_are_refused() -> void:
	var server := SimServer.new(ScenarioLibrary.load_scenario("first-flight"), 1)
	var c := server.connect_client()
	server.handle(c, Protocol.hello("old", Protocol.PROTOCOL_VERSION + 1))
	var out := server.take_outbox(c)
	assert_eq(out.size(), 1)
	assert_eq(out[0]["type"], Protocol.REFUSED)
	assert_eq(server.player_count(), 0)


func test_a_thirteenth_player_is_refused() -> void:
	var server := SimServer.new(ScenarioLibrary.load_scenario("first-flight"), 1)
	for _i in 12:
		server.handle(server.connect_client(), Protocol.hello("p"))
	var late := server.connect_client()
	server.handle(late, Protocol.hello("late"))
	var out := server.take_outbox(late)
	assert_eq(out.size(), 1)
	assert_eq(out[0]["type"], Protocol.REFUSED)


func test_players_cannot_fly_someone_elses_ship() -> void:
	var server := SimServer.new(ScenarioLibrary.load_scenario("first-flight"), 1)
	var a := server.connect_client()
	var b := server.connect_client()
	server.handle(a, Protocol.hello("a"))
	server.handle(b, Protocol.hello("b"))
	server.handle(b, Protocol.controls(0, 1, 0, Controls.make(0, 0, true)))
	assert_false(server.world.ships[1].seats[0].controls.gas)


func test_players_fly_the_ship_they_pick_if_the_scenario_allows_it() -> void:
	var ships := ScenarioLibrary.ships()
	var server := SimServer.new(ScenarioLibrary.load_scenario("first-flight"), 1, ships)
	var c := server.connect_client()
	server.handle(c, wire(Protocol.hello("p", Protocol.PROTOCOL_VERSION, "phoenix")))
	var welcome: Dictionary = wire(server.take_outbox(c)[0])
	assert_eq(welcome["ship_type"], "phoenix")
	assert_eq(ShipDef.from_dict("phoenix", welcome["ship_def"]).tuning.both_engines, true)
	assert_eq(server.world.ships[1].def.id, "phoenix")
	assert_eq(server.world.snapshots()[0].type, "phoenix")

	var tunnels := SimServer.new(ScenarioLibrary.load_scenario("hollow-core"), 1, ships)
	var d := tunnels.connect_client()
	tunnels.handle(d, Protocol.hello("q", Protocol.PROTOCOL_VERSION, "behemoth"))
	assert_eq(tunnels.world.ships[1].def.id, "pixie", "too big for the tunnels: the first allowed ship")


func test_local_transport_carries_messages_both_ways() -> void:
	var server := SimServer.new(ScenarioLibrary.load_scenario("first-flight"), 1)
	var c := server.connect_client()
	var t := LocalTransport.new(
		func(m: Dictionary) -> void: server.handle(c, m),
		func() -> Array[Dictionary]: return server.take_outbox(c))
	t.send(Protocol.hello("me"))
	var got := t.poll()
	assert_eq(got[0]["type"], Protocol.WELCOME)
	assert_eq(int(got[0]["ship"]), 1)
	t.close()
	assert_eq(server.player_count(), 0, "closing leaves the server")


func test_twelve_bots_fly_for_a_simulated_minute() -> void:
	var server := SimServer.new(ScenarioLibrary.load_scenario("first-flight"), 4)
	var clients: Array[int] = []
	var ships: Array[int] = []
	var latest: Array[Dictionary] = []
	var last_tick: Array[int] = []
	for _i in 12:
		var c := server.connect_client()
		clients.append(c)
		ships.append(0)
		latest.append({})
		last_tick.append(0)
		server.handle(c, wire(Protocol.hello("bot")))
	assert_eq(server.player_count(), 12)

	var goal := server.world.target
	var ground := server.world.terrain
	var floor_h := server.world.scenario.map.water_or_floor()
	var finite := true
	for tick in 60 * SimWorld.TICK_HZ:
		for i in clients.size():
			for raw in server.take_outbox(clients[i]):
				var msg := wire(raw)
				match msg["type"]:
					Protocol.WELCOME:
						ships[i] = int(msg["ship"])
					Protocol.SNAPSHOT:
						var t := int(msg["tick"])
						assert_true(t >= last_tick[i], "snapshots arrive in order")
						last_tick[i] = t
						for sd: Dictionary in msg["ships"]:
							var snap := ShipSnapshot.from_dict(sd)
							finite = finite and snap.position.is_finite() and snap.velocity.is_finite()
							latest[i][snap.id] = snap
					Protocol.REFUSED:
						fail_test("refused: %s" % msg["reason"])
			var me: ShipSnapshot = latest[i].get(ships[i])
			var c := Controls.neutral()
			if me != null:
				c = Bot.steer(me, goal, ground, floor_h, tick, i)
			server.handle(clients[i], wire(Protocol.controls(tick, ships[i], 0, c)))
		server.tick()
	assert_true(finite, "every snapshot value is finite")

	# Final snapshot: every client's view matches the authoritative world.
	for i in clients.size():
		for raw in server.take_outbox(clients[i]):
			var msg := wire(raw)
			if msg["type"] == Protocol.SNAPSHOT:
				for sd: Dictionary in msg["ships"]:
					latest[i][int(sd["id"])] = ShipSnapshot.from_dict(sd)
	var truth := server.world.snapshots()
	assert_eq(truth.size(), 12)
	for i in clients.size():
		for s: ShipSnapshot in truth:
			var seen: ShipSnapshot = latest[i].get(s.id)
			assert_not_null(seen)
			assert_eq(seen.to_dict(), s.to_dict(), "client %d desynced on ship %d" % [i, s.id])
	var moved := 0
	for s: ShipSnapshot in truth:
		if s.position.distance_to(Vector3(0, 0, 800)) > 200.0:
			moved += 1
	assert_gte(moved, 6, "bots actually flew somewhere")


func test_hollow_core_spawn_and_target_are_open_and_joined() -> void:
	var server: SimServer = joined("hollow-core")[0]
	var w := server.world
	var maze := w.scenario.map.maze
	var spawn := w.ships[1].state.position
	var r := w.ships[1].tuning().hull_radius
	assert_true(maze.sphere_contact(spawn, r).is_empty(), "spawn touches rock")
	assert_true(maze.sphere_contact(w.target, r).is_empty(), "target touches rock")
	var start := maze.cell(spawn)
	var goal := maze.cell(w.target)
	var seen := {start: true}
	var queue: Array[Vector3i] = [start]
	var dirs: Array[Vector3i] = [Vector3i(1, 0, 0), Vector3i(-1, 0, 0), Vector3i(0, 1, 0),
		Vector3i(0, -1, 0), Vector3i(0, 0, 1), Vector3i(0, 0, -1)]
	while not queue.is_empty():
		var c: Vector3i = queue.pop_front()
		for d in dirs:
			var n := c + d
			if maze.is_open(n.x, n.y, n.z) and not seen.has(n):
				seen[n] = true
				queue.append(n)
	assert_true(seen.has(goal), "a tunnel leads from the spawn to the target")


func test_hollow_core_grid_fills_the_map() -> void:
	var s := ScenarioLibrary.load_scenario("hollow-core")
	var m := s.map.maze
	assert_eq(Vector3(m.dims) * m.cell_size, s.map.size)


func test_hollow_core_coasting_from_the_spawn_stays_in_the_tunnel() -> void:
	var server: SimServer = joined("hollow-core")[0]
	for _i in 5 * SimWorld.TICK_HZ:
		server.tick()
	var s := server.world.ships[1].state
	assert_false(s.destroyed)
	assert_false(server.world.scenario.map.maze.is_rock(s.position))


func test_hollow_core_sonar_does_not_see_through_rock() -> void:
	var server: SimServer = joined("hollow-core")[0]
	var w := server.world
	var spawn := w.ships[1].state.position
	var near_wall := INF
	for e: Sonar.Echo in w.sonar(1).echoes:
		if e.surface == Sonar.Surface.WALL:
			near_wall = minf(near_wall, e.position.distance_to(spawn))
	assert_lt(near_wall, 30.0)
	var maze := w.scenario.map.maze
	var here := spawn + Vector3(80, 0, 0)
	var behind := here + Vector3(0, 0, 80)
	assert_true(not maze.is_rock(here) and not maze.is_rock(behind))
	assert_true(maze.is_rock(here + Vector3(0, 0, 40)))
	assert_false(Sonar.line_of_sight(w.scenario.map, w.terrain, here, behind))
