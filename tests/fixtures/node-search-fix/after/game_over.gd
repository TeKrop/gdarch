extends Control

@export var player: Player


func _ready() -> void:
	player.died.connect(show)
