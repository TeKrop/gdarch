extends Node2D


func _ready() -> void:
	call_deferred("spawn")


func spawn() -> void:
	$Enemy.set("visible", true)
