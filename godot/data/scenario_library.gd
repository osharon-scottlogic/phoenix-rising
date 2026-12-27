class_name ScenarioLibrary
extends RefCounted
## Reads the bundled scenarios from data/scenarios/ and ships from
## data/ships/. The only place that touches those files, so core/ and sim/
## stay free of I/O.

const DIR: String = "res://data/scenarios/"
## Menu order. The id is the file name without .json.
const IDS: Array[String] = ["first-flight", "hollow-core"]
const SHIP_DIR: String = "res://data/ships/"
## Picker order, smallest first. The id is the file name without .json.
const SHIP_IDS: Array[String] = ["pixie", "hornet", "phoenix", "wyvern", "behemoth"]


## The scenario with this id, or null if it is missing or invalid.
static func load_scenario(id: String) -> ScenarioDef:
	var f := FileAccess.open(DIR + id + ".json", FileAccess.READ)
	if f == null:
		push_error("Scenario %s not found" % id)
		return null
	var s := ScenarioDef.from_json(f.get_as_text())
	if s == null:
		push_error("Scenario %s is not valid" % id)
	return s


static func all() -> Array[ScenarioDef]:
	var out: Array[ScenarioDef] = []
	for id in IDS:
		var s := load_scenario(id)
		if s != null:
			out.append(s)
	return out


## The ship type with this id, or null if it is missing or invalid.
static func load_ship(id: String) -> ShipDef:
	var f := FileAccess.open(SHIP_DIR + id + ".json", FileAccess.READ)
	if f == null:
		push_error("Ship %s not found" % id)
		return null
	var s := ShipDef.from_json(id, f.get_as_text())
	if s == null:
		push_error("Ship %s is not valid" % id)
	return s


## Every bundled ship type, by id, in picker order.
static func ships() -> Dictionary[String, ShipDef]:
	var out: Dictionary[String, ShipDef] = {}
	for id in SHIP_IDS:
		var s := load_ship(id)
		if s != null:
			out[id] = s
	return out


## The ship types a scenario allows, in picker order.
static func ships_for(scenario: ScenarioDef) -> Array[ShipDef]:
	var out: Array[ShipDef] = []
	var all := ships()
	for id: String in all:
		if scenario.allows(id):
			out.append(all[id])
	return out
