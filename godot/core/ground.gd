class_name Ground
extends RefCounted
## The ground under a ship. The flight model and sonar only see this, so they
## don't depend on how terrain is made. The base class is flat ground at
## `level`, handy for tests.

var level: float = 0.0


static func flat(h: float) -> Ground:
	var g := Ground.new()
	g.level = h
	return g


func height(_x: float, _z: float) -> float:
	return level


## Upward unit normal.
func normal(_x: float, _z: float) -> Vector3:
	return Vector3.UP
