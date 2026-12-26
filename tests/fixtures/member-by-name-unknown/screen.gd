extends Node

var hud: Hud
var untyped: Array = []
var callbacks: Array[Callable] = []
var stats: Dictionary
var anything: Variant


func flagged(source) -> void:
	untyped[0].call("go")
	hud.nodes[0].callv("go", [])
	hud.owner.call_deferred("go")
	$Foo.owner.call("go")
	hud.get_child(0).call(&"go")
	source.set_parameter.call("go")
	emit_signal.call_deferred("go")
	hud.queue_free.call("go")
	Hud.instance.call("go")
	Hud.missing.call("go")
	var node := hud.get_child(0)
	node.call("go")


func passes(done: Callable) -> void:
	done.call("ok")
	hud.callback.call("ok")
	callbacks[0].call("ok")
	anything.call("ok")
	stats.get("ok")
	take.call_deferred("ok")
	self.take.call("ok")
	hud.refresh.call_deferred("ok")
	Hud.log_it.call("ok")
	Hud.on_done.call("ok")
	var method := take
	method.call("ok")
	var lambda := func(_name: String) -> void: pass
	lambda.call("ok")
	var built := Callable(self, "take")
	built.call("ok")
	untyped[0].get("ok")
	hud.owner.set("ok", 1)
	untyped[0].call(name)
	untyped[0].call("ok/path")


func take(_name: String) -> void:
	pass


class Inner:
	func give(_name: String) -> void:
		give.call("ok")
