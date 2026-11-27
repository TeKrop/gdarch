extends Node2D

signal lost
signal defeated
signal hurt


func _ready() -> void:
	$World.player_died.connect(_on_player_died)
	$World.player_hit.connect(hurt.emit)


func _on_player_died() -> void:
	defeated.emit()


func _on_world_player_died() -> void:
	lost.emit()
