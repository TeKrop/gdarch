extends Node2D

signal player_died


func _ready() -> void:
	$Player.died.connect(player_died.emit)
