extends Node


func _ready() -> void:
	Events.player_died.connect(_on_player_died)


func _on_player_died() -> void:
	get_tree().reload_current_scene()
