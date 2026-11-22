extends Node

var storage: FileStorage = FileStorage.new()


func end(score: int) -> void:
	storage.save(score)
