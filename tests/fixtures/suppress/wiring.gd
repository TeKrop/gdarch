# gdarch:allow overloaded-script -- the wiring script uses every part
extends Node

const A = preload("res://magik/a.gd")
const OTHER = preload("res://other.gd")


func _ready() -> void:
	# gdarch:allow no-print -- an own-line allow covers the next code line
	# A plain comment in between.

	print("own line")
	print("trailing")  # gdarch:allow no-print -- a trailing allow covers its line
	## gdarch:allow no-print -- a doc comment is never an allow
	print("doc comment")
	print("off rule")  # gdarch:allow no-print, upward-node-access -- the off rule stays silent
	var unused := 1  # gdarch:allow no-print -- covers nothing
