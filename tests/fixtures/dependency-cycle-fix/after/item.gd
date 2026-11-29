extends Node

signal sold


func sell() -> void:
	sold.emit()
