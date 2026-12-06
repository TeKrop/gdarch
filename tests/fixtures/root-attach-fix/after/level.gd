extends Node3D


func _ready() -> void:
	$Enemy.blast_spawned.connect(_on_enemy_blast_spawned)


func _on_enemy_blast_spawned(blast: Node3D) -> void:
	$Effects.add_child(blast)
