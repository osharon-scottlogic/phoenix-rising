extends GutTest
## The instrument spheres' pure helpers: the display frame and echo joining.


func test_frame_turns_heading_into_the_screen() -> void:
	# Flying east, pitched up a little and rolled: east shows as forward.
	var ship := Quaternion(Vector3.UP, -PI / 2.0) * Quaternion(Vector3.RIGHT, 0.3) \
		* Quaternion(Vector3.FORWARD, 0.5)
	var frame := Instruments.frame_of(ship)
	assert_almost_eq(frame * Vector3.RIGHT, Vector3.FORWARD, Vector3.ONE * 1e-4)
	# Up stays up, whatever the pitch and roll.
	assert_almost_eq(frame * Vector3.UP, Vector3.UP, Vector3.ONE * 1e-4)


func test_frame_with_the_nose_straight_up_uses_the_belly() -> void:
	# Nose up, belly facing north (-z after pitching up from level north).
	var ship := Quaternion(Vector3.RIGHT, PI / 2.0)
	var frame := Instruments.frame_of(ship)
	assert_almost_eq(frame * Vector3.UP, Vector3.UP, Vector3.ONE * 1e-4)
	assert_almost_eq(frame * Vector3.FORWARD, Vector3.FORWARD, Vector3.ONE * 1e-4)


func test_echoes_join_only_on_the_same_face() -> void:
	# Two points on a floor.
	assert_true(Instruments.same_face(Vector3(0, -0.2, 0), Vector3.UP, Vector3(0.1, -0.2, 0), Vector3.UP))
	# Floor and wall meeting in a corner.
	assert_false(Instruments.same_face(Vector3(0.2, -0.2, 0), Vector3.UP,
		Vector3(0.2, -0.1, 0), Vector3.LEFT))
	# Two parallel walls at different depths.
	assert_false(Instruments.same_face(Vector3(0.2, 0, 0), Vector3.LEFT,
		Vector3(0.6, 0, 0.05), Vector3.LEFT))


func test_echoes_fade_towards_the_edge_of_the_range() -> void:
	var near := Instruments.echo_colour(Sonar.Surface.GROUND, 0.1, Vector3.UP)
	var far := Instruments.echo_colour(Sonar.Surface.GROUND, 0.95, Vector3.UP)
	assert_gt(near.a, far.a)
