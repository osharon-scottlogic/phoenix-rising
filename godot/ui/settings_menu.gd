class_name SettingsMenu
extends Control
## Settings: graphics quality, fullscreen, pitch inversion and
## display name. Saved through AppState; quality applies to the next flight.


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	var s := AppState.settings
	var box := UiTheme.centred_panel(self, 480)
	box.add_child(UiTheme.title("Settings", 32))

	var quality := OptionButton.new()
	for q in 4:
		quality.add_item(Settings.quality_name(q), q)
	quality.selected = s.quality
	box.add_child(_row("Graphics quality", quality))
	box.add_child(UiTheme.dim("Low and Medium suit most laptops; High adds global illumination, "
		+ "reflections and volumetric fog. Applies from the next flight."))

	var full := CheckBox.new()
	full.button_pressed = s.fullscreen
	box.add_child(_row("Fullscreen", full))

	var invert := CheckBox.new()
	invert.button_pressed = s.invert_pitch
	box.add_child(_row("Invert pitch", invert))

	var display := LineEdit.new()
	display.text = s.display_name
	display.max_length = 24
	display.custom_minimum_size = Vector2(180, 0)
	box.add_child(_row("Display name", display))

	var done := Button.new()
	done.text = "Done"
	done.pressed.connect(func() -> void:
		s.quality = quality.selected
		s.fullscreen = full.button_pressed
		s.invert_pitch = invert.button_pressed
		s.display_name = display.text.strip_edges() if display.text.strip_edges() != "" else "pilot"
		AppState.save_settings()
		queue_free())
	box.add_child(done)
	done.grab_focus.call_deferred()


func _row(label: String, control: Control) -> HBoxContainer:
	var row := HBoxContainer.new()
	var l := Label.new()
	l.text = label
	l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	row.add_child(l)
	row.add_child(control)
	return row
