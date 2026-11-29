extends Node2D

const ICON = preload("res://art/icon.png")
const SAME_ICON = preload("uid://icon")
const LEVELS = "res://levels"
const GONE = preload("uid://gone_icon")
const MOVED = "res://sprites/icon.png"
const WRONG_CASE = "res://Events.gd"
const DEBUG_ICON = "uid://debug_icon"
const DEBUG_FOLDER = "res://levels/"


func level_path(level: String) -> String:
	return "res://levels/%s.tscn" % level


func save_path(slot: String) -> String:
	return "res://saves/" + slot


const IGNORED_FILE = "res://ignored/data.ptex"
const IGNORED_FOLDER = "res://ignored"
const FORMAT = "res://art/%s.png"
const SCHEME = "uid://"
const TOOL_ONLY = "res://../modules"
