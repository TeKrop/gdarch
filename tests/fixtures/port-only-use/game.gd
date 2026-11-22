extends Node

const Cached = preload("res://storage/cached_storage.gd")

var storage: Storage = FileStorage.new()
var file_storage: FileStorage


func end(score: int) -> void:
	storage.save(score)
