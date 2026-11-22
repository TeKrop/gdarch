extends CharacterBody2D

@export var jump_sound: AudioStream


func jump() -> void:
	Sound.play_effect(jump_sound)
