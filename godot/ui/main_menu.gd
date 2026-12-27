class_name MainMenu
extends Control
## The main menu: pick a scenario and a ship and fly, change settings, or
## quit. Asks AppState to change state; never touches the world.

## Multiplayer: a session the arena has welcomed, ready to fly.
signal remote_ready(session: Session)

## Shown under the title, e.g. why a multiplayer game ended.
var notice: String = ""

var _selected: String = ""
var _description: Label
var _ship_pick: OptionButton
var _ship_info: Label
var _ship_ids: Array[String] = []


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
	var ship_row := HBoxContainer.new()
	var ship_label := Label.new()
	ship_label.text = "Ship"
	ship_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	ship_row.add_child(ship_label)
	_ship_pick = OptionButton.new()
	_ship_pick.name = "Ship"
	_ship_pick.custom_minimum_size = Vector2(200, 0)
	_ship_pick.item_selected.connect(_pick_ship)
	ship_row.add_child(_ship_pick)
	box.add_child(ship_row)
	_ship_info = UiTheme.dim("")
	box.add_child(_ship_info)
	_fill_ships()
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
	if _ship_pick != null:
		_fill_ships()


## List the ships the selected scenario allows, keeping the saved pick when
## it is one of them.
func _fill_ships() -> void:
	var scenario := ScenarioLibrary.load_scenario(_selected)
	if scenario == null:
		return
	_ship_pick.clear()
	_ship_ids.clear()
	var keep := 0
	for def: ShipDef in ScenarioLibrary.ships_for(scenario):
		if def.id == AppState.settings.ship:
			keep = _ship_ids.size()
		_ship_ids.append(def.id)
		_ship_pick.add_item("%s (%s)" % [def.name, def.ship_class])
	if not _ship_ids.is_empty():
		_ship_pick.select(keep)
		_show_ship(keep)


func _pick_ship(index: int) -> void:
	if index < 0 or index >= _ship_ids.size():
		return
	AppState.settings.ship = _ship_ids[index]
	AppState.save_settings()
	_show_ship(index)


func _show_ship(index: int) -> void:
	var def := ScenarioLibrary.load_ship(_ship_ids[index])
	if def == null:
		return
	var t := def.tuning
	var engines := "both engines at once" if t.both_engines else "one engine at a time"
	_ship_info.text = "Top speed %.0f m/s, lift up to %.0f m/s, %s." % [t.max_speed,
		t.lift_top_speed, engines]
