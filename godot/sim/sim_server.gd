class_name SimServer
extends RefCounted
## The authoritative server: a SimWorld behind the protocol's message API.
## Transport-agnostic: the caller moves messages in and out. Single-player runs
## this in-process behind LocalTransport; the arena runs it behind WebRTC.

const MAX_PLAYERS: int = 12


class Client:
	extends RefCounted
	var player: int = 0
	var ship: int = 0
	var seat: int = 0
	var outbox: Array[Dictionary] = []


var world: SimWorld
var _clients: Dictionary[int, Client] = {}
var _next_client: int = 1
var _next_player: int = 1
## Send a snapshot every this many ticks.
var _snapshot_interval: int = 1


## `ship_defs`: the ship types players may pick (see SimWorld).
func _init(scenario: ScenarioDef, snapshot_interval: int = 1,
		ship_defs: Dictionary[String, ShipDef] = {}) -> void:
	world = SimWorld.new(scenario, ship_defs)
	_snapshot_interval = maxi(snapshot_interval, 1)


func connect_client() -> int:
	var id := _next_client
	_next_client += 1
	_clients[id] = Client.new()
	return id


func disconnect_client(id: int) -> void:
	var client: Client = _clients.get(id)
	if client == null:
		return
	_clients.erase(id)
	if client.ship != 0:
		world.remove_ship(client.ship)


func handle(id: int, msg: Dictionary) -> void:
	var client: Client = _clients.get(id)
	if client == null:
		return
	match str(msg.get("type", "")):
		Protocol.HELLO:
			_hello(client, msg)
		Protocol.CONTROLS:
			var ship := int(msg.get("ship", 0))
			var seat := int(msg.get("seat", -1))
			if client.player != 0 and ship == client.ship and seat == client.seat:
				world.set_controls(ship, seat, client.player, Controls.from_dict(msg.get("controls")))
		Protocol.RESTART:
			if client.ship != 0:
				world.respawn(client.ship)
		Protocol.LEAVE:
			disconnect_client(id)


func _hello(client: Client, msg: Dictionary) -> void:
	if client.player != 0:
		return
	var protocol := int(msg.get("protocol", 0))
	if protocol != Protocol.PROTOCOL_VERSION:
		client.outbox.append(Protocol.refused(
			"This game version speaks protocol %d, the arena speaks %d. Update the game to join."
			% [protocol, Protocol.PROTOCOL_VERSION]))
		return
	if player_count() >= MAX_PLAYERS:
		client.outbox.append(Protocol.refused("The arena is full (%d players)." % MAX_PLAYERS))
		return
	client.player = _next_player
	_next_player += 1
	client.ship = world.spawn_ship(str(msg.get("ship", "")))
	client.seat = 0
	var ship := world.ships[client.ship]
	ship.seats[0].occupant = client.player
	client.outbox.append(Protocol.welcome(client.player, client.ship, 0, ship.seats[0].kind,
		world.scenario.source, world.target, SimWorld.TICK_HZ, ship.def.id, ship.def.source))
	client.outbox.append(Protocol.snapshot(world.tick, world.snapshots()))


## Advance the world one fixed tick and queue events and snapshots.
func tick() -> void:
	for event: Dictionary in world.step():
		_broadcast(event)
	if world.tick % _snapshot_interval == 0:
		_broadcast(Protocol.snapshot(world.tick, world.snapshots()))


func _broadcast(msg: Dictionary) -> void:
	for id: int in _clients:
		var client := _clients[id]
		if client.player != 0:
			client.outbox.append(msg)


func take_outbox(id: int) -> Array[Dictionary]:
	var client: Client = _clients.get(id)
	if client == null:
		return []
	var out := client.outbox
	client.outbox = []
	return out


func client_ids() -> Array[int]:
	var ids: Array[int] = []
	ids.assign(_clients.keys())
	return ids


func player_count() -> int:
	var n := 0
	for id: int in _clients:
		if _clients[id].player != 0:
			n += 1
	return n
