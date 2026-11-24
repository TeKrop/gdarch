extends Control

@export var player: Player


func _ready() -> void:
	player.health_changed.connect(_on_player_health_changed)


func _on_player_health_changed(health: int) -> void:
	%Health.text = str(health)
