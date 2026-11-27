extends Area2D


func open() -> void:
	Events.door_opened.emit()
