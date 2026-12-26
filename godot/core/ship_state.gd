class_name ShipState
extends RefCounted
## One ship's flight state.
##
## Velocity has two parts:
## - `speed`: metres per second along the nose. Gas and brake change it.
##   Because it is measured along the nose, turning the nose turns this motion
##   ("velocity follows the nose") and coasting keeps it ("speed is kept").
## - `free`: world-space velocity that does not turn with the nose. Outside a
##   drift it is vertical only: gravity and the up or down part of a bounce.
##   A drift moves all motion here so the trajectory holds while the nose turns.
##
## Axes: +Y up, the nose along local -Z, the right wing along local +X.

var position: Vector3 = Vector3.ZERO
## Speed along the nose, m/s (negative when reversing).
var speed: float = 0.0
var free: Vector3 = Vector3.ZERO
var orientation: Quaternion = Quaternion.IDENTITY
## Litres.
var fuel: float = 0.0
## 0..1, shown as shield.
var health: float = 1.0
var drift_active: bool = false
## Seconds until drift can start again.
var drift_cooldown: float = 0.0
## Seconds left of turning velocity back to the nose.
var drift_blend: float = 0.0
var underwater: bool = false
var destroyed: bool = false
## Seed for speed jitter. Part of the state so step() stays pure.
var rng: int = 1


static func make(p_position: Vector3, heading_rad: float, tuning: Tuning, p_rng: int) -> ShipState:
	var s := ShipState.new()
	s.position = p_position
	s.orientation = Quaternion(Vector3.UP, -heading_rad)
	s.fuel = tuning.fuel_capacity
	s.rng = p_rng | 1
	return s


func copy() -> ShipState:
	var s := ShipState.new()
	s.position = position
	s.speed = speed
	s.free = free
	s.orientation = orientation
	s.fuel = fuel
	s.health = health
	s.drift_active = drift_active
	s.drift_cooldown = drift_cooldown
	s.drift_blend = drift_blend
	s.underwater = underwater
	s.destroyed = destroyed
	s.rng = rng
	return s


func forward() -> Vector3:
	return orientation * Vector3.FORWARD


func up() -> Vector3:
	return orientation * Vector3.UP


func right() -> Vector3:
	return orientation * Vector3.RIGHT


## Total velocity in world space.
func velocity() -> Vector3:
	return forward() * speed + free


## Set the total velocity: the part along the nose becomes `speed`, the rest
## `free`.
func set_velocity(v: Vector3) -> void:
	var fwd := forward()
	speed = v.dot(fwd)
	free = v - fwd * speed


## True while drifting or blending back afterwards: the only times motion may
## point sideways from the nose.
func sideways_allowed() -> bool:
	return drift_active or drift_blend > 0.0


## Set the total velocity without any sideways slide: the result moves only
## along the nose plus straight up or down. The vertical part of `v` is kept,
## the horizontal part only as far as it lies along the nose's heading.
func set_velocity_on_nose(v: Vector3) -> void:
	var fwd := forward()
	var h := Vector3(fwd.x, 0.0, fwd.z)
	var h_len := h.length()
	var along := 0.0
	if h_len > 1e-6:
		# Capped so a near-vertical nose can't turn a nudge into a rocket.
		var lim := v.length()
		along = clampf(v.dot(h / h_len) / h_len, -lim, lim)
	speed = along
	free = Vector3(0.0, v.y - fwd.y * along, 0.0)


## Signed speed along the nose of the total velocity.
func forward_speed() -> float:
	return velocity().dot(forward())
