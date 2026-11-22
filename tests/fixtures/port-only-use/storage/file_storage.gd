class_name FileStorage
extends Storage


func save(score: int) -> void:
	var file := FileAccess.open("user://score", FileAccess.WRITE)
	file.store_32(score)


static func make() -> FileStorage:
	return FileStorage.new()
