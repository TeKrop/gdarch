extends CharacterBody2D

signal health_changed(health: int)

var health := 3


func take_damage(amount: int) -> void:
	health -= amount
	health_changed.emit(health)
