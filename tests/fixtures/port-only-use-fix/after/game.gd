extends Node

var storage: Storage = FileStorage.new()


func end(score: int) -> void:
	storage.save(score)
