extends GutTest
## Ported from crates/sim/src/sonar.rs.


class Ridge:
	extends Ground
	## Flat ground at 0 with a 100 m high wall-like ridge across x = 50..60.
	func height(x: float, _z: float) -> float:
		return 100.0 if x >= 50.0 and x < 60.0 else 0.0


func make_map(water: bool = false, water_h: float = 0.0) -> MapDef:
	var m := MapDef.new()
	m.size = Vector3(2000, 600, 2000)
	m.gravity = 1.0
	m.has_water = water
	m.water_height = water_h
	m.terrain = TerrainParams.make(0, 8.0, 0.0, 100.0)
	return m


func ship(id: int, p: Vector3) -> Sonar.Contact:
	return Sonar.Contact.new(Sonar.ContactKind.SHIP, id, p)


func ids(s: Sonar.Scan) -> Array[int]:
	var out: Array[int] = []
	for c: Sonar.Contact in s.contacts:
		out.append(c.id)
	return out


func test_range_is_ten_ship_lengths() -> void:
	var t := Tuning.new()
	assert_eq(Sonar.range_of(t), t.length * 10.0)


func test_sees_ships_in_range_only() -> void:
	var objs: Array[Sonar.Contact] = [ship(2, Vector3(0, 50, -100)), ship(3, Vector3(0, 50, -130))]
	var s := Sonar.scan(make_map(), Ground.flat(0), Vector3(0, 50, 0), 120, objs)
	assert_eq(ids(s), [2] as Array[int])


func test_cannot_see_past_a_ridge() -> void:
	var objs: Array[Sonar.Contact] = [ship(2, Vector3(100, 20, 0)), ship(3, Vector3(40, 20, 0))]
	var s := Sonar.scan(make_map(), Ridge.new(), Vector3(0, 20, 0), 120, objs)
	assert_eq(ids(s), [3] as Array[int], "the ship behind the ridge is hidden")
	var near_face := false
	for e: Sonar.Echo in s.echoes:
		if e.surface == Sonar.Surface.GROUND and absf(e.position.x - 50.0) < 0.5:
			near_face = true
		assert_lt(e.position.x, 50.5, "nothing echoes beyond the ridge")
	assert_true(near_face)


func test_cannot_see_past_the_map_wall() -> void:
	var s := Sonar.scan(make_map(), Ground.flat(0), Vector3(950, 300, 0), 120, [])
	var walls := 0
	for e: Sonar.Echo in s.echoes:
		if e.surface == Sonar.Surface.WALL:
			walls += 1
			assert_almost_eq(e.position.x, 1000.0, 0.5)
		assert_lte(e.position.x, 1000.0)
	assert_gt(walls, 0)


func test_ground_echoes_lie_on_the_ground_within_range() -> void:
	var me := Vector3(0, 30, 0)
	var s := Sonar.scan(make_map(), Ground.flat(0), me, 120, [])
	var n := 0
	for e: Sonar.Echo in s.echoes:
		if e.surface == Sonar.Surface.GROUND:
			n += 1
			assert_lt(absf(e.position.y), 0.1)
			assert_lte(e.position.distance_to(me), 120.0 + 1e-3)
	assert_gt(n, Sonar.RAYS / 3)


func test_echoes_carry_the_normal_of_the_face_they_hit() -> void:
	var s := Sonar.scan(make_map(), Ground.flat(0), Vector3(950, 50, 0), 120, [])
	for e: Sonar.Echo in s.echoes:
		var want := Vector3.UP if e.surface == Sonar.Surface.GROUND else Vector3.LEFT
		assert_true(e.surface == Sonar.Surface.GROUND or e.surface == Sonar.Surface.WALL)
		assert_true(e.normal.is_equal_approx(want), str(e.normal))


func test_maze_echoes_know_which_tunnel_face_they_hit() -> void:
	var m := make_map()
	m.size = Vector3(120, 120, 120)
	var rock := ["###", "###", "###"]
	m.maze = Maze.make(40.0, [rock, ["###", "#.#", "###"], rock])
	m.maze.place(m.size)
	var centre := Vector3(0, 60, 0)
	var s := Sonar.scan(m, Ground.flat(-1000), centre, 120, [])
	assert_eq(s.echoes.size(), Sonar.RAYS, "every ray hits the room")
	for e: Sonar.Echo in s.echoes:
		var to_centre := centre - e.position
		assert_gt(e.normal.dot(to_centre), 0.0)
		assert_almost_eq(e.normal.abs()[e.normal.abs().max_axis_index()], 1.0, 1e-5)
		assert_almost_eq(e.normal.dot(to_centre), 20.0, 0.1)


func test_every_ray_has_a_few_neighbours() -> void:
	var n := Sonar.ray_neighbours()
	var degree: Array[int] = []
	degree.resize(Sonar.RAYS)
	degree.fill(0)
	for i in n.size():
		for j in n[i]:
			assert_gt(j, i)
			degree[i] += 1
			degree[j] += 1
	for d in degree:
		assert_true(d >= 4 and d <= 10, str(d))


func test_water_surface_echoes_but_does_not_block() -> void:
	var objs: Array[Sonar.Contact] = [ship(2, Vector3(0, 5, -20))]
	var s := Sonar.scan(make_map(true, 10), Ground.flat(0), Vector3(0, 30, 0), 120, objs)
	assert_eq(s.contacts.size(), 1, "a submerged ship is still seen")
	var water := false
	var ground := false
	for e: Sonar.Echo in s.echoes:
		water = water or e.surface == Sonar.Surface.WATER
		ground = ground or e.surface == Sonar.Surface.GROUND
	assert_true(water and ground)
