class_name ScenarioLibrary
extends RefCounted
## Reads the bundled scenarios from data/scenarios/. The only place that
## touches those files, so core/ and sim/ stay free of I/O.

const DIR: String = "res://data/scenarios/"
## Menu order. The id is the file name without .json.
const IDS: Array[String] = ["first-flight", "hollow-core"]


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
