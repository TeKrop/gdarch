class_name Level
extends Node2D

var score := 0

@onready var player: Player = $Player


func add_score(points: int) -> void:
	score += points
