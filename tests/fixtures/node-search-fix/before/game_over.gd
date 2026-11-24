extends Control


func _ready() -> void:
	var player = get_tree().current_scene.find_child("Player")
	player.died.connect(show)
