extends Control


func set_score(score: int) -> void:
	$Margin/Panel/Score.text = str(score)
