class_name MazeView
extends Node3D
## Draws a map's tunnel maze as rock. Every face between an open cell and
## rock becomes a wall, subdivided and pushed in and out by noise so the
## tunnels look hewn rather than boxed. The displacement fades to zero at
## each face's edge, so neighbouring faces still meet. Collision uses the
## exact grid (core/maze.gd); the bumps stay within a small depth.

## Subdivisions per face edge, by quality.
const SUBDIV: Array[int] = [4, 8, 12, 16]
## Largest bump into or out of the tunnel, as a fraction of the cell.
const BUMP: float = 0.1

var maze: Maze
var _noise: FastNoiseLite


func setup(p_maze: Maze, quality: int) -> void:
	maze = p_maze
	_noise = FastNoiseLite.new()
	_noise.seed = 7
	_noise.frequency = 0.025
	_noise.fractal_octaves = 4
	var mat := ShaderMaterial.new()
	mat.shader = preload("res://game/shaders/rock.gdshader")
	mat.set_shader_parameter("detail_albedo", TerrainView._noise_texture(21, 0.03, false))
	mat.set_shader_parameter("detail_normal", TerrainView._noise_texture(22, 0.05, true))
	var mi := MeshInstance3D.new()
	mi.mesh = _build(SUBDIV[clampi(quality, 0, 3)])
	mi.material_override = mat
	mi.gi_mode = GeometryInstance3D.GI_MODE_STATIC
	add_child(mi)
	_add_lamps()


func _build(subdiv: int) -> ArrayMesh:
	var st := SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	var dirs: Array[Vector3i] = [Vector3i(1, 0, 0), Vector3i(-1, 0, 0), Vector3i(0, 1, 0),
		Vector3i(0, -1, 0), Vector3i(0, 0, 1), Vector3i(0, 0, -1)]
	for y in maze.dims.y:
		for z in maze.dims.z:
			for x in maze.dims.x:
				if not maze.is_open(x, y, z):
					continue
				for d in dirs:
					if not maze.is_open(x + d.x, y + d.y, z + d.z):
						_face(st, Vector3i(x, y, z), d, subdiv)
	st.generate_tangents()
	return st.commit()


## The wall of open cell `c` on its side `d`, facing into the cell.
func _face(st: SurfaceTool, c: Vector3i, d: Vector3i, subdiv: int) -> void:
	var s := maze.cell_size
	var centre := maze.centre(c)
	var n := -Vector3(d)
	var face_centre := centre + Vector3(d) * s * 0.5
	# Two axes spanning the face.
	var u := Vector3(d.y, d.z, d.x).abs()
	var v := n.cross(u)
	var grid: Array[Vector3] = []
	var norms: Array[Vector3] = []
	for j in subdiv + 1:
		for i in subdiv + 1:
			var a := float(i) / subdiv - 0.5
			var b := float(j) / subdiv - 0.5
			var p := face_centre + u * a * s + v * b * s
			var edge := (1.0 - absf(a) * 2.0) * (1.0 - absf(b) * 2.0)
			var bump := _noise.get_noise_3dv(p) * BUMP * s * clampf(edge * 3.0, 0.0, 1.0)
			grid.append(p + n * bump)
			norms.append(n)
	# Normals from the bumped grid.
	var side := subdiv + 1
	for j in side:
		for i in side:
			var i0 := maxi(i - 1, 0)
			var i1 := mini(i + 1, subdiv)
			var j0 := maxi(j - 1, 0)
			var j1 := mini(j + 1, subdiv)
			var du := grid[j * side + i1] - grid[j * side + i0]
			var dv := grid[j1 * side + i] - grid[j0 * side + i]
			var nn := dv.cross(du).normalized()
			norms[j * side + i] = nn if nn.dot(n) > 0.0 else -nn
	for j in subdiv:
		for i in subdiv:
			var k := j * side + i
			var quad: Array[int] = [k, k + 1, k + side + 1, k, k + side + 1, k + side]
			# Wind each triangle to face into the tunnel.
			var p0 := grid[quad[0]]
			var p1 := grid[quad[1]]
			var p2 := grid[quad[2]]
			if (p1 - p0).cross(p2 - p0).dot(n) > 0.0:
				quad = [k, k + side + 1, k + 1, k, k + side, k + side + 1]
			for idx in quad:
				st.set_normal(norms[idx])
				st.set_uv(Vector2(grid[idx].x + grid[idx].z, grid[idx].y))
				st.add_vertex(grid[idx])


## Old mine lamps: a few warm lights hung in the tunnels, placed by a fixed
## pattern so every player sees the same ones.
func _add_lamps() -> void:
	var count := 0
	for y in maze.dims.y:
		for z in maze.dims.z:
			for x in maze.dims.x:
				if not maze.is_open(x, y, z) or (x * 7 + y * 13 + z * 5) % 4 != 0:
					continue
				if maze.is_open(x, y + 1, z):
					continue # shafts get no ceiling lamp
				var lamp := OmniLight3D.new()
				lamp.light_color = Color(1.0, 0.72, 0.42)
				lamp.light_energy = 5.0
				lamp.omni_range = maze.cell_size * 2.2
				lamp.omni_attenuation = 1.6
				lamp.shadow_enabled = count < 8
				lamp.position = maze.centre(Vector3i(x, y, z)) + Vector3(0, maze.cell_size * 0.38, 0)
				add_child(lamp)
				var bulb := MeshInstance3D.new()
				var sphere := SphereMesh.new()
				sphere.radius = 0.4
				sphere.height = 0.8
				bulb.mesh = sphere
				var m := StandardMaterial3D.new()
				m.emission_enabled = true
				m.emission = Color(1.0, 0.7, 0.4)
				m.emission_energy_multiplier = 8.0
				m.albedo_color = Color(0.2, 0.15, 0.1)
				bulb.material_override = m
				bulb.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
				lamp.add_child(bulb)
				count += 1
