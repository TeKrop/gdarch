extends Node


func _ready() -> void:
	var game := preload("res://game.gd").new()
	game.storage = FileStorage.new()
	add_child(game)
