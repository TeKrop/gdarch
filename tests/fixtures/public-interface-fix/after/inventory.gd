class_name Inventory
extends Node

var items: Array[String] = []


func add(item: String) -> void:
	items.append(item)


func remove(item: String) -> void:
	items.erase(item)
