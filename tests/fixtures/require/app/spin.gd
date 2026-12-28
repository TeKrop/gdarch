extends Node

var _angle := 0.0


func _ready() -> void:
	# set_process(false) in a comment is no call.
	print("set_process(false)")


func _process(delta: float) -> void:
	_angle += delta


func _physics_process(delta: float) -> void:
	_angle -= delta
