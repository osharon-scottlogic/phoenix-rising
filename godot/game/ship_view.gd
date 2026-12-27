class_name ShipView
extends Node3D
## One ship as drawn: its model, engine glow and exhaust, navigation lights
## and (in tunnels) a headlight. Placed from server snapshots each tick;
## physics interpolation smooths it between ticks.
##
## The model comes from assets/ships/<name>.glb (SHIPS.md section 8): +Y up,
## nose along -Z, `engine_*` empty nodes for exhausts, a `paint` material
## tinted per player. A ship whose model doesn't exist yet is drawn with the
## Pixie model scaled to its length (SHIPS.md section 3); with no model at
## all, a simple stand-in is built.
##
## Engine 2 (forward) glows and flames from the exhausts; engine 1 (lift)
## glows and flames from the model's `lift*` nodes, or from under the belly
## if it has none. A `glow_lift` material follows engine 1, `glow` engine 2.

const MODEL_PATH: String = "res://assets/ships/%s.glb"
const STAND_IN_MODEL: String = "pixie"
## The stand-in model's length, metres (SHIPS.md section 8).
const STAND_IN_LENGTH: float = 8.0
## Engine acceleration drawn at full glow, m/s².
const FULL_GLOW: float = 24.0

var paint_color: Color = Color(0.75, 0.18, 0.12)
var _exhausts: Array[Node3D] = []
var _flames: Array[GPUParticles3D] = []
var _engine_lights: Array[OmniLight3D] = []
var _glow_materials: Array[BaseMaterial3D] = []
var _lift_glow_materials: Array[BaseMaterial3D] = []
var _headlight: SpotLight3D
var _thrust: float = 0.0
var _lift: float = 0.0
var _lift_flames: Array[GPUParticles3D] = []
var _lift_lights: Array[OmniLight3D] = []


## `model_name` is the ship's model under assets/ships/; `length` its length
## in metres, used to scale a stand-in.
func setup(model_name: String, paint: Color, quality: int, headlight: bool,
		length: float = STAND_IN_LENGTH) -> void:
	paint_color = paint
	var model: Node3D
	var path := MODEL_PATH % model_name
	var scale_by := 1.0
	if not ResourceLoader.exists(path):
		path = MODEL_PATH % STAND_IN_MODEL
		scale_by = length / STAND_IN_LENGTH
	if ResourceLoader.exists(path):
		var scene: PackedScene = load(path)
		model = scene.instantiate()
	else:
		model = _stand_in()
	model.scale = Vector3.ONE * scale_by
	add_child(model)
	_tint_paint(model)
	_find_exhausts(model)
	var has_nozzles := not _exhausts.is_empty()
	if not has_nozzles:
		var e := Node3D.new()
		e.position = Vector3(0, 0, 3.6)
		model.add_child(e)
		_exhausts.append(e)
	for e in _exhausts:
		_add_engine(e, quality, not has_nozzles)
	_add_nav_lights(model)
	_add_lift_engine(model, quality)
	if headlight:
		_headlight = SpotLight3D.new()
		var anchor := model.find_child("headlight", true, false) as Node3D
		_headlight.position = anchor.position if anchor != null else Vector3(0, -0.2, -3.5)
		_headlight.spot_range = 240.0
		_headlight.spot_angle = 28.0
		_headlight.light_energy = 18.0
		_headlight.light_color = Color(0.92, 0.95, 1.0)
		_headlight.shadow_enabled = quality >= Settings.Quality.MEDIUM
		add_child(_headlight)
		# Work lights: a wide, soft flood around the ship.
		var flood := OmniLight3D.new()
		flood.position = Vector3(0, 3.0, 0)
		flood.omni_range = 70.0
		flood.omni_attenuation = 1.2
		flood.light_energy = 2.0
		flood.light_color = Color(0.95, 0.9, 0.82)
		add_child(flood)


func show_snapshot(s: ShipSnapshot) -> void:
	global_transform = Transform3D(Basis(s.rotation), s.position)
	visible = not s.destroyed
	_thrust = clampf(s.push.length() / FULL_GLOW, 0.0, 1.0)
	_lift = clampf(s.lift.length() / FULL_GLOW, 0.0, 1.0)


func _process(delta: float) -> void:
	for l in _lift_lights:
		l.light_energy = _lift * 3.0
	for m in _lift_glow_materials:
		m.emission_energy_multiplier = lerpf(m.emission_energy_multiplier, 0.5 + _lift * 14.0,
			clampf(delta * 10.0, 0.0, 1.0))
	for f in _lift_flames:
		f.emitting = _lift > 0.02
		f.amount_ratio = 0.15 + _lift * 0.85
	var level := _thrust
	for m in _glow_materials:
		m.emission_energy_multiplier = lerpf(m.emission_energy_multiplier, 2.0 + level * 14.0,
			clampf(delta * 10.0, 0.0, 1.0))
	for l in _engine_lights:
		l.light_energy = 0.4 + level * 3.0
	for f in _flames:
		f.amount_ratio = 0.15 + level * 0.85
		var pm: ParticleProcessMaterial = f.process_material
		pm.initial_velocity_min = 8.0 + level * 30.0
		pm.initial_velocity_max = 12.0 + level * 40.0


## Tint the `paint` material per player, and take the `glow` material over so
## engine output can drive it.
func _tint_paint(root: Node) -> void:
	for mi: MeshInstance3D in root.find_children("*", "MeshInstance3D", true, false):
		for i in mi.mesh.get_surface_count():
			var mat := mi.get_active_material(i)
			if not mat is BaseMaterial3D:
				continue
			var mat_name := mat.resource_name.to_lower()
			if mat_name.begins_with("paint"):
				var tinted: BaseMaterial3D = mat.duplicate()
				tinted.albedo_color = paint_color
				mi.set_surface_override_material(i, tinted)
			elif mat_name.begins_with("glow"):
				var glow: BaseMaterial3D = mat.duplicate()
				glow.emission_enabled = true
				glow.emission = Color(0.45, 0.7, 1.0)
				mi.set_surface_override_material(i, glow)
				if mat_name.begins_with("glow_lift"):
					_lift_glow_materials.append(glow)
				else:
					_glow_materials.append(glow)


func _find_exhausts(root: Node) -> void:
	for n: Node in root.find_children("engine*", "Node3D", true, false):
		_exhausts.append(n as Node3D)


func _add_engine(at: Node3D, quality: int, with_disc: bool) -> void:
	if with_disc:
		_add_disc(at)
	var light := OmniLight3D.new()
	light.light_color = Color(0.5, 0.72, 1.0)
	light.omni_range = 8.0
	light.position = Vector3(0, 0, 1.0)
	at.add_child(light)
	_engine_lights.append(light)
	if quality == Settings.Quality.LOW:
		return
	_add_flame(at, quality)


func _add_disc(at: Node3D) -> void:
	var glow := StandardMaterial3D.new()
	glow.albedo_color = Color(0.1, 0.1, 0.12)
	glow.emission_enabled = true
	glow.emission = Color(0.45, 0.7, 1.0)
	glow.emission_energy_multiplier = 3.0
	_glow_materials.append(glow)
	var disc := MeshInstance3D.new()
	var cyl := CylinderMesh.new()
	cyl.top_radius = 0.45
	cyl.bottom_radius = 0.5
	cyl.height = 0.15
	disc.mesh = cyl
	disc.rotation_degrees = Vector3(90, 0, 0)
	disc.material_override = glow
	disc.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	at.add_child(disc)


## Engine 1: a glow and (Medium and up) a downward flame at each `lift*`
## node, or under the belly if the model has none.
func _add_lift_engine(model: Node3D, quality: int) -> void:
	var spots: Array[Vector3] = []
	for n: Node in model.find_children("lift*", "Node3D", true, false):
		if not n is MeshInstance3D:
			spots.append((n as Node3D).position)
	if spots.is_empty():
		spots.append(Vector3(0, -0.6, 0.4))
	for at in spots:
		var vent := Node3D.new()
		vent.position = at
		# The flame script emits along +Z: turn it to point down.
		vent.rotation_degrees = Vector3(90, 0, 0)
		model.add_child(vent)
		var light := OmniLight3D.new()
		light.light_color = Color(0.5, 0.72, 1.0)
		light.omni_range = 10.0
		light.light_energy = 0.0
		vent.add_child(light)
		_lift_lights.append(light)
		if quality == Settings.Quality.LOW:
			continue
		_add_flame(vent, quality)
		_lift_flames.append(_flames.pop_back())


func _add_flame(at: Node3D, quality: int) -> void:
	var flame := GPUParticles3D.new()
	flame.amount = 64 if quality == Settings.Quality.MEDIUM else 160
	flame.lifetime = 0.16
	flame.local_coords = false
	flame.position = Vector3(0, 0, 0.2)
	var pm := ParticleProcessMaterial.new()
	pm.direction = Vector3(0, 0, 1)
	pm.spread = 4.0
	pm.gravity = Vector3.ZERO
	pm.scale_min = 0.5
	pm.scale_max = 1.0
	var ramp := Gradient.new()
	ramp.set_color(0, Color(0.55, 0.75, 1.0, 0.9))
	ramp.set_color(1, Color(0.2, 0.35, 1.0, 0.0))
	var gt := GradientTexture1D.new()
	gt.gradient = ramp
	pm.color_ramp = gt
	var curve := Curve.new()
	curve.add_point(Vector2(0, 1))
	curve.add_point(Vector2(1, 0.2))
	var ct := CurveTexture.new()
	ct.curve = curve
	pm.scale_curve = ct
	flame.process_material = pm
	var quad := QuadMesh.new()
	quad.size = Vector2(0.55, 0.55)
	var fm := StandardMaterial3D.new()
	fm.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	fm.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
	fm.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	fm.vertex_color_use_as_albedo = true
	fm.billboard_mode = BaseMaterial3D.BILLBOARD_PARTICLES
	fm.albedo_texture = _soft_dot()
	quad.material = fm
	flame.draw_pass_1 = quad
	at.add_child(flame)
	_flames.append(flame)


func _add_nav_lights(model: Node3D) -> void:
	var spots: Array = [["light_red", Vector3(-3.6, 0.1, 0.6), Color(1, 0.1, 0.05)],
		["light_green", Vector3(3.6, 0.1, 0.6), Color(0.1, 1, 0.2)],
		["light_white", Vector3(0, 0.9, 2.5), Color(1, 1, 1)]]
	for s: Array in spots:
		var anchor := model.find_child(s[0], true, false) as Node3D
		var at: Vector3 = anchor.position if anchor != null else s[1]
		var col: Color = s[2]
		var m := StandardMaterial3D.new()
		m.emission_enabled = true
		m.emission = col
		m.emission_energy_multiplier = 6.0
		m.albedo_color = Color.BLACK
		var dot := MeshInstance3D.new()
		var sphere := SphereMesh.new()
		sphere.radius = 0.06
		sphere.height = 0.12
		dot.mesh = sphere
		dot.material_override = m
		dot.position = at
		dot.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(dot)


static var _dot_tex: GradientTexture2D


static func _soft_dot() -> GradientTexture2D:
	if _dot_tex == null:
		var g := Gradient.new()
		g.set_color(0, Color(1, 1, 1, 1))
		g.set_color(1, Color(1, 1, 1, 0))
		_dot_tex = GradientTexture2D.new()
		_dot_tex.gradient = g
		_dot_tex.fill = GradientTexture2D.FILL_RADIAL
		_dot_tex.fill_from = Vector2(0.5, 0.5)
		_dot_tex.fill_to = Vector2(0.5, 0.0)
		_dot_tex.width = 64
		_dot_tex.height = 64
	return _dot_tex


## A plain stand-in hull until the Blender model is exported.
func _stand_in() -> Node3D:
	var root := Node3D.new()
	var hull := StandardMaterial3D.new()
	hull.albedo_color = Color(0.55, 0.57, 0.6)
	hull.metallic = 0.8
	hull.roughness = 0.35
	var paint := StandardMaterial3D.new()
	paint.resource_name = "paint"
	paint.albedo_color = paint_color
	paint.metallic = 0.3
	paint.roughness = 0.4
	var body := MeshInstance3D.new()
	var capsule := CapsuleMesh.new()
	capsule.radius = 0.9
	capsule.height = 7.5
	body.mesh = capsule
	body.rotation_degrees = Vector3(90, 0, 0)
	body.material_override = hull
	root.add_child(body)
	var wing := MeshInstance3D.new()
	var box := BoxMesh.new()
	box.size = Vector3(7.5, 0.18, 2.2)
	wing.mesh = box
	wing.position = Vector3(0, -0.1, 0.8)
	wing.set_surface_override_material(0, paint)
	root.add_child(wing)
	var canopy := MeshInstance3D.new()
	var dome := SphereMesh.new()
	dome.radius = 0.6
	dome.height = 1.0
	canopy.mesh = dome
	canopy.position = Vector3(0, 0.6, -1.6)
	canopy.scale = Vector3(1, 0.8, 2)
	var glass := StandardMaterial3D.new()
	glass.albedo_color = Color(0.05, 0.08, 0.1)
	glass.metallic = 1.0
	glass.roughness = 0.05
	canopy.material_override = glass
	root.add_child(canopy)
	return root
