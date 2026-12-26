class_name PauseMenu
extends Control
## Single-player pause: resume, restart, settings or back to the menu.

signal restart_requested


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_WHEN_PAUSED
	var box := UiTheme.centred_panel(self, 380)
	box.add_child(UiTheme.title("Paused", 32))
	var items: Array = [
		["Resume", func() -> void: AppState.resume()],
		["Restart", func() -> void:
			restart_requested.emit()
			AppState.resume()],
		["Settings", func() -> void: add_child(SettingsMenu.new())],
		["Main menu", func() -> void: AppState.to_menu()],
	]
	for item: Array in items:
		var b := Button.new()
		b.text = item[0]
		b.pressed.connect(item[1])
		box.add_child(b)
	(box.get_child(1) as Button).grab_focus.call_deferred()


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("pause"):
		AppState.resume()
		get_viewport().set_input_as_handled()
