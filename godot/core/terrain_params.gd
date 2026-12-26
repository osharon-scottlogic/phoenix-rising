class_name TerrainParams
extends RefCounted
## Parameters of the procedural terrain. The same values on client and server
## generate the same ground.

var noise_seed: int = 0
## Distance between height samples, metres.
var cell_size: float = 8.0
## Height of the highest possible peak above zero, metres.
var amplitude: float = 200.0
## Horizontal size of the largest features, metres.
var feature_size: float = 700.0


static func make(p_seed: int, p_cell: float, p_amp: float, p_feature: float) -> TerrainParams:
	var t := TerrainParams.new()
	t.noise_seed = p_seed
	t.cell_size = p_cell
	t.amplitude = p_amp
	t.feature_size = p_feature
	return t


static func from_dict(d: Dictionary) -> TerrainParams:
	return make(int(d.get("seed", 0)), float(d.get("cell_size", 8.0)),
		float(d.get("amplitude", 200.0)), float(d.get("feature_size", 700.0)))
