extends Node2D


func open() -> void:
	Events.door_opened.emit()
	Game.paused.emit()
