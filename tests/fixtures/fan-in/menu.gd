extends Node
const Score = preload("res://score.gd")

func _ready():
	Events.changed.emit()
