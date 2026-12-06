class_name Player
extends CharacterBody2D

const SCENE := preload("res://player.tscn")


static func create() -> Player:
	return SCENE.instantiate()
