class_name ScenarioDef
extends RefCounted
## A scenario is a map plus a goal, read from a data file
## (data/scenarios/*.json). Parsing only: the caller reads the file.

## The parsed JSON, kept so the server can send the scenario to clients as is.
var source: Dictionary = {}
var name: String = ""
## One line for the scenario list in the menu.
var description: String = ""
var map: MapDef = MapDef.new()
## Goal: fly within `goal_radius` of the target. If `goal_y` is NAN, the
## target hovers `goal_hover` metres above the ground at (goal_x, goal_z).
var goal_type: String = "reach_target"
var goal_x: float = 0.0
var goal_z: float = 0.0
var goal_y: float = NAN
var goal_hover: float = 0.0
var goal_radius: float = 25.0
## Where ships start: x, z and height above the highest ground nearby.
var spawn: Vector3 = Vector3.ZERO
## Heading at spawn, in degrees. 0 faces -z (north).
var spawn_heading_deg: float = 0.0
## Forward speed at spawn, m/s.
var spawn_speed: float = 0.0
## Ship types allowed here, best first (SHIPS.md section 3). Empty allows
## every ship.
var ships: Array[String] = []


## Returns null when the data is not a valid scenario.
static func from_dict(d: Dictionary) -> ScenarioDef:
	if not (d.get("map") is Dictionary and d.get("goal") is Dictionary and d.get("spawn") is Array):
		return null
	var s := ScenarioDef.new()
	s.source = d
	s.name = str(d.get("name", ""))
	s.description = str(d.get("description", ""))
	s.map = MapDef.from_dict(d["map"])
	if s.map == null:
		return null
	var g: Dictionary = d["goal"]
	s.goal_type = str(g.get("type", "reach_target"))
	s.goal_x = float(g.get("x", 0.0))
	s.goal_z = float(g.get("z", 0.0))
	s.goal_y = NAN if g.get("y") == null else float(g["y"])
	s.goal_hover = float(g.get("hover", 0.0))
	s.goal_radius = float(g.get("radius", 25.0))
	var sp: Array = d["spawn"]
	if sp.size() != 3:
		return null
	s.spawn = Vector3(float(sp[0]), float(sp[1]), float(sp[2]))
	s.spawn_heading_deg = float(d.get("spawn_heading_deg", 0.0))
	s.spawn_speed = float(d.get("spawn_speed", 0.0))
	var allowed: Variant = d.get("ships", [])
	if allowed is Array:
		for id: Variant in allowed:
			s.ships.append(str(id))
	return s


## Whether a ship type may fly here.
func allows(ship_type: String) -> bool:
	return ships.is_empty() or ships.has(ship_type)


static func from_json(text: String) -> ScenarioDef:
	var parsed: Variant = JSON.parse_string(text)
	if parsed is Dictionary:
		return from_dict(parsed)
	return null
