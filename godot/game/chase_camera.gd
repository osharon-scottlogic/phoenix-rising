class_name ChaseCamera
extends Camera3D
## Behind and above the ship, looking along the crosshair, so the crosshair
## stays in the centre of the screen while the ship swings round to follow it
## (GAME_MECHANICS.md section 4). The boom grows with the ship. In tunnels it
## shortens so the camera never ends up inside the rock. Hits shake it
## briefly.

const BEHIND: float = 24.0
const ABOVE: float = 7.0
const OFFSET: Vector3 = Vector3(0, ABOVE, BEHIND)
## The ship length the offset suits (the Pixie), metres.
const BASE_LENGTH: float = 8.0

var maze: Maze
## The followed ship's length, metres.
var ship_length: float = BASE_LENGTH
var _shake: float = 0.0


func _ready() -> void:
	fov = 70.0
	near = 0.1
	far = 20000.0


## Place behind the ship, looking along the crosshair frame `aim`. Called
## every fixed tick after the ship moves.
func follow(ship: Vector3, aim: Basis) -> void:
	var boom := aim * OFFSET * maxf(ship_length / BASE_LENGTH, 1.0)
	var reach := 1.0
	if maze != null:
		reach = _clear_boom(ship, boom)
	global_transform = Transform3D(aim, ship + boom * reach)


func shake(amount: float) -> void:
	_shake = maxf(_shake, minf(amount * 4.0, 1.0))


func _process(delta: float) -> void:
	_shake = maxf(_shake - delta * 2.5, 0.0)
	var t := Time.get_ticks_msec() / 1000.0
	h_offset = sin(t * 53.0) * _shake * 0.4
	v_offset = cos(t * 71.0) * _shake * 0.4


func _clear_boom(ship: Vector3, boom: Vector3) -> float:
	const STEP := 0.5
	const MARGIN := 1.5
	var len := boom.length()
	var steps := int(ceil(len / STEP))
	for i in range(1, steps + 1):
		var t := minf(i * STEP, len)
		if maze.is_rock(ship + boom * (t / len)):
			return maxf((t - STEP - MARGIN) / len, 0.0)
	return 1.0
