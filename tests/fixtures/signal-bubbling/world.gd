extends Node2D

signal player_died
signal player_hit


func _ready() -> void:
	$Player.died.connect(player_died.emit)
	$Player.hit.connect(_on_player_hit)


func _on_player_hit() -> void:
	player_hit.emit()
