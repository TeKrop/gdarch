extends Node2D


func _ready() -> void:
	$Door.opened.connect(_on_door_opened)


func _on_door_opened() -> void:
	Events.level_finished.emit()
