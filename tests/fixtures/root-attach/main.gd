extends Node


func show_popup(popup: Window) -> void:
	get_tree().root.add_child(popup)
	get_tree().get_root().add_child.call_deferred(popup)
	add_child(popup)
	get_tree().root.content_scale_factor = 2.0
