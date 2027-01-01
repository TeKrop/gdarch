class_name Player
extends CharacterBody2D

var health := 10

@onready var health_bar: HealthBar = $HealthBar


func take_damage(amount: int) -> void:
	health -= amount
	health_bar.show_health(health)
