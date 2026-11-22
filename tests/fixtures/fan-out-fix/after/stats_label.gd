extends Label

const Score = preload("res://score.gd")
const Lives = preload("res://lives.gd")


func _process(_delta: float) -> void:
	text = "Score: %d  Lives: %d" % [Score.value, Lives.value]
