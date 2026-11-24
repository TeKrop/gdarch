class_name Boss
extends Enemy

var phase := 1


func enter_next_phase() -> void:
	phase += 1
	damage *= 2
