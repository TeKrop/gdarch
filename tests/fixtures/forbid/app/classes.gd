extends Node

var timer: Timer


func _ready() -> void:
	timer = Timer.new()
	var kind := GameLog.Kind.MOVE
	var entry: GameLog.Entry = GameLog.Entry.new()
	entry.kind = kind
