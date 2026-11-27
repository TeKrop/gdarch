extends CharacterBody2D


func take_hit() -> void:
	Events.player_died.emit()
