extends Node

const Shop := preload("res://shop.gd")


func sell(shop: Shop) -> void:
	shop.earn(1)
