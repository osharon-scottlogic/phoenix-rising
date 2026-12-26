class_name MenuBackdrop
extends Node3D
## Behind the main menu: the First flight valley at golden hour, seen from a
## slowly circling camera. Visual only.

const SCENARIO: String = "first-flight"

var _camera: Camera3D
var _angle: float = 0.6
var _centre: Vector3 = Vector3.ZERO
var _terrain: Terrain


func _ready() -> void:
	var scenario := ScenarioLibrary.load_scenario(SCENARIO)
	if scenario == null:
		return
	var quality := mini(AppState.settings.quality, Settings.Quality.MEDIUM)
	var atmosphere := Atmosphere.new()
	add_child(atmosphere)
	atmosphere.setup(scenario.map, quality)
	atmosphere.sun.rotation_degrees = Vector3(-14, -60, 0)
	atmosphere.sun.light_color = Color(1.0, 0.82, 0.62)
	var view := TerrainView.new()
	add_child(view)
	view.setup(scenario.map, quality)
	view.finish()
	if scenario.map.has_water:
		var water := Flight.water_mesh(scenario.map, quality)
		add_child(water)
	_terrain = Terrain.new(scenario.map.terrain)
	_centre = Vector3(scenario.goal_x * 0.3, 0, scenario.goal_z * 0.3)
	_camera = Camera3D.new()
	_camera.fov = 60
	_camera.far = 20000
	add_child(_camera)
	_camera.make_current()
	_place()


func _process(delta: float) -> void:
	_angle += delta * 0.025
	_place()


func _place() -> void:
	if _camera == null:
		return
	var r := 700.0
	var p := _centre + Vector3(cos(_angle) * r, 0, sin(_angle) * r)
	p.y = maxf(_terrain.height(p.x, p.z), 40.0) + 140.0
	var look := _centre + Vector3(0, 60, 0)
	_camera.look_at_from_position(p, look)
