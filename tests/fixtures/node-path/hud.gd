extends Control


func refresh() -> void:
	show()


func _on_pause_pressed() -> void:
	get_node("..").pause()
