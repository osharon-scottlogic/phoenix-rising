class_name GitHubAuth
extends Node
## GitHub sign-in with the OAuth device flow (RENDEZVOUS.md section 4): show
## the person a short code, they type it at github.com/login/device, and we get
## a token with no scopes, good only for reading their public profile.
## Rendezvous uses that to know who they are.
##
## Add as a child, connect the signals, call sign_in().

signal code_ready(user_code: String, verification_uri: String)
signal signed_in(token: String)
signal failed(reason: String)

## The Phoenix Rising OAuth App's client ID. Public by design: the device
## flow needs no secret. Empty until the app is registered.
const CLIENT_ID: String = ""

const TOKEN_FILE: String = "user://github.json"
const _HEADERS: PackedStringArray = ["Accept: application/json",
	"Content-Type: application/x-www-form-urlencoded", "User-Agent: phoenix-rising"]

var _http: HTTPRequest
var _client_id: String = ""
var _device_code: String = ""
var _interval: float = 5.0
var _deadline_ms: int = 0
var _busy: bool = false


func _ready() -> void:
	_http = HTTPRequest.new()
	_http.timeout = 15.0
	add_child(_http)


func sign_in(client_id: String = CLIENT_ID) -> void:
	if client_id == "":
		failed.emit("GitHub sign-in isn't set up in this build yet (no OAuth client ID).")
		return
	if _busy:
		return
	_busy = true
	_client_id = client_id
	var body := "client_id=%s&scope=" % client_id.uri_encode()
	var res := await _post("https://github.com/login/device/code", body)
	if res.is_empty():
		_fail("Couldn't reach GitHub to sign in.")
		return
	if res.has("error"):
		_fail("GitHub refused the sign-in: %s" % res.get("error_description", res["error"]))
		return
	_device_code = str(res.get("device_code", ""))
	_interval = float(res.get("interval", 5))
	_deadline_ms = Time.get_ticks_msec() + int(float(res.get("expires_in", 900)) * 1000.0)
	code_ready.emit(str(res.get("user_code", "")), str(res.get("verification_uri", "https://github.com/login/device")))
	_poll_token()


func cancel() -> void:
	_busy = false
	_http.cancel_request()


func _poll_token() -> void:
	while _busy:
		await get_tree().create_timer(_interval).timeout
		if not _busy:
			return
		if Time.get_ticks_msec() > _deadline_ms:
			_fail("The sign-in code expired. Try again.")
			return
		var body := "client_id=%s&device_code=%s&grant_type=urn:ietf:params:oauth:grant-type:device_code" \
			% [_client_id.uri_encode(), _device_code.uri_encode()]
		var res := await _post("https://github.com/login/oauth/access_token", body)
		if not _busy:
			return
		if res.has("access_token"):
			_busy = false
			var token := str(res["access_token"])
			save_token(token)
			signed_in.emit(token)
			return
		match str(res.get("error", "")):
			"authorization_pending", "":
				pass
			"slow_down":
				_interval = float(res.get("interval", _interval + 5.0))
			"expired_token":
				_fail("The sign-in code expired. Try again.")
				return
			"access_denied":
				_fail("Sign-in was cancelled on GitHub.")
				return
			var other:
				_fail("GitHub sign-in failed: %s" % other)
				return


func _post(url: String, body: String) -> Dictionary:
	if _http.request(url, _HEADERS, HTTPClient.METHOD_POST, body) != OK:
		return {}
	var result: Array = await _http.request_completed
	if int(result[0]) != HTTPRequest.RESULT_SUCCESS:
		return {}
	var parsed: Variant = JSON.parse_string((result[3] as PackedByteArray).get_string_from_utf8())
	return parsed if parsed is Dictionary else {}


func _fail(reason: String) -> void:
	_busy = false
	failed.emit(reason)


## The saved token, or "" if there is none.
static func load_token() -> String:
	var f := FileAccess.open(TOKEN_FILE, FileAccess.READ)
	if f == null:
		return ""
	var parsed: Variant = JSON.parse_string(f.get_as_text())
	return str((parsed as Dictionary).get("token", "")) if parsed is Dictionary else ""


static func save_token(token: String) -> void:
	var f := FileAccess.open(TOKEN_FILE, FileAccess.WRITE)
	if f != null:
		f.store_string(JSON.stringify({"token": token}))


## Call when rendezvous says the token is no longer valid.
static func forget_token() -> void:
	if FileAccess.file_exists(TOKEN_FILE):
		DirAccess.remove_absolute(ProjectSettings.globalize_path(TOKEN_FILE))
