class_name WebRtcTransport
extends RefCounted
## The player's link to an arena: protocol messages over a WebRTC data channel.
## Same three calls as LocalTransport: send(), poll() and close().
##
## Made by RendezvousClient once the connection is open; the rest of the game
## never sees WebRTC. Snapshots and controls go unreliable (a late one is
## worthless, the next is already coming); everything else goes reliable.

## Godot gives the side that called create_server() peer id 1.
const ARENA_PEER: int = 1

## ICE servers used when the caller gives none. Settings can add more (for
## example a TURN server); rendezvous is never involved.
const DEFAULT_ICE_SERVERS: Array[Dictionary] = [{"urls": ["stun:stun.l.google.com:19302"]}]

var _peer: WebRTCMultiplayerPeer
var _open: bool = true


func _init(peer: WebRTCMultiplayerPeer) -> void:
	_peer = peer


func send(msg: Dictionary) -> void:
	if is_open():
		put(_peer, ARENA_PEER, msg)


## Messages that arrived since the last poll, oldest first.
func poll() -> Array[Dictionary]:
	var out: Array[Dictionary] = []
	if not _open:
		return out
	_peer.poll()
	for entry: Dictionary in take(_peer):
		out.append(entry["msg"])
	if _peer.get_connection_status() == MultiplayerPeer.CONNECTION_DISCONNECTED \
			or not _peer.has_peer(ARENA_PEER):
		_open = false
	return out


func close() -> void:
	if _open:
		send(Protocol.leave())
		_open = false
		_peer.close()


func is_open() -> bool:
	return _open


## Sends one message to one peer, picking the channel by message type.
static func put(peer: WebRTCMultiplayerPeer, target: int, msg: Dictionary) -> void:
	var type := str(msg.get("type", ""))
	var unreliable := type == Protocol.SNAPSHOT or type == Protocol.CONTROLS
	peer.transfer_mode = MultiplayerPeer.TRANSFER_MODE_UNRELIABLE_ORDERED if unreliable \
		else MultiplayerPeer.TRANSFER_MODE_RELIABLE
	peer.set_target_peer(target)
	peer.put_packet(Protocol.encode(msg).to_utf8_buffer())


## Every waiting packet as {"peer": int, "msg": Dictionary}. Packets that are
## not protocol messages are dropped.
static func take(peer: WebRTCMultiplayerPeer) -> Array[Dictionary]:
	var out: Array[Dictionary] = []
	while peer.get_available_packet_count() > 0:
		var from := peer.get_packet_peer()
		var msg := Protocol.decode(peer.get_packet().get_string_from_utf8())
		if not msg.is_empty():
			out.append({"peer": from, "msg": msg})
	return out
