class_name Bot
extends RefCounted
## Scripted pilots. For now they exercise the server in tests; real enemy
## bots come later and will send the same per-seat controls as players.

## Height the bot tries to keep above the highest ground ahead, metres.
const CLEARANCE: float = 70.0
## Bots don't push into the jittery zone near top speed.
const CRUISE_SPEED: float = 55.0


## Fly toward `goal` over `ground` (heights already raised to any water),
## with a personal wobble so a dozen bots don't fly in formation.
static func steer(ship: ShipSnapshot, goal: Vector3, ground: Ground, floor_h: float, tick: int,
		personality: int) -> Controls:
	var pos := ship.position
	var vel := ship.velocity
	var rot := ship.rotation
	var fwd := rot * Vector3.FORWARD
	var right := rot * Vector3.RIGHT
	var up := rot * Vector3.UP

	# Look along the way to the goal for the highest ground.
	var flat := Vector3(goal.x - pos.x, 0.0, goal.z - pos.z)
	var dist := flat.length()
	var heading := flat.normalized() if dist > 1e-6 else Vector3.ZERO
	var highest := maxf(ground.height(pos.x, pos.z), floor_h)
	for i in range(1, 9):
		var p := pos + heading * minf(i * 40.0, dist)
		highest = maxf(highest, maxf(ground.height(p.x, p.z), floor_h))
	var want_y := maxf(goal.y, highest + 20.0) if dist < 250.0 else highest + CLEARANCE

	# Vertical: aim for a climb rate that closes the height gap, and set the
	# nose angle to get it (thrust has to hold the ship up).
	var want_vy := clampf((want_y - pos.y) * 0.5, -8.0, 12.0)
	var want_fwd_y := clampf(0.2 + (want_vy - vel.y) * 0.04, -0.35, 0.8)

	# Horizontal: bank toward the goal, then pull.
	var flat_fwd := Vector3(fwd.x, 0.0, fwd.z)
	flat_fwd = flat_fwd.normalized() if flat_fwd.length() > 1e-6 else Vector3.ZERO
	var cross := flat_fwd.x * heading.z - flat_fwd.z * heading.x
	var err := atan2(cross, flat_fwd.dot(heading))
	var wobble := sin(tick / 150.0 + personality) * 0.1
	var want_bank := clampf(err * 1.2 + wobble, -0.7, 0.7)
	var bank := asin(clampf(-right.y, -1.0, 1.0))
	var roll := clampf((want_bank - bank) * 3.0, -1.0, 1.0)
	# Pull harder the further off course, once the bank is in.
	var turn := minf(absf(err), 1.0) * minf(absf(bank) / 0.7, 1.0) * 1.2
	var pitch := clampf((want_fwd_y - fwd.y) * 4.0 * maxf(up.y, 0.2) + turn, -1.0, 1.0)

	var speed := vel.length()
	var along := vel.dot(fwd)
	# Thrust is the only thing holding the ship up, so gas whenever it's
	# sinking faster than wanted, not just when it's slow.
	var gas := vel.y < want_vy or along < CRUISE_SPEED
	var brake := not gas and speed > CRUISE_SPEED + 15.0
	return Controls.make(pitch, roll, gas, brake)
