extends Node

@export var score: Score


func _on_level_won(points: int) -> void:
	score.best = maxi(score.best, points)
