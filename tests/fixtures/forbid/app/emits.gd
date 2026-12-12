extends Node

signal finished

var tween: Tween


func _ready() -> void:
	tween.finished.emit()
	tween.emit_signal(
		"finished"
	)
	finished.emit()
	self.emit_signal("finished")
