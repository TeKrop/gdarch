extends Node2D


func _ready() -> void:
	Events.door_opened.connect(_on_door_opened)


func _on_door_opened() -> void:
	Events.level_finished.emit()
