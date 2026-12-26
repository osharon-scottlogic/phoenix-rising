extends GutTest
## Ported from crates/terrain-gen and crates/flight-model/src/maze.rs.


func terrain(s: int) -> Terrain:
	return Terrain.new(TerrainParams.make(s, 8.0, 300.0, 900.0))


func test_blocks_are_deterministic_for_a_seed() -> void:
	assert_eq(terrain(42).block(96, -64, 32), terrain(42).block(96, -64, 32))


func test_different_seeds_give_different_ground() -> void:
	assert_ne(terrain(1).block(0, 0, 16), terrain(2).block(0, 0, 16))


func test_neighbouring_blocks_share_their_edge() -> void:
	var t := terrain(9)
	var left := t.block(0, 0, 16)
	var right := t.block(16, 0, 16)
	for iz in 17:
		assert_eq(left[iz * 17 + 16], right[iz * 17])


func test_height_matches_samples_on_grid_points() -> void:
	var t := terrain(5)
	for p: Vector2i in [Vector2i(0, 0), Vector2i(3, 7), Vector2i(-4, 11)]:
		assert_almost_eq(t.height(p.x * 8.0, p.y * 8.0), t.sample(p.x, p.y), 1e-6)


func test_heights_stay_within_amplitude() -> void:
	var heights := terrain(77).block(-64, 128, 64)
	for h in heights:
		assert_true(h >= 0.0 and h <= 300.0, str(h))


func test_ground_has_real_relief() -> void:
	var heights := terrain(77).block(-64, 128, 64)
	var lo := INF
	var hi := -INF
	for h in heights:
		lo = minf(lo, h)
		hi = maxf(hi, h)
	assert_gt(hi - lo, 20.0)


func test_normals_point_up() -> void:
	var t := terrain(3)
	for i in 50:
		var n := t.normal(i * 13.7, i * -5.3)
		assert_gt(n.y, 0.0)
		assert_almost_eq(n.length(), 1.0, 1e-5)


func test_hash_matches_splitmix_reference() -> void:
	# Reference values computed with u64 arithmetic in Python.
	assert_eq(Terrain._hash(0, 0, 0), 0)
	assert_eq(Terrain._shr(-1, 60), 15)


## A 3 x 1 x 3 grid with one open cell in the middle, cells 10 m.
func room() -> Maze:
	var m := Maze.make(10.0, [["###", "#.#", "###"]])
	m.origin = Vector3(-15, 0, -15)
	return m


func test_rock_and_open_cells() -> void:
	var g := room()
	assert_false(g.is_rock(Vector3(0, 5, 0)))
	assert_true(g.is_rock(Vector3(8, 5, 0)))
	assert_true(g.is_rock(Vector3(0, 12, 0)), "above the grid is rock")
	assert_true(g.is_rock(Vector3(0, -1, 0)), "below the grid is rock")
	assert_eq(g.centre(Vector3i(1, 0, 1)), Vector3(0, 5, 0))


func test_free_in_the_middle_touching_near_a_wall() -> void:
	var g := room()
	assert_true(g.sphere_contact(Vector3(0, 5, 0), 3.0).is_empty())
	var c := g.sphere_contact(Vector3(3, 5, 0), 3.0)
	assert_true((c[0] as Vector3).is_equal_approx(Vector3.LEFT))
	assert_almost_eq(float(c[1]), 1.0, 1e-5)
	var floor_hit := g.sphere_contact(Vector3(0, 1, 0), 3.0)
	assert_true((floor_hit[0] as Vector3).is_equal_approx(Vector3.UP), "floor pushes up")


func test_centre_inside_rock_leaves_by_the_nearest_face() -> void:
	var c := room().sphere_contact(Vector3(6, 5, 0), 3.0)
	assert_true((c[0] as Vector3).is_equal_approx(Vector3.LEFT))
	assert_almost_eq(float(c[1]), 4.0, 1e-5)
