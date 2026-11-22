extends Node2D

const Score = preload("res://score.gd")
const HighScore = preload("res://high_score.gd")


func add_score(points: int) -> void:
	Score.value += points
	HighScore.value = maxi(HighScore.value, Score.value)
