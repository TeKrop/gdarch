extends Node


func _process(_delta: float) -> void:
	print("tick")


func stop() -> void:
<<<<<<< ours
	set_process(false)
=======
	set_process(true)
>>>>>>> theirs
