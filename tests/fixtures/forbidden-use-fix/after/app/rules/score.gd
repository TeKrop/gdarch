extends Node

signal changed(points: int)

var points := 0


func add(amount: int) -> void:
	points += amount
	changed.emit(points)
