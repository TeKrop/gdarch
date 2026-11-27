extends Area2D


func take() -> void:
	Events.coin_taken.emit()
