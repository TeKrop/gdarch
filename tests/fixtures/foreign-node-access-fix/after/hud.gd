extends Control

@onready var _panel: Control = %Panel
@onready var _score: Label = %Score


func show_score(score: int) -> void:
	_score.text = str(score)
	_panel.visible = true
