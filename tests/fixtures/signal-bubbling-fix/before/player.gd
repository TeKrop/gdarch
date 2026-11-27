extends CharacterBody2D

signal died


func take_hit() -> void:
	died.emit()
