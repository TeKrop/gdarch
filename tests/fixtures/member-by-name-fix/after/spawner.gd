extends Node2D


func _ready() -> void:
	spawn.call_deferred()


func spawn() -> void:
	$Enemy.visible = true
