extends Control

@onready var _score: Label = $Panel/Score


func show_score(score: int) -> void:
	_score.text = str(score)
	(_score.get_parent() as Control).visible = true
