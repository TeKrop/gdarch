extends Node2D

const ICON = preload("res://art/icon.png")
const SAME_ICON = preload("uid://icon")
const LEVELS = "res://levels"
const GONE = preload("uid://gone_icon")
const MOVED = "res://sprites/icon.png"


func level_path(level: String) -> String:
	return "res://levels/%s.tscn" % level


func save_path(slot: String) -> String:
	return "res://saves/" + slot
