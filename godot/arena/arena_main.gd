extends Control
## The arena desktop app: runs the authoritative SimServer and lets players in
## through rendezvous over WebRTC (RENDEZVOUS.md). Its window shows the
## rendezvous connection and who is playing. Settings are kept in user://.
##
## Run from the editor or a dev build with
##   godot --path godot res://arena/arena.tscn -- [options]
## Exported arena builds start here directly. Options (all optional in a window):
##   --rendezvous <url>   wss:// address of the rendezvous to register with
##   --name <text>        arena name shown to players
##   --scenario <id>      scenario id (see ScenarioLibrary.IDS)
##   --token <token>      sign-in token instead of GitHub sign-in (tests use dev:<login>)
## With --headless, --rendezvous is required and the arena opens at once.

const SETTINGS_FILE: String = "user://arena.json"
## 120 Hz / 4 = 30 snapshots a second.
const SNAPSHOT_INTERVAL: int = 4

var _host: ArenaHost
var _server: SimServer
var _auth: GitHubAuth
var _token: String = ""
var _scenario_id: String = ""
## peer id -> SimServer client id
var _clients: Dictionary[int, int] = {}
var _listed_players: int = -1
var _headless: bool = false

var _url_edit: LineEdit
var _name_edit: LineEdit
var _scenario_pick: OptionButton
var _sign_in_button: Button
var _open_button: Button
var _status: Label
var _players: ItemList


func _ready() -> void:
	_headless = DisplayServer.get_name() == "headless"
	var args := _parse_args(OS.get_cmdline_user_args())
	var saved := _load_settings()
	_token = str(args.get("token", GitHubAuth.load_token()))
	_auth = GitHubAuth.new()
	add_child(_auth)
	_auth.code_ready.connect(_on_code_ready)
	_auth.signed_in.connect(func(token: String) -> void:
		_token = token
		_say("Signed in to GitHub."))
	_auth.failed.connect(_say)
	_build_ui(str(args.get("rendezvous", saved.get("rendezvous", ""))),
		str(args.get("name", saved.get("name", "Arena"))),
		str(args.get("scenario", saved.get("scenario", ScenarioLibrary.IDS[0]))))
	if _headless or args.has("rendezvous"):
		if _url_edit.text == "":
			push_error("arena: --rendezvous <url> is required without a window")
			get_tree().quit(2)
			return
		_open_arena()


func _physics_process(_delta: float) -> void:
	if _host == null:
		return
	for entry in _host.poll():
		var cid: Variant = _clients.get(int(entry["peer"]))
		if cid != null:
			_server.handle(int(cid), entry["msg"])
	_server.tick()
	for peer_id: int in _clients:
		for msg in _server.take_outbox(_clients[peer_id]):
			_host.send_to(peer_id, msg)
	var players := _server.player_count()
	if players != _listed_players:
		_listed_players = players
		_host.update_info(_info())
		_refresh_players()


func _open_arena() -> void:
	_scenario_id = ScenarioLibrary.IDS[maxi(_scenario_pick.selected, 0)]
	if _token == "":
		_say("Sign in with GitHub first.")
		return
	if _host == null:
		var scenario := ScenarioLibrary.load_scenario(_scenario_id)
		if scenario == null:
			_say("Scenario %s is missing." % _scenario_id)
			return
		_server = SimServer.new(scenario, SNAPSHOT_INTERVAL, ScenarioLibrary.ships())
		_host = ArenaHost.new()
		_host.admit = _admit
		_host.registered.connect(func(id: String) -> void:
			_say("Open as %s on rendezvous, signed in as %s." % [id, _host.rendezvous_login]))
		_host.rendezvous_lost.connect(_on_rendezvous_lost)
		_host.player_connected.connect(_on_player_connected)
		_host.player_disconnected.connect(_on_player_disconnected)
		_scenario_pick.disabled = true
	_save_settings()
	_say("Connecting to rendezvous...")
	_host.start(_url_edit.text.strip_edges(), _token, _info())


func _info() -> Dictionary:
	return {
		"name": _name_edit.text.strip_edges() if _name_edit.text.strip_edges() != "" else "Arena",
		"scenario": _scenario_id,
		"players": _server.player_count() if _server != null else 0,
		"max_players": SimServer.MAX_PLAYERS,
		"game_protocol": Protocol.PROTOCOL_VERSION,
	}


func _admit(_login: String) -> String:
	if _clients.size() >= SimServer.MAX_PLAYERS:
		return "The arena is full (%d players)." % SimServer.MAX_PLAYERS
	return ""


func _on_player_connected(peer_id: int, login: String) -> void:
	_clients[peer_id] = _server.connect_client()
	print("arena: %s joined as peer %d" % [login, peer_id])
	_refresh_players()


func _on_player_disconnected(peer_id: int) -> void:
	var cid: Variant = _clients.get(peer_id)
	if cid != null:
		_server.disconnect_client(int(cid))
		_clients.erase(peer_id)
	print("arena: peer %d left" % peer_id)
	_refresh_players()


func _on_rendezvous_lost(reason: String) -> void:
	if reason.contains("sign-in not valid"):
		GitHubAuth.forget_token()
		_token = ""
	_say("Not listed: %s Players already here carry on. Press Open to list the arena again." % reason)
	if _headless:
		push_error("arena: rendezvous lost: %s" % reason)


func _on_code_ready(code: String, uri: String) -> void:
	_say("Go to %s and enter the code %s" % [uri, code])
	OS.shell_open(uri)


func _refresh_players() -> void:
	_players.clear()
	for peer_id: int in _clients:
		_players.add_item("%s (peer %d)" % [_host.login_of(peer_id), peer_id])


func _say(text: String) -> void:
	_status.text = text
	print("arena: ", text)


func _build_ui(url: String, arena_name: String, scenario_id: String) -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	var box := VBoxContainer.new()
	box.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT, Control.PRESET_MODE_MINSIZE, 24)
	add_child(box)
	var title := Label.new()
	title.text = "Phoenix Rising arena"
	title.add_theme_font_size_override("font_size", 28)
	box.add_child(title)
	_url_edit = _field(box, "Rendezvous address (wss://...)", url)
	_name_edit = _field(box, "Arena name", arena_name)
	_scenario_pick = OptionButton.new()
	for id in ScenarioLibrary.IDS:
		_scenario_pick.add_item(id)
	_scenario_pick.select(maxi(ScenarioLibrary.IDS.find(scenario_id), 0))
	box.add_child(_scenario_pick)
	var buttons := HBoxContainer.new()
	box.add_child(buttons)
	_sign_in_button = Button.new()
	_sign_in_button.text = "Sign in with GitHub"
	_sign_in_button.pressed.connect(func() -> void: _auth.sign_in())
	buttons.add_child(_sign_in_button)
	_open_button = Button.new()
	_open_button.text = "Open arena"
	_open_button.pressed.connect(_open_arena)
	buttons.add_child(_open_button)
	_status = Label.new()
	_status.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	_status.text = "Signed in to GitHub." if _token != "" else "Sign in with GitHub, then open the arena."
	box.add_child(_status)
	var players_title := Label.new()
	players_title.text = "Players"
	box.add_child(players_title)
	_players = ItemList.new()
	_players.size_flags_vertical = Control.SIZE_EXPAND_FILL
	box.add_child(_players)


func _field(parent: Control, placeholder: String, value: String) -> LineEdit:
	var edit := LineEdit.new()
	edit.placeholder_text = placeholder
	edit.text = value
	parent.add_child(edit)
	return edit


static func _parse_args(args: PackedStringArray) -> Dictionary:
	var out := {}
	var i := 0
	while i < args.size():
		var a := args[i]
		if a.begins_with("--") and i + 1 < args.size() and not args[i + 1].begins_with("--"):
			out[a.substr(2)] = args[i + 1]
			i += 2
		else:
			i += 1
	return out


func _load_settings() -> Dictionary:
	var f := FileAccess.open(SETTINGS_FILE, FileAccess.READ)
	if f == null:
		return {}
	var parsed: Variant = JSON.parse_string(f.get_as_text())
	return parsed if parsed is Dictionary else {}


func _save_settings() -> void:
	var f := FileAccess.open(SETTINGS_FILE, FileAccess.WRITE)
	if f != null:
		f.store_string(JSON.stringify({"rendezvous": _url_edit.text.strip_edges(),
			"name": _name_edit.text.strip_edges(), "scenario": _scenario_id}))
