extends Label

const GameState = preload("res://game_state.gd")


func _ready() -> void:
	text = "Best: %d" % GameState.high_score
