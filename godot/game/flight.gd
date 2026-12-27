class_name Flight
extends Node3D
## One flight: builds the world for the session's scenario, then each fixed
## tick reads the controls, steps the session and places ships and camera.
## Glue only: every rule runs in the server behind the session.

signal finished

const PAINTS: Array[Color] = [Color(0.75, 0.18, 0.12), Color(0.15, 0.42, 0.8),
	Color(0.85, 0.65, 0.12), Color(0.2, 0.6, 0.3), Color(0.6, 0.25, 0.7), Color(0.9, 0.9, 0.9)]

var session: Session
var input := PilotInput.new()
## Let a scripted pilot fly instead of the player (demos, screenshots).
var autofly: bool = false
var quality: int = Settings.Quality.MEDIUM
var camera: ChaseCamera
var atmosphere: Atmosphere
var hud: Hud
var instruments: Instruments
var _ships: Dictionary[int, ShipView] = {}
## Ship types seen in snapshots, by id, for their models and lengths.
var _ship_defs: Dictionary[String, ShipDef] = {}
var _terrain: Terrain
var _world: Node3D


func start(p_session: Session, p_quality: int, invert_pitch: bool) -> void:
	session = p_session
	quality = p_quality
	input.invert_pitch = invert_pitch
	session.ship_choice = AppState.settings.ship
	session.join(AppState.settings.display_name)
	var tuning := session.ship_def.tuning
	var scenario := session.scenario
	var map := scenario.map
	_terrain = Terrain.new(map.terrain)

	atmosphere = Atmosphere.new()
	add_child(atmosphere)
	atmosphere.setup(map, quality)

	_world = Node3D.new()
	add_child(_world)
	if map.maze == null:
		var terrain_view := TerrainView.new()
		_world.add_child(terrain_view)
		terrain_view.setup(map, quality)
		terrain_view.finish()
		if map.has_water:
			_world.add_child(water_mesh(map, quality))
		_world.add_child(_walls(map))
	else:
		var maze_view := MazeView.new()
		_world.add_child(maze_view)
		maze_view.setup(map.maze, quality)

	var beacon := TargetBeacon.new()
	_world.add_child(beacon)
	beacon.setup(scenario.goal_radius, map.maze != null)
	beacon.global_position = session.target

	camera = ChaseCamera.new()
	camera.maze = map.maze
	camera.ship_length = tuning.length
	add_child(camera)
	camera.make_current()

	var layer := CanvasLayer.new()
	add_child(layer)
	hud = Hud.new()
	hud.camera = camera
	hud.map = map
	hud.ground = _terrain
	hud.target = session.target
	hud.target_radius = scenario.goal_radius
	hud.tuning = tuning
	layer.add_child(hud)
	instruments = Instruments.new()
	instruments.session = session
	instruments.tuning = tuning
	instruments.quality = quality
	layer.add_child(instruments)

	session.impact.connect(_on_impact)
	session.target_reached.connect(_on_target_reached)
	session.destroyed.connect(_on_destroyed)
	session.refused.connect(func(reason: String) -> void: hud.show_message("Refused", reason))
	_place()
	reset_physics_interpolation()


func _physics_process(delta: float) -> void:
	if session == null:
		return
	var controls := input.read(delta)
	var me_before := session.me()
	if autofly and me_before != null:
		controls = Bot.steer(me_before, session.target, _terrain,
			session.scenario.map.water_or_floor(), session.input_tick, 0)
	session.tick(controls)
	_place()
	var me := session.me()
	hud.show_ship(me)
	atmosphere.set_camera_height(camera.global_position.y)


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("release"):
		input.release()
		Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
	elif event is InputEventMouseButton and (event as InputEventMouseButton).pressed:
		input.captured = true
	elif event.is_action_pressed("restart") and session.finished:
		restart()


func _notification(what: int) -> void:
	if what == NOTIFICATION_APPLICATION_FOCUS_OUT:
		input.release()


func restart() -> void:
	session.restart()
	hud.show_message("")
	session.receive()
	_place()
	reset_physics_interpolation()


func _place() -> void:
	for id: int in session.ships:
		var snap := session.ships[id]
		var view: ShipView = _ships.get(id)
		if view == null:
			view = ShipView.new()
			_world.add_child(view)
			var def := _ship_def(snap.type)
			view.setup(def.model, PAINTS[(id - 1) % PAINTS.size()], quality,
				session.scenario.map.maze != null, def.tuning.length)
			_ships[id] = view
			view.show_snapshot(snap)
			view.reset_physics_interpolation()
		view.show_snapshot(snap)
	for id: int in _ships.keys():
		if not session.ships.has(id):
			_ships[id].queue_free()
			_ships.erase(id)
	var mine: ShipView = _ships.get(session.ship_id)
	var me := session.me()
	if mine != null and me != null:
		camera.follow(mine.global_position, me.aim_basis())


func _ship_def(type: String) -> ShipDef:
	if type == session.ship_def.id:
		return session.ship_def
	if not _ship_defs.has(type):
		var def := ScenarioLibrary.load_ship(type) if type != "" else null
		_ship_defs[type] = def if def != null else ShipDef.baseline()
	return _ship_defs[type]


func _on_impact(damage: float, water: bool, from: Vector3) -> void:
	camera.shake(damage * (0.4 if water else 1.0))
	hud.flash_hit(damage, from)
	instruments.hit(damage, from)


func _on_target_reached(seconds: float) -> void:
	hud.show_message("Target reached in %.1f s" % seconds, "Press R to fly again, Esc then P for the menu")


func _on_destroyed() -> void:
	hud.show_message("Ship destroyed", "Press R to try again")


func _exit_tree() -> void:
	if session != null:
		session.close()


static func water_mesh(map: MapDef, quality: int) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var plane := PlaneMesh.new()
	plane.size = Vector2(TerrainView.HORIZON * 2.0, TerrainView.HORIZON * 2.0)
	plane.subdivide_width = 32
	plane.subdivide_depth = 32
	mi.mesh = plane
	mi.position = Vector3(0, map.water_height, 0)
	var mat := ShaderMaterial.new()
	mat.shader = preload("res://game/shaders/water.gdshader")
	mat.set_shader_parameter("acidity", map.water_acidity)
	mat.set_shader_parameter("transparency", map.water_transparency)
	mat.set_shader_parameter("wave_a", TerrainView._noise_texture(31, 0.02, true))
	mat.set_shader_parameter("wave_b", TerrainView._noise_texture(32, 0.035, true))
	mat.set_shader_parameter("refraction", quality >= Settings.Quality.MEDIUM)
	mi.material_override = mat
	mi.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	return mi


## The map's edge walls: a faint energy curtain, only visible up close.
func _walls(map: MapDef) -> Node3D:
	var root := Node3D.new()
	var mat := ShaderMaterial.new()
	mat.shader = preload("res://game/shaders/barrier.gdshader")
	var hx := map.size.x / 2.0
	var hz := map.size.z / 2.0
	var h := map.size.y
	var sides: Array = [[Vector3(hx, h / 2, 0), 90.0, map.size.z], [Vector3(-hx, h / 2, 0), -90.0, map.size.z],
		[Vector3(0, h / 2, hz), 0.0, map.size.x], [Vector3(0, h / 2, -hz), 180.0, map.size.x]]
	for s: Array in sides:
		var mi := MeshInstance3D.new()
		var quad := QuadMesh.new()
		quad.size = Vector2(float(s[2]), h)
		mi.mesh = quad
		mi.position = s[0]
		mi.rotation_degrees = Vector3(0, float(s[1]), 0)
		mi.material_override = mat
		mi.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		root.add_child(mi)
	return root
