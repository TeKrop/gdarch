class_name Player
extends CharacterBody2D

signal coin_collected


func collect_coin() -> void:
	coin_collected.emit()
