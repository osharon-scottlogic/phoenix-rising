class_name Sonar
extends RefCounted
## The sonar: what a ship senses around itself (GAME_MECHANICS.md section 11).
##
## A ship's sonar reaches RANGE_IN_LENGTHS times its length. It picks up other
## ships and projectiles inside that range, and echoes from the ground, the
## map walls, the ceiling and the water surface. It cannot see through
## anything solid. scan() is a pure function of the map, the ground and the
## positions it is given, so the server and the client's instrument agree.

const RANGE_IN_LENGTHS: float = 10.0
## Rays cast for surface echoes, spread evenly over the sphere.
const RAYS: int = 320
## Shortest ray-march step, metres. Smaller than a terrain cell.
const STEP: float = 2.0
## Longest ray-march step, metres, taken high above the ground.
const MAX_STEP: float = 16.0

enum Surface { GROUND, WALL, CEILING, WATER, NONE }
enum ContactKind { SHIP, PROJECTILE }


## Something that might show up on sonar.
class Contact:
	extends RefCounted
	var kind: int
	var id: int
	var position: Vector3

	func _init(p_kind: int, p_id: int, p_position: Vector3) -> void:
		kind = p_kind
		id = p_id
		position = p_position


class Echo:
	extends RefCounted
	var surface: int
	## Which ray found it, so neighbouring echoes can be joined.
	var ray: int
	var position: Vector3
	## Unit normal of the surface, pointing out of it.
	var normal: Vector3

	func _init(p_surface: int, p_ray: int, p_position: Vector3, p_normal: Vector3) -> void:
		surface = p_surface
		ray = p_ray
		position = p_position
		normal = p_normal


class Scan:
	extends RefCounted
	## Objects in range and in line of sight.
	var contacts: Array[Contact] = []
	var echoes: Array[Echo] = []


static var _directions: Array[Vector3] = []


## How far a ship of this hull can sense, metres.
static func range_of(t: Tuning) -> float:
	return t.length * RANGE_IN_LENGTHS


## Scan around `origin` out to `reach` metres.
static func scan(map: MapDef, ground: Ground, origin: Vector3, reach: float,
		objects: Array[Contact]) -> Scan:
	var out := Scan.new()
	for o: Contact in objects:
		if o.position.distance_to(origin) <= reach and line_of_sight(map, ground, origin, o.position):
			out.contacts.append(o)
	var dirs := directions()
	for ray in dirs.size():
		_cast(map, ground, origin, ray, dirs[ray], reach, out.echoes)
	return out


## True when nothing solid lies between `a` and `b`.
static func line_of_sight(map: MapDef, ground: Ground, a: Vector3, b: Vector3) -> bool:
	var d := b - a
	var len := d.length()
	# Skip the last metre: a ship resting on a slope must not hide itself.
	var steps := maxi(int(floorf((len - 1.0) / STEP)), 0)
	for i in range(1, steps + 1):
		if _solid(map, ground, a + d * (i * STEP / len)) != Surface.NONE:
			return false
	return true


static func _solid(map: MapDef, ground: Ground, p: Vector3) -> int:
	if absf(p.x) > map.size.x / 2.0 or absf(p.z) > map.size.z / 2.0:
		return Surface.WALL
	if p.y > map.size.y:
		return Surface.CEILING
	if p.y < ground.height(p.x, p.z):
		return Surface.GROUND
	if map.maze != null and map.maze.is_rock(p):
		return Surface.WALL
	return Surface.NONE


## March one ray; record the water surface (if crossed) and the first solid
## surface it meets.
static func _cast(map: MapDef, ground: Ground, origin: Vector3, ray: int, dir: Vector3,
		reach: float, echoes: Array[Echo]) -> void:
	var prev := 0.0
	var t := 0.0
	# Tunnel walls can be anywhere, so a maze is marched in short steps.
	var max_step := STEP * 2.0 if map.maze != null else MAX_STEP
	while t < reach:
		var p := origin + dir * t
		# Step by half the height above the ground, so open sky is crossed in
		# a few long steps.
		var clearance := p.y - ground.height(p.x, p.z)
		t = minf(t + clampf(clearance * 0.5, STEP, max_step), reach)
		p = origin + dir * t
		if map.has_water:
			var h := map.water_height
			var y0 := origin.y + dir.y * prev
			if (y0 - h) * (p.y - h) < 0.0:
				var tw := (h - origin.y) / dir.y
				echoes.append(Echo.new(Surface.WATER, ray, origin + dir * tw, Vector3.UP))
		var surface := _solid(map, ground, p)
		if surface != Surface.NONE:
			# Narrow down where the ray went in.
			var lo := prev
			var hi := t
			for _i in 10:
				var mid := (lo + hi) / 2.0
				if _solid(map, ground, origin + dir * mid) != Surface.NONE:
					hi = mid
				else:
					lo = mid
			var outside := origin + dir * lo
			var inside := origin + dir * hi
			var n := _surface_normal(map, ground, surface, outside, inside, dir)
			echoes.append(Echo.new(surface, ray, outside, n))
			return
		prev = t


static func _surface_normal(map: MapDef, ground: Ground, surface: int, outside: Vector3,
		inside: Vector3, dir: Vector3) -> Vector3:
	match surface:
		Surface.GROUND:
			return ground.normal(outside.x, outside.z)
		Surface.CEILING:
			return Vector3.DOWN
		Surface.WATER:
			return Vector3.UP
	if absf(inside.x) > map.size.x / 2.0:
		return _axis_normal(0, dir)
	if absf(inside.z) > map.size.z / 2.0:
		return _axis_normal(2, dir)
	if map.maze != null:
		# The axis on which the ray changed cell is the face it hit; at an
		# exact edge, take the axis it was moving along most.
		var a := map.maze.cell(outside)
		var b := map.maze.cell(inside)
		var best := -1
		for i in 3:
			if a[i] != b[i] and (best < 0 or absf(dir[i]) > absf(dir[best])):
				best = i
		if best >= 0:
			return _axis_normal(best, dir)
	return -dir


static func _axis_normal(axis: int, dir: Vector3) -> Vector3:
	var n := Vector3.ZERO
	n[axis] = -signf(dir[axis])
	return n


## For each ray, the higher-numbered rays next to it on the sphere. Joining
## each echo to the echoes of these rays draws the surfaces as a wire mesh.
static func ray_neighbours() -> Array[PackedInt32Array]:
	var dirs := directions()
	var spacing := sqrt(4.0 * PI / RAYS)
	var out: Array[PackedInt32Array] = []
	for i in RAYS:
		var list := PackedInt32Array()
		for j in range(i + 1, RAYS):
			if dirs[i].distance_to(dirs[j]) < spacing * 1.6:
				list.append(j)
		out.append(list)
	return out


## RAYS unit vectors spread evenly over the sphere (Fibonacci lattice).
## Computed once; a constant table, not state.
static func directions() -> Array[Vector3]:
	if _directions.is_empty():
		var golden := PI * (3.0 - sqrt(5.0))
		for i in RAYS:
			var y := 1.0 - 2.0 * (i + 0.5) / RAYS
			var r := sqrt(1.0 - y * y)
			var a := golden * i
			_directions.append(Vector3(r * cos(a), y, r * sin(a)))
	return _directions
