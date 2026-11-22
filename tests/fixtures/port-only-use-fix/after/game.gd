extends Node

var storage: Storage


func end(score: int) -> void:
	storage.save(score)
