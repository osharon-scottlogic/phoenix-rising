class_name Terrain
extends Ground
## Deterministic terrain: the same parameters and coordinates always give the
## same heights, on the client (to draw) and on the server (to collide).
##
## The ground is a height field sampled on a square grid of `cell_size`
## metres. Between samples it is made of two triangles per cell, split along
## the (x+1, z) to (x, z+1) diagonal. height() and the meshes built from
## chunk() use exactly the same triangles, so what you see is what you hit.
##
## Pure: no nodes, no I/O. Samples are memoised per instance, which changes
## nothing but speed.

const OCTAVES: int = 5
# SplitMix64 constants, written as signed 64-bit ints.
const K1: int = -7046029254386353131 # 0x9E3779B97F4A7C15
const K2: int = -4417276706812531889 # 0xC2B2AE3D27D4EB4F
const K3: int = -4658895280553007687 # 0xBF58476D1CE4E5B9
const K4: int = -7723592293110705685 # 0x94D049BB133111EB
const R: float = 0.70710678118654752
const GRADS: Array[Vector2] = [
	Vector2(1, 0), Vector2(-1, 0), Vector2(0, 1), Vector2(0, -1),
	Vector2(R, R), Vector2(-R, R), Vector2(R, -R), Vector2(-R, -R),
]
const CACHE_LIMIT: int = 400_000

var params: TerrainParams
var _cache: Dictionary = {}


func _init(p: TerrainParams) -> void:
	params = p


## Height of the grid sample at integer grid coordinates.
func sample(ix: int, iz: int) -> float:
	var key: int = (ix << 32) ^ (iz & 0xFFFFFFFF)
	var cached: Variant = _cache.get(key)
	if cached != null:
		return cached
	if params.amplitude == 0.0:
		return 0.0
	var x := float(ix) * params.cell_size / params.feature_size
	var z := float(iz) * params.cell_size / params.feature_size
	var sum := 0.0
	var amp := 1.0
	var freq := 1.0
	var norm := 0.0
	for octave in OCTAVES:
		var n := _gradient_noise(params.noise_seed + octave * 0x9E37, x * freq, z * freq)
		# Ridged on the lower octaves gives mountain-like crests.
		if octave < 2:
			n = 1.0 - 2.0 * absf(n)
		sum += n * amp
		norm += amp
		amp *= 0.5
		freq *= 2.03
	var t := 0.5 + 0.5 * clampf(sum / norm, -1.0, 1.0)
	# Flatten lowlands (lakes, plains) and keep peaks sharp.
	var h := params.amplitude * t * t
	if _cache.size() > CACHE_LIMIT:
		_cache.clear()
	_cache[key] = h
	return h


## Ground height at any world point, on the same triangles as the mesh.
func height(x: float, z: float) -> float:
	var gx := x / params.cell_size
	var gz := z / params.cell_size
	var fx := floorf(gx)
	var fz := floorf(gz)
	var ix := int(fx)
	var iz := int(fz)
	var u := gx - fx
	var v := gz - fz
	var a := sample(ix, iz)
	var b := sample(ix + 1, iz)
	var c := sample(ix, iz + 1)
	var d := sample(ix + 1, iz + 1)
	if u + v <= 1.0:
		return a + (b - a) * u + (c - a) * v
	return d + (c - d) * (1.0 - u) + (b - d) * (1.0 - v)


## Upward unit normal of the ground triangle under a world point.
func normal(x: float, z: float) -> Vector3:
	var gx := x / params.cell_size
	var gz := z / params.cell_size
	var fx := floorf(gx)
	var fz := floorf(gz)
	var ix := int(fx)
	var iz := int(fz)
	var u := gx - fx
	var v := gz - fz
	var a := sample(ix, iz)
	var b := sample(ix + 1, iz)
	var c := sample(ix, iz + 1)
	var d := sample(ix + 1, iz + 1)
	var dx: float
	var dz: float
	if u + v <= 1.0:
		dx = b - a
		dz = c - a
	else:
		dx = d - c
		dz = d - b
	return Vector3(-dx / params.cell_size, 1.0, -dz / params.cell_size).normalized()


## Heights for a square block of `cells` x `cells` cells whose first sample is
## grid point (base_x, base_z). Row-major by z then x, (cells + 1)^2 values.
func block(base_x: int, base_z: int, cells: int, stride: int = 1) -> PackedFloat32Array:
	var side := cells + 1
	var out := PackedFloat32Array()
	out.resize(side * side)
	for iz in side:
		for ix in side:
			out[iz * side + ix] = sample(base_x + ix * stride, base_z + iz * stride)
	return out


static func _hash(s: int, x: int, z: int) -> int:
	var h: int = s ^ (x * K1) ^ (z * K2)
	h = (h ^ _shr(h, 30)) * K3
	h = (h ^ _shr(h, 27)) * K4
	return h ^ _shr(h, 31)


## Logical shift right on a 64-bit int.
static func _shr(v: int, n: int) -> int:
	return (v >> n) & ((1 << (64 - n)) - 1)


## 2D gradient noise in roughly -1..1.
static func _gradient_noise(s: int, x: float, z: float) -> float:
	var x0 := floorf(x)
	var z0 := floorf(z)
	var ix := int(x0)
	var iz := int(z0)
	var fx := x - x0
	var fz := z - z0
	var n00 := _grad(s, ix, iz, fx, fz)
	var n10 := _grad(s, ix + 1, iz, fx - 1.0, fz)
	var n01 := _grad(s, ix, iz + 1, fx, fz - 1.0)
	var n11 := _grad(s, ix + 1, iz + 1, fx - 1.0, fz - 1.0)
	var u := fx * fx * fx * (fx * (fx * 6.0 - 15.0) + 10.0)
	var v := fz * fz * fz * (fz * (fz * 6.0 - 15.0) + 10.0)
	var nx0 := n00 + (n10 - n00) * u
	var nx1 := n01 + (n11 - n01) * u
	return (nx0 + (nx1 - nx0) * v) * 1.414


static func _grad(s: int, gx: int, gz: int, dx: float, dz: float) -> float:
	var g: Vector2 = GRADS[_hash(s, gx, gz) & 7]
	return g.x * dx + g.y * dz
