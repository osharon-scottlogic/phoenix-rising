class_name LocalTransport
extends RefCounted
## The in-process transport for single-player: the client and a SimServer in
## the same program, with the same messages a network transport would carry.
##
## Every transport has the same three calls: send(), poll() and close(). It
## moves protocol messages and knows no game rules. Messages pass through the
## real JSON encoding, so single-player exercises the wire format too.
##
## The server side is handed in as two callables so this layer never names
## the sim: `deliver(msg)` gives a message to the server and `collect()`
## returns what the server has queued for this client.

var _deliver: Callable
var _collect: Callable
var _open: bool = true


func _init(deliver: Callable, collect: Callable) -> void:
	_deliver = deliver
	_collect = collect


func send(msg: Dictionary) -> void:
	if _open:
		_deliver.call(Protocol.decode(Protocol.encode(msg)))


## Messages that arrived since the last poll, oldest first.
func poll() -> Array[Dictionary]:
	var out: Array[Dictionary] = []
	if not _open:
		return out
	var raw: Array = _collect.call()
	for msg: Dictionary in raw:
		out.append(Protocol.decode(Protocol.encode(msg)))
	return out


func close() -> void:
	if _open:
		send(Protocol.leave())
		_open = false


func is_open() -> bool:
	return _open
