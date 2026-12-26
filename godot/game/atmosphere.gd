class_name Atmosphere
extends Node3D
## Sky, sun, fog and post-processing for a map, set by the graphics quality
## (ARCHITECTURE.md section 9). Open maps get a sunlit sky with aerial haze;
## mazes get near-darkness with dusty air, lit only by lamps and the ship.
## Under water the fog closes in, as far as the map's transparency allows.

var env: Environment
var sun: DirectionalLight3D
var _map: MapDef
var _quality: int
var _underwater: bool = false


func setup(map: MapDef, quality: int) -> void:
	_map = map
	_quality = quality
	env = Environment.new()
	var in_maze := map.maze != null

	# Tone and post.
	env.tonemap_mode = Environment.TONE_MAPPER_AGX
	env.tonemap_exposure = 1.0
	env.glow_enabled = quality >= Settings.Quality.LOW
	env.glow_intensity = 0.6
	env.glow_bloom = 0.08
	env.glow_hdr_threshold = 1.2
	env.ssao_enabled = quality >= Settings.Quality.MEDIUM
	env.ssao_radius = 2.0
	env.ssao_intensity = 1.6
	env.ssil_enabled = quality >= Settings.Quality.HIGH
	env.ssr_enabled = quality >= Settings.Quality.HIGH
	env.ssr_max_steps = 48
	env.sdfgi_enabled = quality >= Settings.Quality.HIGH and not in_maze
	env.sdfgi_use_occlusion = true
	env.sdfgi_cascades = 4 if quality == Settings.Quality.HIGH else 6
	env.sdfgi_min_cell_size = 0.8

	if in_maze:
		env.background_mode = Environment.BG_COLOR
		env.background_color = Color(0.0, 0.0, 0.0)
		env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
		env.ambient_light_color = Color(0.3, 0.31, 0.34)
		env.ambient_light_energy = 1.0
		env.tonemap_exposure = 1.5
		env.fog_enabled = true
		env.fog_light_color = Color(0.02, 0.025, 0.03)
		env.fog_density = 0.0025
		env.volumetric_fog_enabled = quality >= Settings.Quality.MEDIUM
		env.volumetric_fog_density = 0.005
		env.volumetric_fog_albedo = Color(0.7, 0.66, 0.6)
		env.volumetric_fog_length = 180.0
	else:
		var sky_mat := ShaderMaterial.new()
		sky_mat.shader = preload("res://game/shaders/sky.gdshader")
		sky_mat.set_shader_parameter("cloud_quality", 2 + quality)
		var sky := Sky.new()
		sky.sky_material = sky_mat
		sky.radiance_size = Sky.RADIANCE_SIZE_128 if quality <= Settings.Quality.MEDIUM \
			else Sky.RADIANCE_SIZE_256
		sky.process_mode = Sky.PROCESS_MODE_REALTIME if quality >= Settings.Quality.HIGH \
			else Sky.PROCESS_MODE_INCREMENTAL
		env.background_mode = Environment.BG_SKY
		env.sky = sky
		env.ambient_light_source = Environment.AMBIENT_SOURCE_SKY
		env.reflected_light_source = Environment.REFLECTION_SOURCE_SKY
		# Distance haze that takes its colour from the sky.
		env.fog_enabled = true
		env.fog_mode = Environment.FOG_MODE_DEPTH
		env.fog_depth_begin = 600.0
		env.fog_depth_end = 9000.0
		env.fog_depth_curve = 1.6
		env.fog_aerial_perspective = 0.85
		env.fog_light_color = Color(0.7, 0.78, 0.88)
		env.fog_sky_affect = 0.0
		env.volumetric_fog_enabled = quality >= Settings.Quality.HIGH
		env.volumetric_fog_density = 0.0006
		env.volumetric_fog_albedo = Color(0.85, 0.88, 0.95)
		env.volumetric_fog_anisotropy = 0.6
		env.volumetric_fog_length = 600.0

	var we := WorldEnvironment.new()
	we.environment = env
	add_child(we)

	sun = DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-38, -35, 0)
	sun.light_color = Color(1.0, 0.95, 0.86)
	sun.light_energy = 0.0 if in_maze else 1.25
	sun.visible = not in_maze
	sun.shadow_enabled = true
	sun.directional_shadow_max_distance = [400.0, 900.0, 1600.0, 2400.0][quality]
	sun.directional_shadow_mode = DirectionalLight3D.SHADOW_PARALLEL_4_SPLITS
	sun.light_angular_distance = 0.5
	add_child(sun)


## Close in the fog while the camera is below the water surface.
func set_camera_height(y: float) -> void:
	if not _map.has_water:
		return
	var under := y < _map.water_height
	if under == _underwater:
		return
	_underwater = under
	if under:
		var acid := _map.water_acidity
		env.fog_mode = Environment.FOG_MODE_EXPONENTIAL
		env.fog_light_color = Color(0.04, 0.18, 0.2).lerp(Color(0.2, 0.3, 0.05), acid)
		env.fog_density = lerpf(0.12, 0.012, _map.water_transparency)
		env.fog_aerial_perspective = 0.0
		env.fog_sky_affect = 1.0
	else:
		env.fog_mode = Environment.FOG_MODE_DEPTH
		env.fog_light_color = Color(0.7, 0.78, 0.88)
		env.fog_aerial_perspective = 0.85
		env.fog_sky_affect = 0.0
