class_name LineSketch
extends MeshInstance3D
## Coloured lines rebuilt every frame, for the instrument spheres. Lines are
## unshaded and drawn over everything in their own little world, like the
## markings on a glass instrument.

var _mesh := ImmediateMesh.new()
var _open: bool = false


func _ready() -> void:
	mesh = _mesh
	var mat := StandardMaterial3D.new()
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.vertex_color_use_as_albedo = true
	mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	mat.no_depth_test = true
	mat.render_priority = 1
	material_override = mat
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF


func begin() -> void:
	_mesh.clear_surfaces()
	_mesh.surface_begin(Mesh.PRIMITIVE_LINES)
	_open = true
	# A surface must hold at least one line; this one has no length.
	line(Vector3.ZERO, Vector3.ZERO, Color(0, 0, 0, 0))


func finish() -> void:
	if _open:
		_mesh.surface_end()
		_open = false


func line(a: Vector3, b: Vector3, ca: Color, cb: Color = ca) -> void:
	_mesh.surface_set_color(ca)
	_mesh.surface_add_vertex(a)
	_mesh.surface_set_color(cb)
	_mesh.surface_add_vertex(b)


func strip(points: PackedVector3Array, colour: Color) -> void:
	for i in points.size() - 1:
		line(points[i], points[i + 1], colour)


## A circle of `radius` around `centre`, in the plane whose normal is `normal`.
func circle(centre: Vector3, normal: Vector3, radius: float, colour: Color, segments: int = 48) -> void:
	var u := normal.cross(Vector3.UP if absf(normal.y) < 0.9 else Vector3.RIGHT).normalized()
	var v := normal.cross(u).normalized()
	var prev := centre + u * radius
	for i in range(1, segments + 1):
		var a := TAU * i / segments
		var p := centre + (u * cos(a) + v * sin(a)) * radius
		line(prev, p, colour)
		prev = p


## An arrow from `a` to `b` with a four-line head, sized to `tip`.
func arrow(a: Vector3, b: Vector3, colour: Color, tip: float, facing: Vector3) -> void:
	line(a, b, colour)
	var d := b - a
	var len := d.length()
	if len < 1e-4:
		return
	d /= len
	var t := minf(tip, len * 0.5)
	var side := d.cross(facing)
	if side.length() < 1e-3:
		side = d.cross(Vector3.UP if absf(d.y) < 0.9 else Vector3.RIGHT)
	side = side.normalized() * t * 0.45
	var up := d.cross(side).normalized() * t * 0.45
	var base := b - d * t
	for s: Vector3 in [side, -side, up, -up]:
		line(b, base + s, colour)
