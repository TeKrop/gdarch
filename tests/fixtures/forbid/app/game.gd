extends Node

# Game.comment
func _ready() -> void:
	Game.Rules.check()
	Game.state = 1  # Game.trailing
	var s := "Game.string"
	print(s)
