extends Control

signal closed


func _ready() -> void:
	%Resume.pressed.connect(_on_resume_pressed)


func _on_resume_pressed() -> void:
	closed.emit()
