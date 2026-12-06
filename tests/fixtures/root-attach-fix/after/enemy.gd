extends CharacterBody3D

signal blast_spawned(blast: Node3D)

const Blast := preload("res://blast.tscn")


func explode() -> void:
	var blast := Blast.instantiate()
	blast.position = position
	blast_spawned.emit(blast)
