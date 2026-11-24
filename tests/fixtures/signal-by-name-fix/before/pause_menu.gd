extends Control

signal closed


func _ready() -> void:
	%Resume.connect("pressed", _on_resume_pressed)


func _on_resume_pressed() -> void:
	emit_signal("closed")
