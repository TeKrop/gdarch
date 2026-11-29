class_name Player
extends CharacterBody2D


func collect_coin() -> void:
	var level := get_parent() as Level
	level.add_score(1)
