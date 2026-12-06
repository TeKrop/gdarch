extends CharacterBody3D

const Blast := preload("res://blast.tscn")


func explode() -> void:
	var blast := Blast.instantiate()
	blast.position = position
	get_tree().root.add_child(blast)
