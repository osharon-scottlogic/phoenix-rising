class_name Hud
extends Control
## The flight HUD: the crosshair (where the ship is heading) and a ring where
## it is actually moving, speed with the engine change-over speed, what the
## engines are doing, climb, height, fuel and shield, drift state, the way to
## the target (a box around it on screen, an arrow at the screen edge
## when it is off screen) and a red edge flash on hits. Reads what the
## server reported; decides nothing.

const RED := Color(1.0, 0.18, 0.12)
const AMBER := Color(1.0, 0.75, 0.3)
const TEXT := Color(0.88, 0.95, 1.0)
const CROSSHAIR := Color(0.75, 1.0, 0.85, 0.9)
const MIN_BOX: float = 28.0
## Far enough along the crosshair that the camera offset doesn't show.
const AIM_DISTANCE: float = 5000.0
const EDGE_MARGIN: float = 40.0

var camera: Camera3D
var map: MapDef
var ground: Ground
var target: Vector3
var target_radius: float = 25.0
var tuning: Tuning = Tuning.new()

var _panel: Label
var _message: Label
var _hint: Label
var _target_label: Label
var _fuel: ProgressBar
var _shield: ProgressBar
var _snap: ShipSnapshot
var _hit: float = 0.0
var _hit_dir: Vector2 = Vector2.ZERO


func _ready() -> void:
	set_anchors_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	var box := VBoxContainer.new()
	box.position = Vector2(28, 24)
	box.add_theme_constant_override("separation", 6)
	add_child(box)
	_panel = _label(18, HORIZONTAL_ALIGNMENT_LEFT)
	box.add_child(_panel)
	_fuel = _bar("FUEL", Color(0.95, 0.7, 0.25), box)
	_shield = _bar("SHIELD", Color(0.35, 0.75, 1.0), box)
	_message = _label(40, HORIZONTAL_ALIGNMENT_CENTER)
	_message.set_anchors_and_offsets_preset(Control.PRESET_CENTER_TOP)
	_message.position.y = 140
	_message.grow_horizontal = Control.GROW_DIRECTION_BOTH
	add_child(_message)
	_hint = _label(18, HORIZONTAL_ALIGNMENT_CENTER)
	_hint.set_anchors_and_offsets_preset(Control.PRESET_CENTER_TOP)
	_hint.position.y = 200
	_hint.grow_horizontal = Control.GROW_DIRECTION_BOTH
	add_child(_hint)
	_target_label = _label(16, HORIZONTAL_ALIGNMENT_CENTER)
	_target_label.add_theme_color_override("font_color", RED)
	add_child(_target_label)


func _label(size: int, align: HorizontalAlignment) -> Label:
	var l := Label.new()
	l.horizontal_alignment = align
	l.add_theme_font_size_override("font_size", size)
	l.add_theme_color_override("font_color", TEXT)
	l.add_theme_color_override("font_shadow_color", Color(0, 0, 0, 0.8))
	l.add_theme_constant_override("shadow_offset_x", 2)
	l.add_theme_constant_override("shadow_offset_y", 2)
	l.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return l


func _bar(title: String, col: Color, parent: Control) -> ProgressBar:
	var row := HBoxContainer.new()
	var name_label := _label(14, HORIZONTAL_ALIGNMENT_LEFT)
	name_label.text = title
	name_label.custom_minimum_size = Vector2(70, 0)
	row.add_child(name_label)
	var bar := ProgressBar.new()
	bar.custom_minimum_size = Vector2(200, 12)
	bar.max_value = 1.0
	bar.show_percentage = false
	var fill := StyleBoxFlat.new()
	fill.bg_color = col
	var back := StyleBoxFlat.new()
	back.bg_color = Color(0, 0, 0, 0.45)
	back.border_color = Color(col.r, col.g, col.b, 0.6)
	back.set_border_width_all(1)
	bar.add_theme_stylebox_override("fill", fill)
	bar.add_theme_stylebox_override("background", back)
	row.add_child(bar)
	parent.add_child(row)
	return bar


func show_ship(s: ShipSnapshot) -> void:
	_snap = s
	if s == null:
		return
	var speed := s.velocity.length()
	var warn := "  ! JITTER" if speed > tuning.max_speed * tuning.jitter_start else ""
	var switch_at := tuning.forward_min_speed if s.engine != ShipState.Drive.LIFT \
		else tuning.lift_top_speed
	var drift := "ready"
	if s.drifting:
		drift = "DRIFTING"
	elif s.drift_cooldown > 0.0:
		drift = "cooldown %.1fs" % s.drift_cooldown
	var lines: Array[String] = [
		"SPEED  %5.0f m/s%s" % [speed, warn],
		"SET    %5.0f m/s   switch at %.0f" % [s.speed_cmd, switch_at],
		"ENGINE %s" % engine_label(s, tuning),
		"CLIMB  %+5.0f m/s" % s.velocity.y,
	]
	if map.maze == null:
		lines.append("HEIGHT %5.0f m" % (s.position.y - maxf(ground.height(s.position.x, s.position.z),
			map.water_or_floor())))
	lines.append("DRIFT  %s" % drift)
	if s.underwater:
		lines.append("UNDERWATER" + ("  ACID" if map.water_acidity > 0.0 else ""))
	_panel.text = "\n".join(lines)
	_fuel.value = s.fuel
	_shield.value = s.health


## What the engines are doing: LIFT, FWD, BOTH, SWITCH or FLIP.
static func engine_label(s: ShipSnapshot, t: Tuning) -> String:
	if s.switching:
		return "SWITCH"
	match s.engine:
		ShipState.Drive.FORWARD:
			return "BOTH" if t.both_engines else "FWD"
		ShipState.Drive.FLIP:
			return "FLIP"
	return "LIFT"


func show_message(text: String, hint: String = "") -> void:
	_message.text = text
	_hint.text = hint


## A hit from world direction `from`, as seen from the camera.
func flash_hit(damage: float, from: Vector3) -> void:
	_hit = minf(1.0, 0.35 + damage * 6.0)
	if camera != null:
		var local := camera.global_basis.inverse() * from
		_hit_dir = Vector2(local.x, -local.y).normalized()


func _process(delta: float) -> void:
	_hit = maxf(_hit - delta / 1.2, 0.0)
	queue_redraw()


func _draw() -> void:
	if _hit > 0.0:
		_draw_hit()
	if camera == null or _snap == null:
		_target_label.visible = false
		return
	_draw_crosshair()
	var rect := get_viewport_rect()
	var dist := _snap.position.distance_to(target)
	var label := "%.0f m" % dist
	var behind := camera.is_position_behind(target)
	var p := camera.unproject_position(target)
	var on_screen := not behind and rect.grow(-EDGE_MARGIN).has_point(p)
	if on_screen:
		# Box sized to the target's radius at its distance.
		var edge := camera.unproject_position(target + camera.global_basis.x * target_radius)
		var half := maxf((edge - p).length(), MIN_BOX / 2.0)
		draw_rect(Rect2(p - Vector2(half, half), Vector2(half, half) * 2.0), RED, false, 2.0)
		_target_label.position = p + Vector2(-60, -half - 26)
	else:
		var centre := rect.size / 2.0
		var dir := p - centre
		if behind:
			dir = -dir
		if dir.length() < 1.0:
			dir = Vector2(0, -1)
		dir = dir.normalized()
		var half_size := centre - Vector2(EDGE_MARGIN, EDGE_MARGIN)
		var k := minf(half_size.x / maxf(absf(dir.x), 1e-4), half_size.y / maxf(absf(dir.y), 1e-4))
		var tip := centre + dir * k
		var side := dir.orthogonal() * 13.0
		var arrow := PackedVector2Array([tip, tip - dir * 26.0 + side, tip - dir * 18.0,
			tip - dir * 26.0 - side])
		draw_colored_polygon(arrow, RED)
		draw_polyline(arrow + PackedVector2Array([tip]), Color(0, 0, 0, 0.6), 1.5)
		_target_label.position = tip - dir * 50.0 - Vector2(60, 10)
	_target_label.size = Vector2(120, 20)
	_target_label.text = label
	_target_label.visible = true


func _draw_hit() -> void:
	var rect := get_viewport_rect()
	var c := rect.size / 2.0
	var col := Color(1, 0.05, 0.02, 0.55 * _hit)
	var reach := minf(rect.size.x, rect.size.y) * 0.5
	var dir := _hit_dir if _hit_dir != Vector2.ZERO else Vector2(0, 1)
	var p := c + dir * reach * 0.9
	for i in 6:
		draw_circle(p, reach * (0.15 + i * 0.07), Color(col.r, col.g, col.b, col.a / (i + 1.5)))


## The crosshair, where the ship is heading, and a small ring where it is
## actually moving (when that is on screen).
func _draw_crosshair() -> void:
	var from := camera.global_position
	var aim := _snap.aim_basis() * Vector3.FORWARD
	var c := camera.unproject_position(from + aim * AIM_DISTANCE)
	const GAP := 6.0
	const ARM := 12.0
	for d: Vector2 in [Vector2.LEFT, Vector2.RIGHT, Vector2.UP, Vector2.DOWN]:
		draw_line(c + d * GAP, c + d * (GAP + ARM), Color(0, 0, 0, 0.5), 4.0)
		draw_line(c + d * GAP, c + d * (GAP + ARM), CROSSHAIR, 2.0)
	draw_circle(c, 1.5, CROSSHAIR)
	if _snap.velocity.length() > 2.0:
		var moving := from + _snap.velocity.normalized() * AIM_DISTANCE
		if not camera.is_position_behind(moving):
			var p := camera.unproject_position(moving)
			if get_viewport_rect().has_point(p):
				draw_arc(p, 7.0, 0.0, TAU, 20, Color(CROSSHAIR, 0.6), 1.5)
