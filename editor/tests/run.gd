@tool
extends SceneTree
## Runs every `test_*` function below in a headless editor, and exits with 1 on a failure.
## `just plugin-test` starts it, with the repository's gdarch first on `PATH`.

const ADDON := "res://addons/gdarch"
const LIMIT_MS := 60_000

var _errors := ErrorCounter.new()
var _failures := 0


## Counts script errors, because a test that hits one stops there without failing.
class ErrorCounter:
	extends Logger

	var count := 0


	func _log_error(
		_function: String,
		_file: String,
		_line: int,
		_code: String,
		_rationale: String,
		_editor_notify: bool,
		error_type: int,
		_script_backtraces: Array[ScriptBacktrace],
	) -> void:
		if error_type == ERROR_TYPE_SCRIPT:
			count += 1


func _initialize() -> void:
	OS.add_logger(_errors)
	# Nodes enter the tree only after this function (scene/main/scene_tree.cpp, 4.7-stable,
	# lines 589-590; 4.8-stable, lines 590-591).
	await process_frame
	_load_every_script()
	if _failures == 0:
		for method in get_method_list():
			var name: String = method.name
			if name.begins_with("test_"):
				await _run_test(name)
	_delete_project()
	print("plugin-test: %d failure(s)" % _failures)
	OS.remove_logger(_errors)
	quit(1 if _failures > 0 else 0)


func test_the_search_takes_the_cargo_folder_before_path() -> void:
	var cargo_home := OS.get_environment("CARGO_HOME")
	print("DIAG os=", OS.get_name(), " cargo=", cargo_home, " len=", OS.get_environment("PATH").length())
	for folder in OS.get_environment("PATH").split(";", false).slice(0, 6):
		print("DIAG ", folder, " ", FileAccess.file_exists(folder.path_join("gdarch.exe")))
	var from_path: String = _addon("binary.gd").find()
	_equal(from_path.get_file().get_basename(), "gdarch", "the gdarch on PATH")
	_equal(from_path.is_absolute_path(), true, "an absolute path")

	var home := DirAccess.create_temp("gdarch-test")
	home.make_dir("bin")
	var in_cargo := home.get_current_dir().path_join("bin").path_join(from_path.get_file())
	DirAccess.copy_absolute(from_path, in_cargo)
	OS.set_environment("CARGO_HOME", home.get_current_dir())
	_equal(_addon("binary.gd").find(), in_cargo, "the gdarch of the cargo folder")

	OS.set_environment("CARGO_HOME", cargo_home)
	DirAccess.remove_absolute(in_cargo)
	home.remove("bin")


func test_a_command_returns_its_code_and_both_outputs() -> void:
	var gdarch: String = _addon("binary.gd").find()
	var good: Dictionary = await _addon("runner.gd").new().run(gdarch, ["--schema-version"])
	_equal(good, { "exit_code": 0, "stdout": "3\n", "stderr": "" }, "--schema-version")

	var bad: Dictionary = await _addon("runner.gd").new().run(gdarch, ["check", "/no/such/folder"])
	_equal(bad.exit_code, 2, "the exit code of a bad path")
	_equal(bad.stderr.is_empty(), false, "stderr has the reason")


func test_output_larger_than_a_pipe_arrives_whole() -> void:
	var gdarch: String = _addon("binary.gd").find()
	var arguments := ["check", "--format", "json", _project_with_violations(2000)]
	var result: Dictionary = await _addon("runner.gd").new().run(gdarch, arguments)
	_equal(result.stdout.length() > 200_000, true, "the JSON is larger than a pipe")
	var document: Dictionary = JSON.parse_string(result.stdout)
	_equal(int(document.summary.errors), 2000, "the errors of the JSON")


func test_a_check_reads_the_json_and_deletes_its_file() -> void:
	var gdarch: String = _addon("binary.gd").find()
	var document: Dictionary = await _addon("check.gd").new().run(
		gdarch,
		_project_with_violations(3),
	)
	_equal(document.has("error"), false, "no error")
	_equal(int(document.summary.errors), 3, "the errors of the summary")
	_equal(
		FileAccess.file_exists(_addon("check.gd").output_path()),
		false,
		"the output file exists",
	)


func test_a_check_that_fails_says_why_in_one_line() -> void:
	var gdarch: String = _addon("binary.gd").find()
	var project := _project_with_violations(1)
	_write(project.path_join("gdarch.toml"), "preset = [")
	var failed: Dictionary = await _addon("check.gd").new().run(gdarch, project)
	_equal(failed.error.contains("gdarch.toml"), true, "the error names the file")
	_equal(failed.error.contains("\n"), false, "the error has one line")

	var missing: Dictionary = await _addon("check.gd").new().run("/no/such/gdarch", project)
	_equal(missing.error.begins_with("gdarch failed"), true, "a binary that can't start")
	_equal(missing.error.contains("\n"), false, "the error has one line")


func test_the_dock_checks_the_project_on_a_click() -> void:
	var dock := _new_dock()
	_equal(dock.title, "gdarch", "the title before a check")
	_equal(dock.layout_key, "gdarch", "the layout key")
	_equal(dock.default_slot, EditorDock.DOCK_SLOT_BOTTOM, "the slot")

	var button: Button = _button(dock)
	button.pressed.emit()
	_equal(button.disabled, true, "the button during a check")
	var deadline := Time.get_ticks_msec() + LIMIT_MS
	while button.disabled and Time.get_ticks_msec() < deadline:
		await process_frame
	_equal(button.disabled, false, "the button after a check")
	_equal(_status(dock).contains(" errors, "), true, "counts, not: " + _status(dock))
	dock.free()


func test_the_plugin_adds_its_dock() -> void:
	var deadline := Time.get_ticks_msec() + LIMIT_MS
	while _docks_of_the_plugin().is_empty() and Time.get_ticks_msec() < deadline:
		await process_frame
	_equal(_docks_of_the_plugin().size(), 1, "the docks of the plugin")


func test_a_dock_freed_during_a_check_stops_it() -> void:
	var dock := _new_dock()
	var button: Button = _button(dock)
	button.pressed.emit()
	dock.free()
	# A gdarch that still runs would write its file in this time.
	var written := false
	var deadline := Time.get_ticks_msec() + 2000
	while not written and Time.get_ticks_msec() < deadline:
		await process_frame
		written = FileAccess.file_exists(_addon("check.gd").output_path())
	_equal(written, false, "the output file exists")


func test_the_dock_shows_the_counts_and_the_failures() -> void:
	var dock := _new_dock()
	dock.show_result({ "summary": { "errors": 1.0, "warnings": 2.0 } })
	_equal(_status(dock), "1 error, 2 warnings", "the counts")
	_equal(dock.title, "gdarch (3)", "the title with violations")
	dock.show_result({ "error": "gdarch failed" })
	_equal(_status(dock), "gdarch failed", "the failure")
	_equal(dock.title, "gdarch (3)", "the title after a failure")
	dock.show_result({ "summary": { "errors": 0.0, "warnings": 0.0 } })
	_equal(_status(dock), "0 errors, 0 warnings", "no violation")
	_equal(dock.title, "gdarch", "the title without violations")
	dock.free()


func test_the_dock_says_when_there_is_no_binary() -> void:
	var path := OS.get_environment("PATH")
	OS.set_environment("PATH", "")
	var dock := _new_dock()
	var button: Button = _button(dock)
	button.pressed.emit()
	_equal(_status(dock).begins_with("This plugin needs gdarch"), true, "the text")
	_equal(button.disabled, false, "the button")
	OS.set_environment("PATH", path)
	dock.free()


## A broken script loads anyway (modules/gdscript/gdscript_resource_format.cpp, 4.7-stable, line
## 50; 4.8-stable, line 54), and `can_instantiate` is what tells it apart.
func _load_every_script() -> void:
	for file in DirAccess.get_files_at(ADDON):
		if file.get_extension() == "gd":
			var script := load(ADDON.path_join(file)) as Script
			_equal(script != null and script.can_instantiate(), true, file + " loads")


func _run_test(name: String) -> void:
	var failures := _failures
	var errors := _errors.count
	await call(name)
	_equal(_errors.count - errors, 0, "script errors")
	print("%s %s" % ["ok  " if _failures == failures else "FAIL", name])


func _equal(actual: Variant, expected: Variant, what: String) -> void:
	if actual != expected:
		_failures += 1
		printerr("  %s: expected %s, got %s" % [what, expected, actual])


## Loaded by name, so a broken script fails the run instead of stopping this file from loading.
func _addon(file: String) -> GDScript:
	return load(ADDON.path_join(file))


func _new_dock() -> EditorDock:
	var dock: EditorDock = _addon("dock.gd").new()
	root.add_child(dock)
	return dock


func _docks_of_the_plugin() -> Array[Node]:
	return root.find_children("*", "EditorDock", true, false).filter(
		func(dock: EditorDock) -> bool:
			return dock.layout_key == "gdarch",
	)


func _button(dock: EditorDock) -> Button:
	return dock.find_children("*", "Button", true, false)[0]


func _status(dock: EditorDock) -> String:
	var label: Label = dock.find_children("*", "Label", true, false)[0]
	return label.text


## A project outside `editor/` whose one script fails `upward-node-access` `count` times.
func _project_with_violations(count: int) -> String:
	var folder := _project_folder()
	DirAccess.make_dir_recursive_absolute(folder)
	DirAccess.remove_absolute(folder.path_join("gdarch.toml"))
	_write(folder.path_join("project.godot"), "config_version=5\n")
	var lines := PackedStringArray(["extends Node", "", "", "func _ready() -> void:"])
	for i in count:
		lines.append('\tget_node("../Sibling%d").hide()' % i)
	_write(folder.path_join("main.gd"), "\n".join(lines) + "\n")
	return folder


func _project_folder() -> String:
	return OS.get_temp_dir().path_join("gdarch-plugin-test-%d" % OS.get_process_id())


func _delete_project() -> void:
	for file in DirAccess.get_files_at(_project_folder()):
		DirAccess.remove_absolute(_project_folder().path_join(file))
	DirAccess.remove_absolute(_project_folder())


func _write(path: String, text: String) -> void:
	var file := FileAccess.open(path, FileAccess.WRITE)
	file.store_string(text)
