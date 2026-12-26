extends Node

var kept: FileStorage


func _ready() -> void:
	var storage: Storage = FileStorage.new()
	print(storage)


func _exit_tree() -> void:
	var storage: Storage = kept
	if storage is FileStorage:
		print((storage as FileStorage).get_script())
