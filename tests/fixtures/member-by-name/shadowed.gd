extends Node


func local_const() -> void:
	const Global = {"a": 1}
	Global.get("a")


func match_binding(value) -> void:
	match value:
		var Global:
			Global.call("ok")
			Global.game.hud.call("ok")


class Outer:
	const Global = {"a": 1}

	class Inner:
		func read() -> void:
			Global.get("a")


class Shared:
	static var Global: Dictionary

	class Inner:
		func read() -> void:
			Global.get("a")
