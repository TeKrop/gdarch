extends Node2D

@export var target: NodePath


func _process(_delta: float) -> void:
	look_at(get_node(target).global_position)
