class_name MainMenu
extends Control
## The main menu: pick a scenario and fly, change settings, or quit. Asks
## AppState to change state; never touches the world.

## Multiplayer: a session the arena has welcomed, ready to fly.
signal remote_ready(session: Session)

## Shown under the title, e.g. why a multiplayer game ended.
var notice: String = ""

var _selected: String = ""
var _description: Label


func _ready() -> void:
	var box := UiTheme.centred_panel(self, 560)
	box.add_child(UiTheme.title("PHOENIX RISING", 44))
	if notice != "":
		var n := UiTheme.dim(notice)
		n.add_theme_color_override("font_color", UiTheme.ACCENT)
		box.add_child(n)
	box.add_child(UiTheme.dim("Choose a scenario"))
	var group := ButtonGroup.new()
	for id in ScenarioLibrary.IDS:
		var s := ScenarioLibrary.load_scenario(id)
		if s == null:
			continue
		var b := Button.new()
		b.text = s.name
		b.toggle_mode = true
		b.button_group = group
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		b.pressed.connect(_select.bind(id, s.description))
		b.name = id
		box.add_child(b)
		if id == AppState.scenario_id:
			b.button_pressed = true
			_select(id, s.description)
	_description = UiTheme.dim("")
	_description.custom_minimum_size = Vector2(0, 48)
	box.add_child(_description)
	if _selected != "":
		_description.text = ScenarioLibrary.load_scenario(_selected).description
	var fly := Button.new()
	fly.text = "Fly"
	fly.name = "Fly"
	fly.pressed.connect(func() -> void: AppState.start_flight(_selected))
	box.add_child(fly)
	var multi := Button.new()
	multi.text = "Multiplayer"
	multi.name = "Multiplayer"
	multi.pressed.connect(func() -> void:
		var join := JoinScreen.new()
		join.ready_to_fly.connect(func(s: Session) -> void: remote_ready.emit(s))
		add_child(join))
	box.add_child(multi)
	var settings := Button.new()
	settings.text = "Settings"
	settings.pressed.connect(func() -> void: add_child(SettingsMenu.new()))
	box.add_child(settings)
	var quit := Button.new()
	quit.text = "Quit"
	quit.pressed.connect(func() -> void: get_tree().quit())
	box.add_child(quit)
	fly.grab_focus.call_deferred()


func _select(id: String, description: String) -> void:
	_selected = id
	if _description != null:
		_description.text = description
