extends Node


func _on_level_won(points: int) -> void:
	Score.best = maxi(Score.best, points)
