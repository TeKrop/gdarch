extends Node

const Item := preload("res://item.gd")

var coins := 0


func add_item() -> Node:
	return Item.new()


func earn(amount: int) -> void:
	coins += amount
