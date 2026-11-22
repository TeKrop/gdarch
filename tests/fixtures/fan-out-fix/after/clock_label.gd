extends Label

const Clock = preload("res://clock.gd")


func _process(_delta: float) -> void:
	text = "%d s" % Clock.value
