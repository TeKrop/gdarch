extends Node2D

var score := 0


func _ready() -> void:
	$Coin.collected.connect(add_score)


func add_score(points: int) -> void:
	score += points
