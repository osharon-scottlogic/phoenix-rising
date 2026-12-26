extends Node
## The app's root: shows the menu or a flight as AppState says. It lives in
## ui/ because it composes both menus and the game.
##
## Command-line options (after `--`):
##   --smoke-test         fly each bundled scenario headless with a bot, exit 0 on success
##   --scenario=<id>      start straight into a flight
##   --autofly            let a bot fly (for demos and screenshots)
##   --no-hud             hide the HUD and instruments (for clean screenshots)
##   --screenshot=<path>  with --scenario: save a screenshot after --seconds=<n> and quit

const SMOKE_TICKS: int = 600

var _flight: Flight
var _menu: Control
var _backdrop: MenuBackdrop
var _ui: CanvasLayer
var _pause: PauseMenu
## Multiplayer: the welcomed session waiting for the flight to start.
var _remote_session: Session
var _menu_notice: String = ""
var _args: Dictionary = {}


func _ready() -> void:
	for a in OS.get_cmdline_user_args():
		var kv := a.trim_prefix("--").split("=", true, 1)
		_args[kv[0]] = kv[1] if kv.size() > 1 else "true"
	if _args.has("smoke-test"):
		get_tree().quit(_smoke_test())
		return
	_ui = CanvasLayer.new()
	_ui.layer = 10
	add_child(_ui)
	AppState.boot()
	AppState.changed.connect(_on_state)
	if _args.has("scenario"):
		AppState.start_flight(str(_args["scenario"]))
	else:
		AppState.go_to(AppState.State.MENU)
		if _args.has("screenshot"):
			_take_screenshot.call_deferred(str(_args["screenshot"]), float(_args.get("seconds", "1")))


func _on_state(state: int) -> void:
	match state:
		AppState.State.MENU:
			_clear_flight()
			_close_pause()
			if _backdrop == null:
				_backdrop = MenuBackdrop.new()
				add_child(_backdrop)
			if _menu == null:
				var menu := MainMenu.new()
				menu.notice = _menu_notice
				menu.remote_ready.connect(start_remote)
				_menu_notice = ""
				_menu = menu
				_ui.add_child(_menu)
			Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
		AppState.State.FLYING:
			_close_pause()
			if _menu != null:
				_menu.queue_free()
				_menu = null
			if _backdrop != null:
				_backdrop.queue_free()
				_backdrop = null
			if _flight == null:
				_start_flight()
		AppState.State.PAUSED:
			if _pause == null:
				_pause = PauseMenu.new()
				_pause.restart_requested.connect(func() -> void:
					if _flight != null:
						_flight.restart())
				_ui.add_child(_pause)


## Fly on an arena with a session JoinScreen has connected and the arena has
## welcomed.
func start_remote(session: Session) -> void:
	_remote_session = session
	AppState.start_remote()


func _start_flight() -> void:
	var session: Session
	if AppState.remote and _remote_session != null:
		session = _remote_session
		_remote_session = null
	else:
		session = Session.local(AppState.scenario_id)
	if session == null:
		AppState.to_menu()
		return
	_flight = Flight.new()
	_flight.autofly = _args.has("autofly")
	add_child(_flight)
	_flight.start(session, AppState.settings.quality, AppState.settings.invert_pitch)
	if _args.has("no-hud"):
		(_flight.hud.get_parent() as CanvasLayer).visible = false
	if _args.has("screenshot"):
		_take_screenshot.call_deferred(str(_args["screenshot"]), float(_args.get("seconds", "3")))


## Back to the menu if the arena connection drops.
func _process(_delta: float) -> void:
	if AppState.remote and _flight != null and _flight.session != null:
		var t: Object = _flight.session.transport
		if t.has_method("is_open") and not t.call("is_open"):
			_menu_notice = "Lost the connection to the arena."
			AppState.to_menu()


func _take_screenshot(path: String, seconds: float) -> void:
	await get_tree().create_timer(seconds).timeout
	await RenderingServer.frame_post_draw
	get_viewport().get_texture().get_image().save_png(path)
	get_tree().quit()


func _clear_flight() -> void:
	if _flight != null:
		_flight.queue_free()
		_flight = null


func _close_pause() -> void:
	if _pause != null:
		_pause.queue_free()
		_pause = null


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("pause") and AppState.state == AppState.State.FLYING:
		AppState.pause()


func _smoke_test() -> int:
	var failures := 0
	for id in ScenarioLibrary.IDS:
		var scenario := ScenarioLibrary.load_scenario(id)
		if scenario == null:
			failures += 1
			continue
		var session := Session.local(id)
		session.join("smoke")
		var floor_h := scenario.map.water_or_floor()
		for tick in SMOKE_TICKS:
			var me := session.me()
			var c := Controls.neutral()
			if me != null:
				c = Bot.steer(me, session.target, session.local_server.world.terrain, floor_h, tick, 0)
			session.tick(c)
		var me := session.me()
		var ok := session.ship_id != 0 and me != null and me.position.is_finite()
		print("smoke %s: %s" % [id, "ok" if ok else "FAILED"])
		if not ok:
			failures += 1
		session.close()
	return 0 if failures == 0 else 1
