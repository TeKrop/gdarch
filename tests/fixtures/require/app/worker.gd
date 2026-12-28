extends RefCounted

var _thread: Thread


func start() -> void:
	_thread = Thread.new()
	_thread.start(_work)


func _work() -> void:
	pass
