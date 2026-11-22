extends Label

const GameState = preload("res://game_state.gd")


func _process(_delta: float) -> void:
	text = "Score: %d" % GameState.score
