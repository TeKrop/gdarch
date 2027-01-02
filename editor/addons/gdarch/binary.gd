@tool
extends RefCounted
## Finds the gdarch installed on this machine.


## The absolute path of the first gdarch in the cargo folder, then in `PATH`. Empty when there
## is none.
static func find() -> String:
	var windows := OS.get_name() == "Windows"
	var file := "gdarch.exe" if windows else "gdarch"
	var folders := PackedStringArray([_cargo_home(windows).path_join("bin")])
	folders.append_array(OS.get_environment("PATH").split(";" if windows else ":", false))
	for folder in folders:
		var path := folder.path_join(file)
		if path.is_absolute_path() and FileAccess.file_exists(path):
			return path
	return ""


static func _cargo_home(windows: bool) -> String:
	var folder := OS.get_environment("CARGO_HOME")
	if folder.is_empty():
		return OS.get_environment("USERPROFILE" if windows else "HOME").path_join(".cargo")
	return folder
