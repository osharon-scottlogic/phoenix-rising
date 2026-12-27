class_name JoinScreen
extends Control
## Multiplayer: sign in with GitHub, connect to a rendezvous, pick an arena and
## join it (RENDEZVOUS.md). Emits `ready_to_fly` with a session that the arena
## has already welcomed, so the flight can build its world straight away.
##
## For local testing against a rendezvous started with RENDEZVOUS_DEV_AUTH=1,
## set PHOENIX_DEV_TOKEN=dev:<login> to skip GitHub sign-in.

signal ready_to_fly(session: Session)

## Give up waiting for the arena's welcome after this long.
const WELCOME_TIMEOUT_MS: int = 10000

var _client: RendezvousClient
var _auth: GitHubAuth
var _session: Session
var _welcome_deadline: int = 0
var _token: String = ""

var _url: LineEdit
var _account: Label
var _sign_in: Button
var _connect: Button
var _status: Label
var _list: VBoxContainer


func _ready() -> void:
	_token = OS.get_environment("PHOENIX_DEV_TOKEN")
	if _token == "":
		_token = GitHubAuth.load_token()
	_auth = GitHubAuth.new()
	add_child(_auth)
	_auth.code_ready.connect(func(code: String, uri: String) -> void:
		_say("Enter the code %s at %s (opened in your browser)." % [code, uri])
		DisplayServer.clipboard_set(code)
		OS.shell_open(uri))
	_auth.signed_in.connect(func(token: String) -> void:
		_token = token
		_say("Signed in to GitHub.")
		_refresh_account())
	_auth.failed.connect(_say)

	var box := UiTheme.centred_panel(self, 620)
	box.add_child(UiTheme.title("Multiplayer", 32))
	box.add_child(UiTheme.dim("Ask whoever runs the rendezvous for its address."))
	_url = LineEdit.new()
	_url.placeholder_text = "wss://...app.github.dev"
	_url.text = AppState.settings.rendezvous_url
	_url.text_submitted.connect(func(_t: String) -> void: _connect_rendezvous())
	box.add_child(_url)

	var account_row := HBoxContainer.new()
	_account = Label.new()
	_account.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	account_row.add_child(_account)
	_sign_in = Button.new()
	_sign_in.pressed.connect(_on_sign_in_pressed)
	account_row.add_child(_sign_in)
	box.add_child(account_row)

	_connect = Button.new()
	_connect.text = "Find arenas"
	_connect.pressed.connect(_connect_rendezvous)
	box.add_child(_connect)

	_status = UiTheme.dim("")
	box.add_child(_status)
	box.add_child(UiTheme.dim("Arenas"))
	var scroll := ScrollContainer.new()
	scroll.custom_minimum_size = Vector2(0, 200)
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	box.add_child(scroll)
	_list = VBoxContainer.new()
	_list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(_list)
	_show_arenas([])

	var back := Button.new()
	back.text = "Back"
	back.pressed.connect(_close)
	box.add_child(back)
	_refresh_account()
	(_connect if _token != "" else _sign_in).grab_focus.call_deferred()


func _process(_delta: float) -> void:
	if _client != null:
		_client.poll()
	if _session != null:
		_session.receive()
		# receive() may have finished the join (welcomed or refused).
		if _session != null and Time.get_ticks_msec() > _welcome_deadline:
			_session.close()
			_session = null
			_say("The arena didn't answer. Try again.")


func _refresh_account() -> void:
	var signed_in := _token != ""
	var who := _client.login if _client != null and _client.login != "" else ""
	_account.text = ("Signed in as %s" % who) if who != "" \
		else ("Signed in with GitHub" if signed_in else "Not signed in")
	_sign_in.text = "Sign out" if signed_in else "Sign in with GitHub"
	_connect.disabled = not signed_in


func _on_sign_in_pressed() -> void:
	if _token != "":
		GitHubAuth.forget_token()
		_token = ""
		_drop_client()
		_show_arenas([])
		_say("Signed out.")
		_refresh_account()
	else:
		_say("Asking GitHub for a sign-in code...")
		_auth.sign_in()


func _connect_rendezvous() -> void:
	var url := _url.text.strip_edges()
	if url == "":
		_say("Enter the rendezvous address first.")
		return
	if not (url.begins_with("wss://") or url.begins_with("ws://")):
		url = "wss://" + url
		_url.text = url
	AppState.settings.rendezvous_url = url
	AppState.save_settings()
	_drop_client()
	_client = RendezvousClient.new()
	_client.signed_in.connect(func(_login: String) -> void:
		_say("Connected. Pick an arena.")
		_refresh_account())
	_client.arenas_changed.connect(_show_arenas)
	_client.join_failed.connect(func(reason: String) -> void:
		_say(reason)
		_show_arenas(_client.arenas))
	_client.disconnected.connect(_on_disconnected)
	_client.joined.connect(_on_joined)
	_say("Connecting...")
	_client.connect_to(url, _token)


func _on_disconnected(reason: String) -> void:
	if reason.contains("sign-in not valid"):
		GitHubAuth.forget_token()
		_token = ""
		_refresh_account()
	_say(reason)
	_client = null
	_show_arenas([])


func _show_arenas(arenas: Array[Dictionary]) -> void:
	for c in _list.get_children():
		c.queue_free()
	if arenas.is_empty():
		_list.add_child(UiTheme.dim("None yet." if _client != null else "Connect to see the arenas."))
		return
	for a in arenas:
		var b := Button.new()
		var players := int(a.get("players", 0))
		var most := int(a.get("max_players", 0))
		b.text = "%s   %s   %d/%d   (%s)" % [a.get("name", "?"), a.get("scenario", ""), players,
			most, a.get("host", "")]
		b.alignment = HORIZONTAL_ALIGNMENT_LEFT
		if int(a.get("game_protocol", 0)) != Protocol.PROTOCOL_VERSION:
			b.disabled = true
			b.tooltip_text = "This arena runs a different game version."
		elif players >= most:
			b.disabled = true
			b.tooltip_text = "Full."
		b.pressed.connect(func() -> void:
			_say("Joining %s..." % a.get("name", ""))
			_client.join(str(a.get("arena_id", ""))))
		_list.add_child(b)


func _on_joined(transport: WebRtcTransport) -> void:
	_client = null
	_say("Connected to the arena. Waiting for it to let us in...")
	_session = Session.remote(transport)
	_session.welcomed.connect(func() -> void:
		var s := _session
		_session = null
		ready_to_fly.emit(s)
		queue_free())
	_session.refused.connect(func(reason: String) -> void:
		_session.close()
		_session = null
		_say(reason))
	_welcome_deadline = Time.get_ticks_msec() + WELCOME_TIMEOUT_MS
	_session.ship_choice = AppState.settings.ship
	_session.join(AppState.settings.display_name)


func _say(text: String) -> void:
	if _status != null:
		_status.text = text


func _drop_client() -> void:
	if _client != null:
		_client.leave()
	_client = null


func _close() -> void:
	_auth.cancel()
	_drop_client()
	if _session != null:
		_session.close()
	queue_free()
