extends Area2D

signal collected(points: int)


func _on_body_entered(_body: Node2D) -> void:
	collected.emit(1)
	queue_free()
