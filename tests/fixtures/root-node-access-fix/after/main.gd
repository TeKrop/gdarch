extends Node


func _ready() -> void:
	$Player.health_changed.connect($Hud.update_health)
