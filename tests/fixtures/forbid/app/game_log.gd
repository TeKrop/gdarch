class_name GameLog
extends Node

enum Kind { MOVE, DRAW }


class Entry extends GameLog:
	var kind := Kind.MOVE


static func make() -> GameLog:
	return GameLog.new()
