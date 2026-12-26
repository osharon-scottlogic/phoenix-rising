extends Node
## The app's single source of truth for what it is doing (ARCHITECTURE.md
## section 8). Autoloaded as `AppState`. Menus ask it to change state and
## listen to `changed`; they never touch the world directly.

enum State { LOADING, MENU, FLYING, PAUSED }

signal changed(state: int)
signal settings_changed

var state: int = State.LOADING
var settings: Settings
## Id of the scenario being flown (or last flown).
var scenario_id: String = ScenarioLibrary.IDS[0]
## The current flight is on an arena, not in-process. Multiplayer never pauses
## the world: the pause menu opens but the game keeps running.
var remote: bool = false


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	settings = Settings.load_or_default()


## Called by the game's root scene. The arena app shares this project, so the
## autoload itself must not touch the window or the input map.
func boot() -> void:
	PilotInput.register_actions()
	apply_window()


func go_to(next: int) -> void:
	if next == state:
		return
	state = next
	if state == State.MENU:
		remote = false
	get_tree().paused = state == State.PAUSED and not remote
	changed.emit(state)


func start_flight(id: String) -> void:
	scenario_id = id
	remote = false
	# Re-enter FLYING even if already flying, so the scene restarts.
	state = State.LOADING
	go_to(State.FLYING)


## Starts a flight on an arena. The root scene holds the connected session.
func start_remote() -> void:
	remote = true
	state = State.LOADING
	go_to(State.FLYING)


## In multiplayer this opens the menu without pausing the world.
func pause() -> void:
	if state == State.FLYING:
		go_to(State.PAUSED)


func resume() -> void:
	if state == State.PAUSED:
		go_to(State.FLYING)


func to_menu() -> void:
	go_to(State.MENU)


func save_settings() -> void:
	settings.save()
	apply_window()
	settings_changed.emit()


func apply_window() -> void:
	if DisplayServer.get_name() == "headless":
		return
	var mode := DisplayServer.WINDOW_MODE_FULLSCREEN if settings.fullscreen \
		else DisplayServer.WINDOW_MODE_WINDOWED
	if DisplayServer.window_get_mode() != mode:
		DisplayServer.window_set_mode(mode)
