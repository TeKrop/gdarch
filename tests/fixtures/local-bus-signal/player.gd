extends Node2D


func die() -> void:
	Events.player_died.emit()
