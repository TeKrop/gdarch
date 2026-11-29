class_name Level
extends Node2D

var score := 0

@onready var player: Player = $Player


func _ready() -> void:
	player.coin_collected.connect(_on_player_coin_collected)


func _on_player_coin_collected() -> void:
	score += 1
