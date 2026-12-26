extends Node

var kept: FileStorage


func _ready() -> void:
	var storage: Storage = FileStorage.new()
	print(storage)
