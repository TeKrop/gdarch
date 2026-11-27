extends Node2D

var score := 0


func _ready() -> void:
	Events.door_opened.connect(_on_door_opened)
	Game.paused.connect(_on_door_opened)
	Events.coin_taken.connect(_on_door_opened)
	Events.gate_closed.connect(_on_door_opened)


func _on_door_opened() -> void:
	score += 1
	Events.emit_signal("score_changed", score)
