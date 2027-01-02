@tool
extends RefCounted
## Runs `gdarch check` and reads its JSON.

const Runner := preload("runner.gd")

var _runner := Runner.new()


## Checks the project at `project` with the gdarch at `binary`. Returns the JSON document, or
## `{"error": <one line>}`.
func run(binary: String, project: String) -> Dictionary:
	var file := output_path()
	var result: Dictionary = await _runner.run(
		binary,
		["check", "--format", "json", "--quiet", "-o", file, project],
	)
	var text := FileAccess.get_file_as_string(file)
	_delete_output()
	var exit_code: int = result.exit_code
	if exit_code == 0 or exit_code == 1:
		var json := JSON.new()
		if json.parse(text) == OK and json.data is Dictionary and json.data.has("summary"):
			return json.data
		return { "error": "gdarch failed: the plugin can't read its output" }
	var reason: String = result.stderr.strip_edges().get_slice("\n", 0)
	return { "error": "gdarch failed with exit code %d: %s" % [exit_code, reason] }


## Stops the check that runs, if any, and deletes its file.
func stop() -> void:
	_runner.stop()
	_delete_output()


## Where gdarch writes its JSON. The process ID keeps two editors apart.
static func output_path() -> String:
	return OS.get_temp_dir().path_join("gdarch-%d.json" % OS.get_process_id())


static func _delete_output() -> void:
	if FileAccess.file_exists(output_path()):
		DirAccess.remove_absolute(output_path())
