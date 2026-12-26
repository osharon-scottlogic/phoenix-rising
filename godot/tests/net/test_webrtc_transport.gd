extends GutTest
## WebRtcTransport over a real WebRTC connection on this machine, with the
## signalling done directly instead of through rendezvous. Needs the
## webrtc-native extension (scripts/fetch-webrtc.sh).

var arena: WebRTCMultiplayerPeer
var player: WebRTCMultiplayerPeer


## libdatachannel's own log lines (for example "UDP socket creation failed"
## where there is no IPv6) reach Godot as warnings. They aren't failures.
func accept_webrtc_log_lines() -> void:
	for e: GutTrackedError in get_errors():
		if e.file.contains("WebRTCLib") or e.function == "LogCallback":
			e.handled = true


## Connects an arena peer and a player peer (peer id 7) and returns the
## player's transport once the channel is open.
func connected() -> WebRtcTransport:
	arena = WebRTCMultiplayerPeer.new()
	player = WebRTCMultiplayerPeer.new()
	assert_eq(arena.create_server(), OK)
	assert_eq(player.create_client(7), OK)
	var a := WebRTCPeerConnection.new()
	var p := WebRTCPeerConnection.new()
	assert_eq(a.initialize({"iceServers": []}), OK, "the webrtc-native extension is installed")
	p.initialize({"iceServers": []})
	a.session_description_created.connect(func(k: String, s: String) -> void:
		a.set_local_description(k, s)
		p.set_remote_description(k, s))
	p.session_description_created.connect(func(k: String, s: String) -> void:
		p.set_local_description(k, s)
		a.set_remote_description(k, s))
	a.ice_candidate_created.connect(func(m: String, i: int, n: String) -> void: p.add_ice_candidate(m, i, n))
	p.ice_candidate_created.connect(func(m: String, i: int, n: String) -> void: a.add_ice_candidate(m, i, n))
	arena.add_peer(a, 7)
	player.add_peer(p, WebRtcTransport.ARENA_PEER)
	a.create_offer()
	for i in 500:
		arena.poll()
		player.poll()
		if player.get_connection_status() == MultiplayerPeer.CONNECTION_CONNECTED \
				and arena.has_peer(7) and player.has_peer(WebRtcTransport.ARENA_PEER):
			break
		OS.delay_msec(10)
	return WebRtcTransport.new(player)


func pump(t: WebRtcTransport, want: int) -> Array[Dictionary]:
	var got: Array[Dictionary] = []
	for i in 300:
		arena.poll()
		got.append_array(t.poll())
		if got.size() >= want:
			break
		OS.delay_msec(10)
	return got


func test_messages_cross_both_ways() -> void:
	var t := connected()
	assert_true(t.is_open())
	t.send(Protocol.hello("pilot"))
	t.send(Protocol.controls(3, 1, 0, Controls.make(0.5)))
	var at_arena: Array[Dictionary] = []
	for i in 300:
		arena.poll()
		at_arena.append_array(WebRtcTransport.take(arena))
		if at_arena.size() >= 2:
			break
		OS.delay_msec(10)
	assert_eq(at_arena.size(), 2)
	var types: Array[String] = []
	for e in at_arena:
		assert_eq(int(e["peer"]), 7)
		types.append(str(e["msg"]["type"]))
	assert_has(types, Protocol.HELLO)
	assert_has(types, Protocol.CONTROLS)

	WebRtcTransport.put(arena, 7, Protocol.refused("full"))
	var got := pump(t, 1)
	assert_eq(got.size(), 1)
	assert_eq(got[0], Protocol.decode(Protocol.encode(Protocol.refused("full"))))
	accept_webrtc_log_lines()

func test_the_transport_notices_when_the_arena_goes() -> void:
	var t := connected()
	arena.close()
	for i in 300:
		t.poll()
		if not t.is_open():
			break
		OS.delay_msec(10)
	assert_false(t.is_open())
	accept_webrtc_log_lines()

func test_closed_transport_stays_quiet() -> void:
	var t := connected()
	t.close()
	assert_false(t.is_open())
	assert_eq(t.poll().size(), 0)
	arena.close()
	accept_webrtc_log_lines()
