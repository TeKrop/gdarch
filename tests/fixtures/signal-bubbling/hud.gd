extends Node2D


func _ready() -> void:
	$Player.died.connect(_on_player_died)


func _on_player_died() -> void:
	hide()
