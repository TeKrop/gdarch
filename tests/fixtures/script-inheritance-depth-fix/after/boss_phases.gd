class_name BossPhases
extends Node

@export var enemy: Enemy

var phase := 1


func enter_next_phase() -> void:
	phase += 1
	enemy.damage *= 2
