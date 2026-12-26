class_name Game
extends BaseGame

var hud: Hud
var label: Label
var on_done: Callable
var stats: Dictionary
var anything: Variant
var target
var part: Part
var huds: Array[Hud]
var callbacks: Array[Callable]
var rows: Array[Dictionary]
var grid: Array[Array]
var loose: Array
@onready var child = $Child


func spawn(_name: String) -> void:
	pass


class Part:
	var label: Callable
	var icon: Label
