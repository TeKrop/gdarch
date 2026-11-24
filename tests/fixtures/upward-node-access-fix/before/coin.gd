extends Area2D


func _on_body_entered(_body: Node2D) -> void:
	get_parent().add_score(1)
	queue_free()
