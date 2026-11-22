class_name Hud
extends Control

@export var card: Card


func _ready() -> void:
	card.flipped.connect(queue_redraw)
