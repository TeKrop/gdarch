extends Label

const HighScore = preload("res://high_score.gd")


func _ready() -> void:
	text = "Best: %d" % HighScore.value
