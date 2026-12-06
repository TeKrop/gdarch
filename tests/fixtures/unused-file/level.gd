extends Node2D


func _ready() -> void:
	add_child(Player.create())
