class_name Bot
extends RefCounted
## Scripted pilots. For now they exercise the server in tests; real enemy
## bots come later and will send the same per-seat controls as players.
## Like a player, a bot only moves the crosshair and sets the speed; the
## flight model's autopilot flies the ship.

## Height the bot tries to keep above the highest ground ahead, metres.
const CLEARANCE: float = 70.0
## Bots don't push into the jittery zone near top speed.
const CRUISE_SPEED: float = 55.0


## Fly toward `goal` over `ground` (heights already raised to any water),
## with a personal wobble so a dozen bots don't fly in formation.
static func steer(ship: ShipSnapshot, goal: Vector3, ground: Ground, floor_h: float, tick: int,
		personality: int) -> Controls:
	var pos := ship.position

	# Look along the way to the goal for the highest ground.
	var flat := Vector3(goal.x - pos.x, 0.0, goal.z - pos.z)
	var dist := flat.length()
	var heading := flat.normalized() if dist > 1e-6 else Vector3.FORWARD
	var highest := maxf(ground.height(pos.x, pos.z), floor_h)
	for i in range(1, 9):
		var p := pos + heading * minf(i * 40.0, dist)
		highest = maxf(highest, maxf(ground.height(p.x, p.z), floor_h))
	var want_y := maxf(goal.y, highest + 20.0) if dist < 250.0 else highest + CLEARANCE

	# Aim at a point ahead on the way, at the wanted height.
	var ahead := minf(dist, 200.0) if dist > 1.0 else 1.0
	var want_pitch := atan2(clampf(want_y - pos.y, -150.0, 150.0), maxf(ahead, 60.0))
	var want_yaw := atan2(-heading.x, -heading.z) + sin(tick / 150.0 + personality) * 0.08
	var yaw_err := wrapf(want_yaw - ship.aim_yaw, -PI, PI)
	var pitch_err := want_pitch - ship.aim_pitch
	# Controls.yaw turns the crosshair right, which lowers aim_yaw.
	var yaw := clampf(-yaw_err * 3.0, -1.0, 1.0)
	var pitch := clampf(pitch_err * 3.0, -1.0, 1.0)

	var cruise := minf(CRUISE_SPEED, dist * 0.5 + 10.0)
	var gas := ship.speed_cmd < cruise
	var brake := ship.speed_cmd > cruise + 10.0
	return Controls.make(pitch, yaw, gas, brake)
