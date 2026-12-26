class_name Maze
extends RefCounted
## Solid rock with tunnels cut through it, as a grid of cubic cells, placed in
## its map. The grid fills the map: x and z run from -size / 2, y from 0, and
## everything outside the grid counts as rock.
##
## Data: layers bottom first; each layer lists rows from north (-z) to south
## (+z), each row its cells from west (-x) to east (+x). `#` is rock, any other
## character is open (`S` and `T` mark the spawn and the target).

## Edge of one cell, metres.
var cell_size: float = 40.0
var layers: Array[PackedStringArray] = []
## Cells along x, y and z.
var dims: Vector3i = Vector3i.ZERO
## World position of the corner of cell (0, 0, 0). Set by place().
var origin: Vector3 = Vector3.ZERO
## 1 for open, 0 for rock; index x + dims.x * (z + dims.z * y).
var _open: PackedByteArray = PackedByteArray()


static func make(p_cell: float, p_layers: Array) -> Maze:
	var m := Maze.new()
	m.cell_size = p_cell
	for layer: Variant in p_layers:
		var rows := PackedStringArray()
		if layer is Array:
			for row: Variant in layer:
				rows.append(str(row))
		m.layers.append(rows)
	var depth: int = m.layers[0].size() if m.layers.size() > 0 else 0
	var width: int = m.layers[0][0].length() if depth > 0 else 0
	m.dims = Vector3i(width, m.layers.size(), depth)
	m._open.resize(width * depth * m.layers.size())
	for y in m.layers.size():
		for z in mini(depth, m.layers[y].size()):
			var row: String = m.layers[y][z]
			for x in mini(width, row.length()):
				if row.unicode_at(x) != 35: # '#'
					m._open[x + width * (z + depth * y)] = 1
	return m


static func from_dict(d: Dictionary) -> Maze:
	var layers: Variant = d.get("layers", [])
	return make(float(d.get("cell_size", 40.0)), layers if layers is Array else [])


## Place the grid in a map of the given size.
func place(map_size: Vector3) -> void:
	origin = Vector3(-map_size.x / 2.0, 0.0, -map_size.z / 2.0)


## Whether cell (x, y, z) is open. Cells outside the grid are rock.
func is_open(x: int, y: int, z: int) -> bool:
	if x < 0 or y < 0 or z < 0 or x >= dims.x or y >= dims.y or z >= dims.z:
		return false
	return _open[x + dims.x * (z + dims.z * y)] == 1


## The cell a world point lies in.
func cell(p: Vector3) -> Vector3i:
	var c := ((p - origin) / cell_size).floor()
	return Vector3i(int(c.x), int(c.y), int(c.z))


## World position of the centre of a cell.
func centre(c: Vector3i) -> Vector3:
	return origin + (Vector3(c) + Vector3(0.5, 0.5, 0.5)) * cell_size


func is_rock(p: Vector3) -> bool:
	var c := cell(p)
	return not is_open(c.x, c.y, c.z)


## The deepest overlap between a sphere and the rock, as [normal out of the
## rock, depth to push the sphere along it], or an empty array.
func sphere_contact(c: Vector3, radius: float) -> Array:
	var s := cell_size
	var lo := cell(c - Vector3.ONE * radius)
	var hi := cell(c + Vector3.ONE * radius)
	var best_n := Vector3.ZERO
	var best_d := -1.0
	for y in range(lo.y, hi.y + 1):
		for z in range(lo.z, hi.z + 1):
			for x in range(lo.x, hi.x + 1):
				if is_open(x, y, z):
					continue
				var mn := origin + Vector3(x, y, z) * s
				var mx := mn + Vector3.ONE * s
				var closest := c.clamp(mn, mx)
				var d := c - closest
				var dist := d.length()
				var n: Vector3
				var depth: float
				if dist > 1e-6:
					if dist >= radius:
						continue
					n = d / dist
					depth = radius - dist
				else:
					# The centre is inside the block: leave by the nearest face.
					var face := _nearest_face(c, mn, mx)
					n = face[0]
					depth = float(face[1]) + radius
				if depth > best_d:
					best_d = depth
					best_n = n
	if best_d < 0.0:
		return []
	return [best_n, best_d]


static func _nearest_face(p: Vector3, mn: Vector3, mx: Vector3) -> Array:
	var faces: Array = [
		[p.x - mn.x, Vector3.LEFT], [mx.x - p.x, Vector3.RIGHT],
		[p.y - mn.y, Vector3.DOWN], [mx.y - p.y, Vector3.UP],
		[p.z - mn.z, Vector3.FORWARD], [mx.z - p.z, Vector3.BACK],
	]
	var best: Array = faces[0]
	for f: Array in faces:
		if float(f[0]) < float(best[0]):
			best = f
	return [best[1], best[0]]
