class_name ShipState
extends RefCounted
## One ship's flight state (GAME_MECHANICS.md section 4).
##
## The pilot steers the crosshair (`aim_yaw`, `aim_pitch`) and sets a speed
## (`speed_cmd`). The flight model's autopilot turns the hull (`orientation`)
## so the active engine pushes the ship toward that velocity. Motion is real
## momentum: `velocity` changes only through thrust, gravity, drag and
## collisions.
##
## Axes: +Y up, the nose along local -Z, the right wing along local +X.

## Which engine is driving the ship (named Drive because Engine is a Godot
## singleton).
enum Drive {
	## Engine 1: thrust along the hull's up axis, like a helicopter.
	LIFT,
	## Engine 2: thrust along the nose, like an aeroplane (on the Phoenix,
	## engine 1 keeps lifting as well).
	FORWARD,
	## Engine 2 turned to face the motion after a hard brake at speed.
	FLIP,
}

var position: Vector3 = Vector3.ZERO
## World-space velocity, m/s.
var velocity: Vector3 = Vector3.ZERO
var orientation: Quaternion = Quaternion.IDENTITY
## Crosshair heading, radians about +Y. 0 faces -Z (north); positive turns
## left (toward -X), like a rotation about +Y.
var aim_yaw: float = 0.0
## Crosshair pitch, radians. Positive is up.
var aim_pitch: float = 0.0
## The speed the pilot has chosen toward the crosshair, m/s. Negative backs
## up (engine 1 only).
var speed_cmd: float = 0.0
var engine: Drive = Drive.LIFT
## Seconds left of changing over from one engine to the other (no thrust).
var switch_timer: float = 0.0
## Litres.
var fuel: float = 0.0
## 0..1, shown as shield.
var health: float = 1.0
var drift_active: bool = false
## Seconds until drift can start again.
var drift_cooldown: float = 0.0
var underwater: bool = false
var destroyed: bool = false
## Seed for speed jitter. Part of the state so step() stays pure.
var rng: int = 1


## A ship at rest at `p_position`, facing and aiming along `heading_rad`
## (0 faces north, -Z; positive turns east).
static func make(p_position: Vector3, heading_rad: float, tuning: Tuning, p_rng: int) -> ShipState:
	var s := ShipState.new()
	s.position = p_position
	s.orientation = Quaternion(Vector3.UP, -heading_rad)
	s.aim_yaw = -heading_rad
	s.fuel = tuning.fuel_capacity
	s.rng = p_rng | 1
	return s


## Start moving along the nose at `speed`, on the engine that suits it.
func launch(speed: float, tuning: Tuning) -> void:
	velocity = forward() * speed
	speed_cmd = speed
	engine = Drive.FORWARD if speed >= tuning.forward_min_speed else Drive.LIFT
	switch_timer = 0.0


func copy() -> ShipState:
	var s := ShipState.new()
	s.position = position
	s.velocity = velocity
	s.orientation = orientation
	s.aim_yaw = aim_yaw
	s.aim_pitch = aim_pitch
	s.speed_cmd = speed_cmd
	s.engine = engine
	s.switch_timer = switch_timer
	s.fuel = fuel
	s.health = health
	s.drift_active = drift_active
	s.drift_cooldown = drift_cooldown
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


## Unit vector toward the crosshair.
func aim() -> Vector3:
	return aim_basis() * Vector3.FORWARD


## The crosshair's frame: -Z toward the crosshair, +Y as close to up as the
## aim allows. The chase camera uses it.
func aim_basis() -> Basis:
	return aim_basis_of(aim_yaw, aim_pitch)


static func aim_basis_of(yaw: float, pitch: float) -> Basis:
	return Basis(Vector3.UP, yaw) * Basis(Vector3.RIGHT, pitch)


## Unit vector toward the crosshair's heading, level with the horizon.
func aim_heading() -> Vector3:
	return Basis(Vector3.UP, aim_yaw) * Vector3.FORWARD


## Signed speed toward the crosshair.
func aim_speed() -> float:
	return velocity.dot(aim())


## Signed speed along the nose.
func forward_speed() -> float:
	return velocity.dot(forward())
