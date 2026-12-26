extends Node
## Entry point. For now: the headless smoke test, plus a placeholder screen
## until the client scenes land.
##
## `godot --headless --path godot -- --smoke-test` loads every bundled
## scenario into an in-process SimServer behind LocalTransport, lets a bot fly
## it for a few seconds, and quits with exit code 0 on success.

const SMOKE_TICKS: int = 600


func _ready() -> void:
	if "--smoke-test" in OS.get_cmdline_user_args():
		get_tree().quit(_smoke_test())
		return
	var label := Label.new()
	label.text = "Phoenix Rising: the Godot client is on its way."
	label.set_anchors_and_offsets_preset(Control.PRESET_CENTER)
	add_child(label)


func _smoke_test() -> int:
	var failures := 0
	for id in ScenarioLibrary.IDS:
		var scenario := ScenarioLibrary.load_scenario(id)
		if scenario == null:
			failures += 1
			continue
		var server := SimServer.new(scenario, 4)
		var c := server.connect_client()
		var link := LocalTransport.new(
			func(m: Dictionary) -> void: server.handle(c, m),
			func() -> Array[Dictionary]: return server.take_outbox(c))
		link.send(Protocol.hello("smoke"))
		var ship := 0
		var me: ShipSnapshot = null
		var ok := true
		for tick in SMOKE_TICKS:
			for msg in link.poll():
				match str(msg.get("type")):
					Protocol.WELCOME:
						ship = int(msg["ship"])
					Protocol.REFUSED:
						ok = false
					Protocol.SNAPSHOT:
						for sd: Dictionary in msg["ships"]:
							if int(sd["id"]) == ship:
								me = ShipSnapshot.from_dict(sd)
			if ship != 0 and me != null:
				var ground := server.world.terrain
				var floor_h := scenario.map.water_or_floor()
				var ctl := Bot.steer(me, server.world.target, ground, floor_h, tick, 0)
				link.send(Protocol.controls(tick, ship, 0, ctl))
			server.tick()
		ok = ok and ship != 0 and me != null and me.position.is_finite()
		print("smoke %s: %s" % [id, "ok" if ok else "FAILED"])
		if not ok:
			failures += 1
		link.close()
	return 0 if failures == 0 else 1
