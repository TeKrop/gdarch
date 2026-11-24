extends Control

@export var player: Player


func _process(_delta: float) -> void:
	%Health.text = str(player._health)
