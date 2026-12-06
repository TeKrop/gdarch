extends Node3D


func _ready() -> void:
	$Enemy.blast_spawned.connect($Effects.add_child)
