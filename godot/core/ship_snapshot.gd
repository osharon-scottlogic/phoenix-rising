class_name ShipSnapshot
extends RefCounted
## One ship as the server reports it to clients.

var id: int = 0
## The ship type's id (data/ships/<type>.json), e.g. "phoenix".
var type: String = ""
var position: Vector3 = Vector3.ZERO
var velocity: Vector3 = Vector3.ZERO
var rotation: Quaternion = Quaternion.IDENTITY
## Crosshair heading and pitch, radians (ShipState.aim_yaw, aim_pitch).
var aim_yaw: float = 0.0
var aim_pitch: float = 0.0
## The speed the pilot has chosen, m/s.
var speed_cmd: float = 0.0
## ShipState.Drive.
var engine: int = ShipState.Drive.LIFT
## Changing over from one engine to the other.
var switching: bool = false
## 0..1
var fuel: float = 1.0
## 0..1, shown as shield.
var health: float = 1.0
var drifting: bool = false
## Seconds until drift can be used again.
var drift_cooldown: float = 0.0
var underwater: bool = false
var destroyed: bool = false
## World-space acceleration from engine 1 (lift) on the last tick, m/s².
var lift: Vector3 = Vector3.ZERO
## World-space acceleration from engine 2 (forward) on the last tick, m/s².
var push: Vector3 = Vector3.ZERO


## Both engines together, m/s².
func thrust() -> Vector3:
	return lift + push


## The crosshair's frame: -Z toward the crosshair.
func aim_basis() -> Basis:
	return ShipState.aim_basis_of(aim_yaw, aim_pitch)


func to_dict() -> Dictionary:
	return {
		"id": id,
		"type": type,
		"position": Protocol.vec_to_array(position),
		"velocity": Protocol.vec_to_array(velocity),
		"rotation": Protocol.quat_to_array(rotation),
		"aim": [aim_yaw, aim_pitch],
		"speed_cmd": speed_cmd,
		"engine": engine,
		"switching": switching,
		"fuel": fuel,
		"health": health,
		"drifting": drifting,
		"drift_cooldown": drift_cooldown,
		"underwater": underwater,
		"destroyed": destroyed,
		"lift": Protocol.vec_to_array(lift),
		"push": Protocol.vec_to_array(push),
	}


static func from_dict(d: Dictionary) -> ShipSnapshot:
	var s := ShipSnapshot.new()
	s.id = int(d.get("id", 0))
	s.type = str(d.get("type", ""))
	s.position = Protocol.array_to_vec(d.get("position"))
	s.velocity = Protocol.array_to_vec(d.get("velocity"))
	s.rotation = Protocol.array_to_quat(d.get("rotation"))
	var aim: Variant = d.get("aim")
	if aim is Array and (aim as Array).size() == 2:
		var a: Array = aim
		s.aim_yaw = float(a[0])
		s.aim_pitch = float(a[1])
	s.speed_cmd = float(d.get("speed_cmd", 0.0))
	s.engine = clampi(int(d.get("engine", 0)), 0, ShipState.Drive.size() - 1)
	s.switching = d.get("switching", false) == true
	s.fuel = float(d.get("fuel", 0.0))
	s.health = float(d.get("health", 0.0))
	s.drifting = d.get("drifting", false) == true
	s.drift_cooldown = float(d.get("drift_cooldown", 0.0))
	s.underwater = d.get("underwater", false) == true
	s.destroyed = d.get("destroyed", false) == true
	s.lift = Protocol.array_to_vec(d.get("lift"))
	s.push = Protocol.array_to_vec(d.get("push"))
	return s


## The state a client predicts from: the flight model's view of this ship.
func to_state(tuning: Tuning) -> ShipState:
	var s := ShipState.new()
	s.position = position
	s.orientation = rotation
	s.velocity = velocity
	s.aim_yaw = aim_yaw
	s.aim_pitch = aim_pitch
	s.speed_cmd = speed_cmd
	s.engine = engine as ShipState.Drive
	s.fuel = fuel * tuning.fuel_capacity
	s.health = health
	s.drift_active = drifting
	s.drift_cooldown = drift_cooldown
	s.underwater = underwater
	s.destroyed = destroyed
	return s
