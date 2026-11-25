extends Node2D

@export var tint := Color.WHITE


func _ready() -> void:
	$Sprite.modulate = tint
