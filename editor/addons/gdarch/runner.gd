@tool
extends RefCounted
## Runs one gdarch command without freezing the editor.
##
## Never use `OS.execute` here: on Linux and macOS it goes through a shell without escaping the
## arguments, so a project folder with backticks in its name would run a command.

const CHUNK := 65536

## The process of the command that runs, or -1.
var _pid := -1


## Runs the binary at the absolute `path`. Returns its `exit_code`, `stdout` and `stderr`. The
## exit code is none of gdarch's 0, 1 and 2 when the binary didn't start.
func run(path: String, arguments: PackedStringArray) -> Dictionary:
	var process := OS.execute_with_pipe(path, arguments, false)
	if process.is_empty():
		return { "exit_code": -1, "stdout": "", "stderr": "Could not start " + path }
	var tree: SceneTree = Engine.get_main_loop()
	var stdout := PackedByteArray()
	var stderr := PackedByteArray()
	_pid = process.pid
	# gdarch blocks for good on a full pipe, so read both while it runs.
	while OS.is_process_running(_pid):
		_drain(process.stdio, stdout)
		_drain(process.stderr, stderr)
		await tree.process_frame
	# It can write between the last read and its exit.
	_drain(process.stdio, stdout)
	_drain(process.stderr, stderr)
	var exit_code := OS.get_process_exit_code(_pid)
	_pid = -1
	return {
		"exit_code": exit_code,
		"stdout": stdout.get_string_from_utf8(),
		"stderr": stderr.get_string_from_utf8(),
	}


## Kills the command that runs, if any.
func stop() -> void:
	if _pid != -1:
		OS.kill(_pid)
		_pid = -1


static func _drain(pipe: FileAccess, into: PackedByteArray) -> void:
	var chunk := pipe.get_buffer(CHUNK)
	while not chunk.is_empty():
		into.append_array(chunk)
		chunk = pipe.get_buffer(CHUNK)
