class_name Controls
extends RefCounted
## Per-tick input for one seat. Made by the client's input script, consumed by
## the authoritative simulation.

## Crosshair up (+1) / down (-1). The autopilot turns the ship to follow.
var pitch: float = 0.0
## Crosshair right (+1) / left (-1).
var yaw: float = 0.0
## Gas and brake are separate on purpose: both held means drift.
var gas: bool = false
var brake: bool = false
var fire: bool = false
var switch_weapon: bool = false


static func make(p_pitch: float = 0.0, p_yaw: float = 0.0, p_gas: bool = false,
		p_brake: bool = false) -> Controls:
	var c := Controls.new()
	c.pitch = p_pitch
	c.yaw = p_yaw
	c.gas = p_gas
	c.brake = p_brake
	return c


static func neutral() -> Controls:
	return Controls.new()


## Clamp analog axes into range and replace non-finite values, so a
## misbehaving client cannot push the simulation outside its envelope.
func sanitised() -> Controls:
	var c := copy()
	c.pitch = _clean(pitch)
	c.yaw = _clean(yaw)
	return c


func copy() -> Controls:
	var c := Controls.new()
	c.pitch = pitch
	c.yaw = yaw
	c.gas = gas
	c.brake = brake
	c.fire = fire
	c.switch_weapon = switch_weapon
	return c


func equals(o: Controls) -> bool:
	return pitch == o.pitch and yaw == o.yaw and gas == o.gas and brake == o.brake \
		and fire == o.fire and switch_weapon == o.switch_weapon


func to_dict() -> Dictionary:
	return {"pitch": pitch, "yaw": yaw, "gas": gas, "brake": brake, "fire": fire,
		"switch_weapon": switch_weapon}


static func from_dict(d: Variant) -> Controls:
	var c := Controls.new()
	if not d is Dictionary:
		return c
	var dict: Dictionary = d
	c.pitch = _num(dict.get("pitch", 0.0))
	c.yaw = _num(dict.get("yaw", 0.0))
	c.gas = dict.get("gas", false) == true
	c.brake = dict.get("brake", false) == true
	c.fire = dict.get("fire", false) == true
	c.switch_weapon = dict.get("switch_weapon", false) == true
	return c


static func _num(v: Variant) -> float:
	if v is float or v is int:
		return float(v)
	return 0.0


static func _clean(v: float) -> float:
	if is_nan(v) or is_inf(v):
		return 0.0
	return clampf(v, -1.0, 1.0)
