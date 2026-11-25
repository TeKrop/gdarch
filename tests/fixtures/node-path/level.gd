extends Node2D


func _ready() -> void:
	$Hud.refresh()
	$Player.show()


func pause() -> void:
	get_tree().paused = true
