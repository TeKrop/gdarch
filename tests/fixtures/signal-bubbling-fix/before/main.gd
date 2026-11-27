extends Node

signal game_over


func _ready() -> void:
	$Level.player_died.connect(_on_player_died)


func _on_player_died() -> void:
	game_over.emit()
