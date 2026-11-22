extends Control

const Score = preload("res://score.gd")
const Lives = preload("res://lives.gd")
const Clock = preload("res://clock.gd")


func _process(_delta: float) -> void:
	$Stats.text = "Score: %d  Lives: %d" % [Score.value, Lives.value]
	$Clock.text = "%d s" % Clock.value
