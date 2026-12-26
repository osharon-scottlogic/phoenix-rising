class_name TargetBeacon
extends Node3D
## The scenario's goal, drawn where the server says it is. Over open terrain
## it is a golden beacon: a glowing core inside slowly turning rings, with a
## column of light visible from far away. In a maze it is the mine's glowing
## core, which lights the shafts around it.

var _rings: Array[Node3D] = []


func setup(radius: float, in_maze: bool) -> void:
	var col := Color(0.55, 0.85, 1.0) if in_maze else Color(1.0, 0.76, 0.3)
	var core := MeshInstance3D.new()
	var sphere := SphereMesh.new()
	sphere.radius = radius * (0.35 if in_maze else 0.18)
	sphere.height = sphere.radius * 2.0
	core.mesh = sphere
	var m := StandardMaterial3D.new()
	m.albedo_color = col
	m.emission_enabled = true
	m.emission = col
	m.emission_energy_multiplier = 12.0
	core.material_override = m
	core.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(core)
	var light := OmniLight3D.new()
	light.light_color = col
	light.light_energy = 6.0 if in_maze else 4.0
	light.omni_range = radius * (6.0 if in_maze else 4.0)
	light.shadow_enabled = in_maze
	add_child(light)
	var metal := StandardMaterial3D.new()
	metal.albedo_color = Color(0.75, 0.62, 0.35) if not in_maze else Color(0.5, 0.55, 0.6)
	metal.metallic = 1.0
	metal.roughness = 0.25
	for i in 3:
		var ring := MeshInstance3D.new()
		var torus := TorusMesh.new()
		torus.inner_radius = radius * (0.55 + i * 0.15)
		torus.outer_radius = torus.inner_radius + radius * 0.05
		torus.rings = 48
		ring.mesh = torus
		ring.material_override = metal
		var pivot := Node3D.new()
		pivot.rotation = Vector3(i * 1.1, i * 0.7, 0)
		pivot.add_child(ring)
		add_child(pivot)
		_rings.append(pivot)
	if not in_maze:
		var beam := MeshInstance3D.new()
		var cyl := CylinderMesh.new()
		cyl.top_radius = radius * 0.08
		cyl.bottom_radius = radius * 0.12
		cyl.height = 1200.0
		beam.mesh = cyl
		beam.position = Vector3(0, 600.0, 0)
		var bm := StandardMaterial3D.new()
		bm.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		bm.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		bm.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
		bm.albedo_color = Color(col.r, col.g, col.b, 0.25)
		bm.cull_mode = BaseMaterial3D.CULL_DISABLED
		beam.material_override = bm
		beam.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(beam)


func _process(delta: float) -> void:
	for i in _rings.size():
		_rings[i].rotate_object_local(Vector3.UP, delta * (0.4 + i * 0.25))
