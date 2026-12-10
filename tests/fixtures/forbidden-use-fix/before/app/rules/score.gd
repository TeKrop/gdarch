extends Node

var points := 0


func add(amount: int) -> void:
	points += amount
	Hud.show_points(points)
