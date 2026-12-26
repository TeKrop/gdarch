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
	inherited_nodes[0].call("ok")
	games[0].hud.call("ok")
	emit_signal.call("ok")
	var on_done = game.on_done
	on_done.call("ok")
