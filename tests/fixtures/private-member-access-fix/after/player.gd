class_name Player
extends CharacterBody2D

signal health_changed(health: int)

var _health := 100


func take_damage(amount: int) -> void:
	_health -= amount
	health_changed.emit(_health)
