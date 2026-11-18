extends Area2D
const Scene = preload("bullet.tscn")


static func make() -> Area2D:
	return Scene.instantiate()
