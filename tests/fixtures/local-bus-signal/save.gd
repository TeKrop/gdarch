extends Node


func _ready() -> void:
	Events.saved.connect(queue_free)
	Events.saved.emit()
