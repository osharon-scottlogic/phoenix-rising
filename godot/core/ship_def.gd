class_name ShipDef
extends RefCounted
## One ship type, read from a data file (data/ships/*.json, SHIPS.md section
## 9). Parsing only: the caller reads the file.

## The parsed JSON, kept so the server can send it to clients as is.
var source: Dictionary = {}
## File name without .json, e.g. "phoenix".
var id: String = ""
var name: String = ""
## Interceptor, Fighter, Corvette, ...
var ship_class: String = ""
## Model name under assets/ships/ (without .glb). Ships whose model doesn't
## exist yet are drawn with the Pixie model scaled to their length.
var model: String = ""
## The flight numbers for this hull.
var tuning: Tuning = Tuning.new()


## The baseline ship (Hornet numbers), used when no data file is given.
static func baseline() -> ShipDef:
	var d := ShipDef.new()
	d.id = "hornet"
	d.name = "Hornet"
	d.ship_class = "Fighter"
	d.model = "hornet"
	return d


## Returns null when the data is not a valid ship.
static func from_dict(ship_id: String, d: Dictionary) -> ShipDef:
	if not d.get("hull") is Dictionary or str(d.get("name", "")) == "":
		return null
	var s := ShipDef.new()
	s.source = d
	s.id = ship_id
	s.name = str(d["name"])
	s.ship_class = str(d.get("class", ""))
	s.model = str(d.get("model", ship_id))
	var t := s.tuning
	t.length = _positive(d.get("length"), t.length)
	var hull: Dictionary = d["hull"]
	for key: String in Tuning.HULL_KEYS:
		if not hull.has(key):
			continue
		if key == "both_engines":
			t.both_engines = hull[key] == true
		elif key == "engine_switch_time" or key == "fuel_burn":
			t.set(key, maxf(_number(hull[key], float(t.get(key))), 0.0))
		else:
			t.set(key, _positive(hull[key], float(t.get(key))))
	return s


static func from_json(ship_id: String, text: String) -> ShipDef:
	var parsed: Variant = JSON.parse_string(text)
	if parsed is Dictionary:
		return from_dict(ship_id, parsed)
	return null


static func _number(v: Variant, fallback: float) -> float:
	if v is float or v is int:
		var f := float(v)
		if is_finite(f):
			return f
	return fallback


static func _positive(v: Variant, fallback: float) -> float:
	var f := _number(v, fallback)
	return f if f > 0.0 else fallback
