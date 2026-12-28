extends RefCounted

var _thread := Thread.new()


func stop() -> void:
	_thread.wait_to_finish()
