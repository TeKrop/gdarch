extends Node

var untyped: Array = []


func test_it() -> void:
	untyped[0].call("_ok")
	untyped[0].call("go")
