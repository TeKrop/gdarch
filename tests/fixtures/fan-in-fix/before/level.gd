extends Node2D

const GameState = preload("res://game_state.gd")


func add_score(points: int) -> void:
	GameState.score += points
	GameState.high_score = maxi(GameState.high_score, GameState.score)
