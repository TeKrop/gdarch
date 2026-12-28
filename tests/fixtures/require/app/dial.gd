extends Node


func _ready() -> void:
	set_process(false)


class Dial:
	extends Node

	func _process(_delta: float) -> void:
		print("tick")
