class_name TerrainView
extends Node3D
## Draws the terrain from core's Terrain. Inside the map the mesh uses every
## height sample, on the same triangles the flight model collides with, so
## what you see is what you hit. Beyond the map walls a coarser ring carries
## the landscape on to the horizon. Chunks are built on worker threads.

const CHUNK_CELLS: int = 32
## How far the landscape reaches beyond the map, metres.
const HORIZON: float = 7000.0
## Coarse ring sample stride, in grid cells.
const FAR_STRIDE: int = 4
## Skirts hide cracks where chunks of different detail meet.
const SKIRT: float = 40.0

signal built

var params: TerrainParams
var map: MapDef
var material: ShaderMaterial
var _jobs: Array[Dictionary] = []
var _task: int = -1


func setup(p_map: MapDef, quality: int) -> void:
	map = p_map
	params = map.terrain
	material = ShaderMaterial.new()
	material.shader = preload("res://game/shaders/terrain.gdshader")
	material.set_shader_parameter("amplitude", params.amplitude)
	material.set_shader_parameter("water_height", map.water_height if map.has_water else -10000.0)
	material.set_shader_parameter("acidity", map.water_acidity if map.has_water else 0.0)
	material.set_shader_parameter("detail_albedo", _noise_texture(11, 0.02, false))
	material.set_shader_parameter("detail_normal", _noise_texture(12, 0.03, true))
	material.set_shader_parameter("macro_noise", _noise_texture(13, 0.008, false))
	material.set_shader_parameter("normal_strength", 0.6 if quality == Settings.Quality.LOW else 1.0)
	_plan(quality)
	_task = WorkerThreadPool.add_group_task(_build_job, _jobs.size(), -1, true, "terrain")


## Block until every chunk is built and added. Called once while loading.
func finish() -> void:
	if _task < 0:
		return
	WorkerThreadPool.wait_for_group_task_completion(_task)
	_task = -1
	for job in _jobs:
		var mesh: ArrayMesh = job.get("mesh")
		if mesh == null:
			continue
		var mi := MeshInstance3D.new()
		mi.mesh = mesh
		mi.material_override = material
		mi.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_ON
		mi.gi_mode = GeometryInstance3D.GI_MODE_STATIC
		add_child(mi)
	_jobs.clear()
	built.emit()


func _plan(quality: int) -> void:
	var cell := params.cell_size
	var half_cells_x := int(ceil(map.size.x / 2.0 / cell))
	var half_cells_z := int(ceil(map.size.z / 2.0 / cell))
	# Full detail inside the map.
	var x0 := -half_cells_x
	var z0 := -half_cells_z
	var cz := z0
	while cz < half_cells_z:
		var cx := x0
		while cx < half_cells_x:
			_jobs.append({"x": cx, "z": cz, "cells": CHUNK_CELLS, "stride": 1})
			cx += CHUNK_CELLS
		cz += CHUNK_CELLS
	# The coarse ring to the horizon, skipping chunks inside the map.
	var stride := FAR_STRIDE * (2 if quality == Settings.Quality.LOW else 1)
	var span := CHUNK_CELLS * stride
	var reach := int(ceil(HORIZON / cell / span)) * span
	cz = -reach
	while cz < reach:
		var cx := -reach
		while cx < reach:
			var inside := cx >= x0 and cx + span <= half_cells_x and cz >= z0 and cz + span <= half_cells_z
			if not inside:
				_jobs.append({"x": cx, "z": cz, "cells": CHUNK_CELLS, "stride": stride})
			cx += span
		cz += span


func _build_job(i: int) -> void:
	var job := _jobs[i]
	# Each job gets its own sampler: the sample cache is not shared between
	# threads.
	var terrain := Terrain.new(params)
	job["mesh"] = build_chunk_mesh(terrain, int(job["x"]), int(job["z"]), int(job["cells"]),
		int(job["stride"]), params.cell_size)


## A chunk mesh whose first sample is grid point (bx, bz). Triangles split
## along the (x+1, z) to (x, z+1) diagonal, matching Terrain.height().
static func build_chunk_mesh(terrain: Terrain, bx: int, bz: int, cells: int, stride: int,
		cell: float) -> ArrayMesh:
	var side := cells + 1
	# Heights with a one-sample border for smooth normals.
	var hb := terrain.block(bx - stride, bz - stride, cells + 2, stride)
	var bside := cells + 3
	var verts := PackedVector3Array()
	var normals := PackedVector3Array()
	var tangents := PackedFloat32Array()
	var uvs := PackedVector2Array()
	verts.resize(side * side)
	normals.resize(side * side)
	uvs.resize(side * side)
	tangents.resize(side * side * 4)
	var step := cell * stride
	for iz in side:
		for ix in side:
			var h := hb[(iz + 1) * bside + ix + 1]
			var hl := hb[(iz + 1) * bside + ix]
			var hr := hb[(iz + 1) * bside + ix + 2]
			var hd := hb[iz * bside + ix + 1]
			var hu := hb[(iz + 2) * bside + ix + 1]
			var k := iz * side + ix
			verts[k] = Vector3((bx + ix * stride) * cell, h, (bz + iz * stride) * cell)
			var n := Vector3(hl - hr, 2.0 * step, hd - hu).normalized()
			normals[k] = n
			var t := Vector3(1, 0, 0)
			t = (t - n * n.dot(t)).normalized()
			tangents[k * 4] = t.x
			tangents[k * 4 + 1] = t.y
			tangents[k * 4 + 2] = t.z
			tangents[k * 4 + 3] = 1.0
			uvs[k] = Vector2(verts[k].x, verts[k].z)
	var indices := PackedInt32Array()
	for iz in cells:
		for ix in cells:
			var a := iz * side + ix
			var b := a + 1
			var c := a + side
			var d := c + 1
			indices.append_array([a, b, c, b, d, c])
	# Skirts: drop each edge vertex straight down.
	var edge: Array[PackedInt32Array] = [PackedInt32Array(), PackedInt32Array(),
		PackedInt32Array(), PackedInt32Array()]
	for i in side:
		edge[0].append(i)
		edge[1].append((side - 1) * side + (side - 1 - i))
		edge[2].append((side - 1 - i) * side)
		edge[3].append(i * side + side - 1)
	for e: PackedInt32Array in [edge[0], edge[3], edge[1], edge[2]]:
		var run := e
		var base := verts.size()
		for k in run:
			verts.append(verts[k] - Vector3(0, SKIRT, 0))
			normals.append(normals[k])
			uvs.append(uvs[k])
			tangents.append_array([1.0, 0.0, 0.0, 1.0])
		for j in run.size() - 1:
			var top0 := run[j]
			var top1 := run[j + 1]
			var bot0 := base + j
			var bot1 := base + j + 1
			indices.append_array([top0, bot0, top1, top1, bot0, bot1])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = verts
	arrays[Mesh.ARRAY_NORMAL] = normals
	arrays[Mesh.ARRAY_TANGENT] = tangents
	arrays[Mesh.ARRAY_TEX_UV] = uvs
	arrays[Mesh.ARRAY_INDEX] = indices
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


static func _noise_texture(seed_value: int, frequency: float, normal_map: bool) -> NoiseTexture2D:
	var noise := FastNoiseLite.new()
	noise.seed = seed_value
	noise.noise_type = FastNoiseLite.TYPE_SIMPLEX_SMOOTH
	noise.frequency = frequency
	noise.fractal_type = FastNoiseLite.FRACTAL_FBM
	noise.fractal_octaves = 5
	var tex := NoiseTexture2D.new()
	tex.width = 512
	tex.height = 512
	tex.seamless = true
	tex.generate_mipmaps = true
	tex.noise = noise
	tex.as_normal_map = normal_map
	tex.bump_strength = 6.0
	return tex
