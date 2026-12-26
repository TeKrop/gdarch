extends BaseGame

var nodes: Array[Node] = []
var callbacks: Array[Callable]
var rows: Array[Dictionary]
var by_name: Dictionary[String, Node]
var loose: Array
var games: Array[Game]
var game: Game


func typed_elements(others: Array[Node2D], i: int) -> void:
	nodes[0].call("go")
	nodes[i].call_deferred("go")
	self.nodes[0].callv("go", [])
	(nodes[0]).set("visible", true)
	others[i].get("position")
	by_name["hud"].call("go")


func other_elements(untyped) -> void:
	callbacks[0].call("ok")
	rows[0].get("hp")
	loose[0].call("ok")
	untyped[0].call("ok")
	game.loose[0].call("ok")


func resolved_chains(param: Game, part: Game.Part) -> void:
	game.hud.call("go")
	self.game.hud.call_deferred("go")
	param.hud.title.set("text", "hi")
	game.hud.game.label.callv("go", [])
	game.child.call("go")
	game.inherited.call("go")
	inherited.call("go")
	Global.call("go")
	Global.game.hud.call("go")
	Overlay.call("go")
	part.icon.call("go")
	var hud := game.hud
	hud.call("go")


func unresolved_chains(untyped, part: Game.Part) -> void:
	game.on_done.call("ok")
	game.stats.get("hp")
	game.anything.call("ok")
	game.target.call("ok")
	game.spawn.call("ok")
	game.missing.call("ok")
	game.label.owner.call("ok")
	game.child.label.call("ok")
	game.part.label.call("ok")
	part.label.call("ok")
	untyped.hud.call("ok")
	Overlay.hud.call("ok")
	emit_signal.call("ok")
	var on_done = game.on_done
	on_done.call("ok")


func elements_in_chains() -> void:
	games[0].hud.call("go")
	hud_at(0).call("ok")
	game.huds[0].call("go")
	game.huds[0].title.set("text", "hi")
	inherited_nodes[0].call("go")
	Global.game.huds[0].call_deferred("go")
	game.callbacks[0].call("ok")
	game.rows[0].get("hp")
	game.grid[0][0].call("ok")
	game.hud[0].call("ok")
	self[0].call("ok")


func locals_from_elements() -> void:
	var first := games[0]
	first.call("go")
	first.hud.call("go")
	var plain = games[0]
	plain.get("position")
	var callback := callbacks[0]
	callback.call("ok")
	var untyped_callback = callbacks[0]
	untyped_callback.call("ok")
	var anything = game.loose[0]
	anything.call("go")
	anything.get("ok")


func constant_element() -> void:
	const games = [{"hud": 1}]
	games[0].hud.call("ok")
	var row := games[0]
	row.get("ok")


func bound_element(value) -> void:
	match value:
		[var games]:
			var row := games[0]
			row.get("ok")


func hud_at(index: int) -> Hud:
	return game.huds[index]
