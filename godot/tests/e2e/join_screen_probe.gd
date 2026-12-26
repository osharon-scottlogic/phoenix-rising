extends SceneTree
## End-to-end through the game's own menus, run by scripts/test-multiplayer.sh
## (with PHOENIX_DEV_TOKEN set):
##   godot --headless --path godot -s res://tests/e2e/join_screen_probe.gd -- --rendezvous <url>
## Opens the main scene, presses Multiplayer, connects to rendezvous, joins the
## first arena and checks a remote flight starts with our ship in it.

const TIMEOUT_MS: int = 40000

var _url: String = ""
var _main: Node
var _start_ms: int = 0
var _phase: String = "menu"


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	var i := args.find("--rendezvous")
	if i < 0 or i + 1 >= args.size():
		_finish(false, "usage: -- --rendezvous <url>")
		return
	_url = args[i + 1]
	_start_ms = Time.get_ticks_msec()
	_main = (load("res://ui/main.tscn") as PackedScene).instantiate()
	root.add_child(_main)


func _process(_delta: float) -> bool:
	if Time.get_ticks_msec() - _start_ms > TIMEOUT_MS:
		_finish(false, "timed out in phase: " + _phase)
		return true
	match _phase:
		"menu":
			var b := _find_button(root, "Multiplayer")
			if b != null:
				b.pressed.emit()
				_phase = "join screen"
		"join screen":
			var screen := _find(root, "JoinScreen")
			if screen != null and screen.is_node_ready():
				var url: LineEdit = screen.get("_url")
				url.text = _url
				screen.call("_connect_rendezvous")
				_phase = "arena list"
		"arena list":
			var screen := _find(root, "JoinScreen")
			var list: VBoxContainer = screen.get("_list") if screen != null else null
			if list != null:
				for c in list.get_children():
					if c is Button and not (c as Button).disabled and not c.is_queued_for_deletion():
						print("probe: pressing ", (c as Button).text)
						(c as Button).pressed.emit()
						_phase = "flying"
						break
		"flying":
			var app := root.get_node("AppState")
			if app.get("remote") == true and app.get("state") == 2:  # AppState.State.FLYING
				# Untyped on purpose: naming game classes here would compile them
				# before the AppState autoload exists.
				var flight: Object = _main.get("_flight")
				var session: Object = flight.get("session") if flight != null else null
				if session != null and session.call("me") != null:
					_finish(true, "remote flight running, ship %d" % session.get("ship_id"))
					return true
	return false


func _find(n: Node, cls: String) -> Node:
	if n.get_script() != null and (n.get_script() as Script).get_global_name() == cls:
		return n
	for c in n.get_children():
		var f := _find(c, cls)
		if f != null:
			return f
	return null


func _find_button(n: Node, button_name: String) -> Button:
	if n is Button and n.name == button_name:
		return n
	for c in n.get_children():
		var f := _find_button(c, button_name)
		if f != null:
			return f
	return null


func _finish(ok: bool, why: String) -> void:
	print("probe: %s: %s" % ["PASS" if ok else "FAIL", why])
	if _main != null:
		root.get_node("AppState").call("to_menu")
	quit(0 if ok else 1)
