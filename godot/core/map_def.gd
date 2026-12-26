class_name MapDef
extends RefCounted
## A map: playable volume, edges, gravity, water, terrain and an optional maze.

## Playable volume in metres: x and z are centred on 0, y runs from 0 up to
## `size.y`, which is the ceiling.
var size: Vector3 = Vector3(2000, 600, 2000)
## Only "wall" for now.
var edge: String = "wall"
## 0 is pure space, 1 is full gravity.
var gravity: float = 1.0
var has_water: bool = false
## World height of the water surface, metres.
var water_height: float = 0.0
## 0..1, damage per second while submerged (scaled by the flight model).
var water_acidity: float = 0.0
## 0..1, how far you can see into the water. Visual only.
var water_transparency: float = 0.5
var terrain: TerrainParams = TerrainParams.new()
## Tunnels through solid rock filling the whole map, or null.
var maze: Maze = null


static func from_dict(d: Dictionary) -> MapDef:
	var m := MapDef.new()
	var sz: Variant = d.get("size")
	if not (sz is Array and (sz as Array).size() == 3):
		return null
	var a: Array = sz
	m.size = Vector3(float(a[0]), float(a[1]), float(a[2]))
	m.edge = str(d.get("edge", "wall"))
	m.gravity = float(d.get("gravity", 1.0))
	var w: Variant = d.get("water")
	if w is Dictionary:
		var wd: Dictionary = w
		m.has_water = true
		m.water_height = float(wd.get("height", 0.0))
		m.water_acidity = float(wd.get("acidity", 0.0))
		m.water_transparency = float(wd.get("transparency", 0.5))
	var t: Variant = d.get("terrain")
	if t is Dictionary:
		m.terrain = TerrainParams.from_dict(t)
	var mz: Variant = d.get("maze")
	if mz is Dictionary:
		m.maze = Maze.from_dict(mz)
		m.maze.place(m.size)
	return m


## Lowest height a ship should fly over: the water surface, or -INF.
func water_or_floor() -> float:
	return water_height if has_water else -INF
