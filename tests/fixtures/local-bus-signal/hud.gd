extends Node2D


func _ready() -> void:
	Events.player_died.connect(hide)
	Events.connect("score_changed", _on_score_changed)


func _on_score_changed(_score: int) -> void:
	show()


func _wait_for_gate() -> void:
	await Events.gate_closed
	show()
