extends Node2D


func _ready() -> void:
	Events.player_died.connect(hide)
	Events.connect("score_changed", _on_score_changed)


func _on_score_changed(_score: int) -> void:
	show()
