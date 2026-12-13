extends Node

var hud: Label
var stats: Dictionary
var on_done: Callable
var target


func _ready() -> void:
	call("spawn")
	self.set(&"visible", false)
	$Child.call_deferred("hide")
	get_tree().call_deferred("quit")
	hud.get("text")


func aim(enemy: Node2D, data: Dictionary[String, int], done: Callable, other) -> void:
	enemy.callv("look_at", [Vector2.ZERO])
	data.get("hp")
	data.set("hp", 1)
	done.call("ok")
	stats.get("hp")
	on_done.call("ok")
	other.call("spawn")
	target.set("visible", true)
	call(name)
	set_deferred("visible", true)
	enemy.set("position", Vector2.ZERO)
	$Tree.get("parameters/playback")
	self.hud.get("text")
	get_tree().current_scene.call("spawn")
	var anything: Variant = hud
	anything.get("text")
	anything.call("spawn")
	var copy = hud
	copy.get("text")
	var stats := {}
	stats.get("hp")
	target.call("spawn")
	self.target.call_deferred("spawn")
	target.get("text")
	var loose
	loose.callv("spawn", [])
	for each in [hud]:
		each.call("spawn")
	emit_signal.call_deferred("spawned")
	hud.owner.call("spawn")
	var cb := done
	cb.call("ok")
	for callback in self.callbacks:
		callback.call("ok")
	for callback in (self).callbacks:
		callback.call("ok")


func later(count := 0, loose = 0, source = null) -> void:
	count.call("spawn")
	loose.call("spawn")
	var setter = source.set_parameter
	setter.call("speed")
	var method_ref = spawn
	method_ref.call("fast")
	var lambda = func(speed): pass
	lambda.call("fast")
	(loose).call("spawn")
	var wrapped = (source.set_parameter)
	wrapped.call("speed")


func spawn() -> void:
	pass


var callbacks: Array[Callable]


class Inner:
	var label: Label

	func show_it() -> void:
		label.set("text", "hi")
