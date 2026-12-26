class_name ShipSnapshot
extends RefCounted
## One ship as the server reports it to clients.

var id: int = 0
var position: Vector3 = Vector3.ZERO
var velocity: Vector3 = Vector3.ZERO
var rotation: Quaternion = Quaternion.IDENTITY
## 0..1
var fuel: float = 1.0
## 0..1, shown as shield.
var health: float = 1.0
var drifting: bool = false
## Seconds until drift can be used again.
var drift_cooldown: float = 0.0
var underwater: bool = false
var destroyed: bool = false
## World-space engine acceleration on the last tick, m/s².
var thrust: Vector3 = Vector3.ZERO


func to_dict() -> Dictionary:
	return {
		"id": id,
		"position": Protocol.vec_to_array(position),
		"velocity": Protocol.vec_to_array(velocity),
		"rotation": Protocol.quat_to_array(rotation),
		"fuel": fuel,
		"health": health,
		"drifting": drifting,
		"drift_cooldown": drift_cooldown,
		"underwater": underwater,
		"destroyed": destroyed,
		"thrust": Protocol.vec_to_array(thrust),
	}


static func from_dict(d: Dictionary) -> ShipSnapshot:
	var s := ShipSnapshot.new()
	s.id = int(d.get("id", 0))
	s.position = Protocol.array_to_vec(d.get("position"))
	s.velocity = Protocol.array_to_vec(d.get("velocity"))
	s.rotation = Protocol.array_to_quat(d.get("rotation"))
	s.fuel = float(d.get("fuel", 0.0))
	s.health = float(d.get("health", 0.0))
	s.drifting = d.get("drifting", false) == true
	s.drift_cooldown = float(d.get("drift_cooldown", 0.0))
	s.underwater = d.get("underwater", false) == true
	s.destroyed = d.get("destroyed", false) == true
	s.thrust = Protocol.array_to_vec(d.get("thrust"))
	return s


## The state a client predicts from: the flight model's view of this ship.
func to_state(tuning: Tuning) -> ShipState:
	var s := ShipState.new()
	s.position = position
	s.orientation = rotation
	s.set_velocity(velocity)
	s.fuel = fuel * tuning.fuel_capacity
	s.health = health
	s.drift_active = drifting
	s.drift_cooldown = drift_cooldown
	s.underwater = underwater
	s.destroyed = destroyed
	return s
