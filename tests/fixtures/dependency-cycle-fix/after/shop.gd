extends Node

const Item := preload("res://item.gd")

var coins := 0


func add_item() -> Node:
	var item := Item.new()
	item.sold.connect(_on_item_sold)
	return item


func _on_item_sold() -> void:
	coins += 1
