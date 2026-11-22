extends CharacterBody2D

@export var jump_sound: AudioStream
@export var sound: Sound


func jump() -> void:
	sound.play_effect(jump_sound)
