class_name Loads
extends Node

const CARD := "res://app/ui/card.png"
const ART := preload("ui/card.png")


func _ready() -> void:
	load("app/ui/card.png")
	load("uid://b1card")
	load(CARD)
	load(Loads.CARD)
	ResourceLoader.load("res://app/ui/gone.png")
	ResourceLoader.load_threaded_request("res://app/ui/skin.tres")


func _passes(id: String) -> void:
	# A relative load() starts at the project root, so it names `ui/card.png`.
	load("ui/card.png")
	load("uid://unknown")
	load("user://app/ui/card.png")
	load("res://app/ui/%s.png" % id)
	load(id)
	ResourceLoader.exists("res://app/ui/card.png")
	load("res://app/glow.tres")
