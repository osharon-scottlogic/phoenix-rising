class_name Instruments
extends Control
## The two instrument spheres in the bottom corners (GAME_MECHANICS.md 11).
##
## - Left, thrust sphere: the ship in its current pitch and roll, each
##   engine's thrust (lift in cyan, forward in orange), their total as an
##   arrow with its x, y and z parts, gravity for comparison, and a red glow
##   on the side the ship was hit from.
## - Right, sonar sphere: the ship at the centre, with ground, wall, ceiling
##   and water echoes joined into a wire mesh, and other ships within range.
##   What the sonar can sense is decided by core's Sonar.scan.
##
## Both share one frame: level with the horizon and turned with the ship's
## heading, so into the screen is where the ship is going and up is always
## up. A tick marks north. Each sphere is a small 3D scene in its own
## SubViewport, over a round glass backdrop.

const MARGIN: float = 16.0
## Camera offset from a sphere's centre: behind, right and above, so the
## forward axis still shows as a slanted line.
const EYE := Vector3(1.7, 1.5, 2.5)
const HIT_GLOW: float = 1.5
const THRUST_COLOUR := Color(0.6, 0.85, 1.0)
const SONAR_COLOUR := Color(0.5, 1.0, 0.7)
const LIFT_COLOUR := Color(0.3, 0.95, 1.0)
const PUSH_COLOUR := Color(1.0, 0.6, 0.2)
const MODEL_PATH: String = "res://assets/ships/pixie.glb"
const SHIP_SCALE: float = 0.09

var session: Session
var quality: int = Settings.Quality.MEDIUM
var tuning: Tuning = Tuning.new()

var _thrust: _Sphere
var _sonar: _Sphere
var _ship_model: Node3D
var _hits: Array[_Hit] = []
var _scan: Sonar.Scan = Sonar.Scan.new()
var _scan_age: float = 1e9
var _neighbours: Array[PackedInt32Array] = []
## The scan runs on a worker thread, with its own terrain (the terrain keeps a
## height cache, so it isn't shared with the main thread).
var _ground: Terrain
var _task: int = -1
var _pending: Sonar.Scan


class _Hit:
	var from: Vector3
	var strength: float
	var age: float = 0.0


## One sphere: the round backdrop, its viewport and the lines in it.
class _Sphere:
	var root: Control
	var backdrop: _Backdrop
	var container: SubViewportContainer
	var viewport: SubViewport
	var lines: LineSketch
	var label: Label


class _Backdrop:
	extends Control
	var rim: Color = Color.WHITE

	func _draw() -> void:
		var r := size.x / 2.0
		draw_circle(Vector2(r, r), r, Color(0.02, 0.04, 0.06, 0.72))
		draw_arc(Vector2(r, r), r - 1.5, 0.0, TAU, 96, Color(rim, 0.85), 2.0, true)


func _ready() -> void:
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	_thrust = _make_sphere(THRUST_COLOUR)
	_sonar = _make_sphere(SONAR_COLOUR)
	_neighbours = Sonar.ray_neighbours()
	if session != null:
		_ground = Terrain.new(session.scenario.map.terrain)
	if quality >= Settings.Quality.MEDIUM and ResourceLoader.exists(MODEL_PATH):
		var scene: PackedScene = load(MODEL_PATH)
		_ship_model = scene.instantiate()
		# The 12 m hull shown about 1.1 sphere radii long.
		_ship_model.scale = Vector3.ONE * SHIP_SCALE
		_thrust.viewport.add_child(_ship_model)
	get_viewport().size_changed.connect(_layout)
	_layout()


func _make_sphere(rim: Color) -> _Sphere:
	var s := _Sphere.new()
	s.root = Control.new()
	s.root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(s.root)
	s.backdrop = _Backdrop.new()
	s.backdrop.rim = rim
	s.backdrop.mouse_filter = Control.MOUSE_FILTER_IGNORE
	s.root.add_child(s.backdrop)
	s.container = SubViewportContainer.new()
	s.container.stretch = true
	s.container.mouse_filter = Control.MOUSE_FILTER_IGNORE
	s.root.add_child(s.container)
	s.viewport = SubViewport.new()
	s.viewport.own_world_3d = true
	s.viewport.transparent_bg = true
	s.viewport.msaa_3d = Viewport.MSAA_DISABLED if quality == Settings.Quality.LOW \
		else Viewport.MSAA_4X
	s.viewport.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	s.container.add_child(s.viewport)
	var cam := Camera3D.new()
	cam.fov = 40.0
	cam.position = EYE
	s.viewport.add_child(cam)
	cam.look_at(Vector3.ZERO, Vector3.UP)
	cam.current = true
	var env := Environment.new()
	env.background_mode = Environment.BG_CLEAR_COLOR
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color(0.55, 0.6, 0.68)
	env.ambient_light_energy = 0.8
	env.tonemap_mode = Environment.TONE_MAPPER_AGX
	var world_env := WorldEnvironment.new()
	world_env.environment = env
	s.viewport.add_child(world_env)
	var sun := DirectionalLight3D.new()
	sun.rotation = Vector3(-0.9, 0.6, 0.0)
	sun.light_energy = 1.6
	s.viewport.add_child(sun)
	s.lines = LineSketch.new()
	s.viewport.add_child(s.lines)
	s.label = Label.new()
	s.label.add_theme_font_size_override("font_size", 13)
	s.label.add_theme_color_override("font_color", rim)
	s.label.add_theme_color_override("font_shadow_color", Color(0, 0, 0, 0.8))
	s.label.add_theme_constant_override("shadow_offset_x", 1)
	s.label.add_theme_constant_override("shadow_offset_y", 1)
	s.root.add_child(s.label)
	return s


func _layout() -> void:
	var view := get_viewport_rect().size
	var side := clampf(minf(view.x, view.y) * 0.26, 110.0, 230.0)
	var fits := view.x >= 2.0 * (side + MARGIN) + 40.0 and view.y >= side + 2.0 * MARGIN + 40.0
	for pair: Array in [[_thrust, true], [_sonar, false]]:
		var s: _Sphere = pair[0]
		var left: bool = pair[1]
		s.root.visible = fits
		var x := MARGIN if left else view.x - MARGIN - side
		s.root.position = Vector2(x, view.y - MARGIN - side)
		s.root.size = Vector2(side, side)
		s.backdrop.size = Vector2(side, side)
		s.container.size = Vector2(side, side)
		s.label.position = Vector2(4.0, -40.0)
		s.label.size = Vector2(side, 36.0)
		s.label.horizontal_alignment = HORIZONTAL_ALIGNMENT_LEFT if left \
			else HORIZONTAL_ALIGNMENT_RIGHT
		s.backdrop.queue_redraw()


## A hit from world direction `from`.
func hit(damage: float, from: Vector3) -> void:
	if from.length() > 1e-4:
		var h := _Hit.new()
		h.from = from
		h.strength = minf(0.45 + damage * 6.0, 1.0)
		_hits.append(h)


func _process(delta: float) -> void:
	var me := session.me() if session != null else null
	_age_hits(delta)
	if me == null:
		_thrust.lines.begin()
		_thrust.lines.finish()
		_sonar.lines.begin()
		_sonar.lines.finish()
		return
	var frame := frame_of(me.rotation)
	_scan_age += delta
	var interval := 0.2 if quality == Settings.Quality.LOW else 0.1
	if _task >= 0 and WorkerThreadPool.is_task_completed(_task):
		WorkerThreadPool.wait_for_task_completion(_task)
		_task = -1
		_scan = _pending
	if _scan_age >= interval and _task < 0:
		_scan_age = 0.0
		_start_scan(me)
	_draw_thrust(me, frame)
	_draw_sonar(me, frame)


func _age_hits(delta: float) -> void:
	var kept: Array[_Hit] = []
	for h in _hits:
		h.age += delta
		if h.age < HIT_GLOW:
			kept.append(h)
	_hits = kept


## World-to-display rotation: level, turned with the ship's heading.
static func frame_of(ship: Quaternion) -> Basis:
	var fwd := ship * Vector3.FORWARD
	var flat := Vector3(fwd.x, 0.0, fwd.z)
	if flat.length() <= 0.2:
		# Nose straight up or down: go by where the belly faces.
		var up := ship * Vector3.UP
		flat = -Vector3(up.x, 0.0, up.z) * signf(fwd.y)
	if flat.length() < 1e-6:
		return Basis.IDENTITY
	var yaw := atan2(-flat.x, -flat.z)
	return Basis(Vector3.UP, yaw).inverse()


func _start_scan(me: ShipSnapshot) -> void:
	var others: Array[Sonar.Contact] = []
	for id: int in session.ships:
		var s := session.ships[id]
		if id != me.id and not s.destroyed:
			others.append(Sonar.Contact.new(Sonar.ContactKind.SHIP, id, s.position))
	var map := session.scenario.map
	var origin := me.position
	var reach := Sonar.range_of(tuning)
	_task = WorkerThreadPool.add_task(func() -> void:
		_pending = Sonar.scan(map, _ground, origin, reach, others), false, "sonar")


func _exit_tree() -> void:
	if _task >= 0:
		WorkerThreadPool.wait_for_task_completion(_task)
		_task = -1


func _shell(l: LineSketch, colour: Color, frame: Basis) -> void:
	var dim := Color(colour, 0.25)
	l.circle(Vector3.ZERO, EYE.normalized(), 1.0, colour, 72)
	l.circle(Vector3.ZERO, Vector3.UP, 1.0, dim, 64)
	l.circle(Vector3.ZERO, Vector3.RIGHT, 1.0, dim, 48)
	# North: a tick on the horizon and a little "N".
	var n := frame * Vector3.FORWARD
	n = Vector3(n.x, 0.0, n.z).normalized()
	var white := Color(1, 1, 1, 0.8)
	l.line(n * 0.9, n * 1.1, white)
	var cam := Basis.looking_at(-EYE, Vector3.UP)
	var right := cam.x * 0.07
	var up := cam.y * 0.09
	var at := n * 1.22
	l.strip(PackedVector3Array([at - right - up, at - right + up, at + right - up, at + right + up]), white)


func _draw_thrust(me: ShipSnapshot, frame: Basis) -> void:
	var l := _thrust.lines
	l.begin()
	_shell(l, THRUST_COLOUR, frame)
	var attitude := frame * Basis(me.rotation)
	if _ship_model != null:
		_ship_model.basis = attitude.scaled(Vector3.ONE * SHIP_SCALE)
	else:
		_wire_ship(l, attitude)
	var facing := EYE.normalized()
	var full := tuning.max_thrust() / 0.95
	var t := frame * me.thrust() / full
	if t.length() > 1e-3:
		l.arrow(Vector3.ZERO, t, Color.WHITE, 0.12, facing)
		for part: Array in [[Vector3(t.x, 0, 0), Color(1.0, 0.3, 0.3)],
				[Vector3(0, t.y, 0), Color(0.3, 1.0, 0.4)],
				[Vector3(0, 0, t.z), Color(0.35, 0.6, 1.0)]]:
			var v: Vector3 = part[0]
			if v.length() > 0.02:
				l.arrow(Vector3.ZERO, v, part[1], 0.08, facing)
	# Each engine on its own: lift (engine 1) and forward (engine 2).
	for engine: Array in [[me.lift, LIFT_COLOUR], [me.push, PUSH_COLOUR]]:
		var e := frame * (engine[0] as Vector3) / full
		if e.length() > 0.02:
			l.arrow(Vector3.ZERO, e, engine[1], 0.1, facing)
	var gravity := FlightModel.G * session.scenario.map.gravity / full
	if gravity > 0.0:
		l.arrow(Vector3.ZERO, Vector3.DOWN * gravity, Color(0.7, 0.7, 0.7, 0.6), 0.08, facing)
	for h in _hits:
		var d := (frame * h.from).normalized()
		var a := h.strength * (1.0 - h.age / HIT_GLOW)
		for i in 9:
			var angle := 0.04 + i * 0.06
			l.circle(d * cos(angle), d, sin(angle), Color(1.0, 0.1, 0.05, a * (1.0 - i * 0.1)), 32)
	l.finish()
	var shown := frame * me.thrust()
	_thrust.label.text = "THRUST m/s²  %s\nx %+5.1f  y %+5.1f  z %+5.1f" % [
		Hud.engine_label(me, tuning), shown.x, shown.y, -shown.z]


func _wire_ship(l: LineSketch, attitude: Basis) -> void:
	var s := 0.5
	var p := func(v: Vector3) -> Vector3: return attitude * (v * s)
	var nose: Vector3 = p.call(Vector3(0, 0, -0.9))
	var tail: Vector3 = p.call(Vector3(0, 0, 0.55))
	var lw: Vector3 = p.call(Vector3(-0.8, -0.05, 0.3))
	var rw: Vector3 = p.call(Vector3(0.8, -0.05, 0.3))
	var fin: Vector3 = p.call(Vector3(0, 0.35, 0.55))
	var mid: Vector3 = p.call(Vector3(0, 0, 0.2))
	var hull := Color(1.0, 0.55, 0.25)
	l.strip(PackedVector3Array([nose, lw, tail, rw, nose]), hull)
	l.line(nose, tail, hull)
	l.strip(PackedVector3Array([tail, fin, mid]), Color(1.0, 0.9, 0.5))


func _draw_sonar(me: ShipSnapshot, frame: Basis) -> void:
	var l := _sonar.lines
	var range_m := Sonar.range_of(tuning)
	l.begin()
	_shell(l, SONAR_COLOUR, frame)
	for r: float in [1.0 / 3.0, 2.0 / 3.0]:
		l.circle(Vector3.ZERO, Vector3.UP, r, Color(SONAR_COLOUR, 0.15), 48)
	var nose := frame * (me.rotation * Vector3.FORWARD) * 0.12
	l.line(-nose * 0.5, nose, Color.WHITE)
	var map := session.scenario.map
	if map.maze != null:
		_tunnel_faces(l, me.position, frame, range_m, map.maze)
	else:
		_echo_mesh(l, me.position, frame, range_m)
	var ships := 0
	for c: Sonar.Contact in _scan.contacts:
		if c.kind != Sonar.ContactKind.SHIP:
			continue
		var other: ShipSnapshot = session.ships.get(c.id)
		if other == null:
			continue
		ships += 1
		var d := frame * (other.position - me.position) / range_m
		if d.length() > 1.0:
			continue
		var colour := Color(1.0, 0.45, 0.2)
		l.circle(d, EYE.normalized(), 0.07, colour, 16)
		var foot := Vector3(d.x, 0.0, d.z)
		l.line(d, foot, Color(colour, 0.5))
		l.circle(foot, Vector3.UP, 0.035, Color(colour, 0.5), 12)
	l.finish()
	var nearest := INF
	for e: Sonar.Echo in _scan.echoes:
		if e.surface != Sonar.Surface.WATER:
			nearest = minf(nearest, e.position.distance_to(me.position))
	var near := "surface %.0f m" % nearest if nearest < INF else "clear"
	_sonar.label.text = "SONAR %.0f m\n%d ship%s  %s" % [range_m, ships, "" if ships == 1 else "s", near]


func _echo_mesh(l: LineSketch, at: Vector3, frame: Basis, range_m: float) -> void:
	var solid: Array = []
	var water: Array = []
	solid.resize(Sonar.RAYS)
	water.resize(Sonar.RAYS)
	for e: Sonar.Echo in _scan.echoes:
		var d := frame * (e.position - at) / range_m
		var n := frame * e.normal
		var slot := water if e.surface == Sonar.Surface.WATER else solid
		slot[e.ray] = [d, n, echo_colour(e.surface, d.length(), n)]
	var spacing := sqrt(4.0 * PI / Sonar.RAYS)
	for layer: Array in [solid, water]:
		for i in Sonar.RAYS:
			if layer[i] == null:
				continue
			var ea: Array = layer[i]
			var a: Vector3 = ea[0]
			if a.length() > 1.0:
				continue
			for j in _neighbours[i]:
				if layer[j] == null:
					continue
				var eb: Array = layer[j]
				var b: Vector3 = eb[0]
				if b.length() > 1.0:
					continue
				if a.distance_to(b) > spacing * 2.5 * maxf(a.length(), b.length()) + 0.04:
					continue
				if not same_face(a, ea[1], b, eb[1]):
					continue
				l.line(a, b, ea[2], eb[2])


## Outline every rock face an echo landed on, clipped to the range. Maze
## walls are flat squares on a grid, so this draws exactly what is there.
func _tunnel_faces(l: LineSketch, at: Vector3, frame: Basis, range_m: float, maze: Maze) -> void:
	var s := maze.cell_size
	var seen: Dictionary[String, bool] = {}
	for e: Sonar.Echo in _scan.echoes:
		if e.surface == Sonar.Surface.WATER:
			continue
		var n := e.normal
		var axis := -1
		for i in 3:
			if absf(n[i]) > 0.99:
				axis = i
		if axis < 0:
			continue
		var cell := maze.cell(e.position - n * 0.05)
		var positive := n[axis] > 0.0
		var key := "%s/%d/%s" % [cell, axis, positive]
		if seen.has(key):
			continue
		seen[key] = true
		var base := maze.origin + Vector3(cell) * s
		if positive:
			base[axis] += s
		var du := Vector3.ZERO
		var dv := Vector3.ZERO
		du[(axis + 1) % 3] = s
		dv[(axis + 2) % 3] = s
		var corners: Array[Vector3] = [base, base + du, base + du + dv, base + dv]
		var shown_n := frame * n
		for k in 4:
			var ca := corners[k]
			var cb := corners[(k + 1) % 4]
			for p in 8:
				var da := frame * (ca.lerp(cb, p / 8.0) - at) / range_m
				var db := frame * (ca.lerp(cb, (p + 1) / 8.0) - at) / range_m
				if da.length() > 1.0 or db.length() > 1.0:
					continue
				l.line(da, db, echo_colour(e.surface, da.length(), shown_n),
					echo_colour(e.surface, db.length(), shown_n))


## True when two echoes (positions and normals in the display frame) lie on
## one face: facing the same way and in roughly the same plane.
static func same_face(a: Vector3, na: Vector3, b: Vector3, nb: Vector3) -> bool:
	var off_plane := maxf(absf((b - a).dot(na)), absf((a - b).dot(nb)))
	return na.dot(nb) > 0.9 and off_plane < 0.25 * a.distance_to(b) + 0.01


## Echo colour by surface, shaded by which way the face points so floors,
## walls and ceilings read apart, and fading towards the edge of the range.
static func echo_colour(surface: int, distance: float, normal: Vector3) -> Color:
	var fade := clampf(1.15 - distance, 0.25, 1.0)
	var shade := 0.55 + 0.45 * maxf(normal.dot(Vector3(0.35, 1.0, 0.55).normalized()), 0.0)
	var c: Color
	match surface:
		Sonar.Surface.GROUND:
			c = Color(0.4, 1.0, 0.45, 0.9)
		Sonar.Surface.WATER:
			c = Color(0.3, 0.6, 1.0, 0.7)
		_:
			c = Color(1.0, 0.75, 0.3, 0.95)
	return Color(c.r * shade, c.g * shade, c.b * shade, c.a * fade)
