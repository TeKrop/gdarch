extends Label

const Score = preload("res://score.gd")


func _process(_delta: float) -> void:
	text = "Score: %d" % Score.value
