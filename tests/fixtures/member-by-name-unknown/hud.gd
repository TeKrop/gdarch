class_name Hud
extends Control

static var on_done: Callable
static var instance: Hud

var nodes: Array
var callback: Callable


func refresh(_name: String) -> void:
	pass


static func log_it(_name: String) -> void:
	pass


func logs() -> void:
	Hud.log_it.call("ok")
	Hud.missing.call("go")


class Row:
	func logs() -> void:
		Hud.log_it.call("ok")
