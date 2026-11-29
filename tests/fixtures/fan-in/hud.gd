extends Node
const Score = preload("res://score.gd")
const Lives = preload("res://lives.gd")

func _ready():
	Events.changed.emit()
