extends CharacterBody2D

var health := 3


func take_damage(amount: int) -> void:
	health -= amount
	get_tree().root.get_node("Main/Hud").update_health(health)
