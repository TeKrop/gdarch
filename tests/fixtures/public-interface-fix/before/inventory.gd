class_name Inventory
extends Node

var items: Array[String] = []


func add(item: String) -> void:
	items.append(item)


func remove(item: String) -> void:
	items.erase(item)


func save(path: String) -> void:
	var file := FileAccess.open(path, FileAccess.WRITE)
	file.store_var(items)


func load_from(path: String) -> void:
	var file := FileAccess.open(path, FileAccess.READ)
	items.assign(file.get_var())
