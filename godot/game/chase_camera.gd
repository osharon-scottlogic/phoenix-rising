class_name ChaseCamera
extends Camera3D
## Rigidly locked behind and above the ship, looking a little ahead of its
## nose (ported from the Bevy chase camera). In tunnels the boom shortens so
## the camera never ends up inside the rock. Hits shake it briefly.

const BEHIND: float = 24.0
const ABOVE: float = 7.0
const LOOK_AHEAD: float = 30.0
const OFFSET: Vector3 = Vector3(0, ABOVE, BEHIND)

var maze: Maze
var _shake: float = 0.0
var _tilt: Basis


func _ready() -> void:
	fov = 70.0
	near = 0.1
	far = 20000.0
	var look := Vector3(0, 0, -LOOK_AHEAD) - OFFSET
	_tilt = Basis.looking_at(look, Vector3.UP)


## Place behind the ship. Called every fixed tick after the ship moves.
func follow(ship: Transform3D) -> void:
	var boom := ship.basis * OFFSET
	var reach := 1.0
	if maze != null:
		reach = _clear_boom(ship.origin, boom)
	global_transform = Transform3D(ship.basis * _tilt, ship.origin + boom * reach)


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
