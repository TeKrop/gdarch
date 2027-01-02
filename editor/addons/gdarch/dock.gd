@tool
extends EditorDock
## The `Check` button, and the counts of the last check.

const Binary := preload("binary.gd")
const Check := preload("check.gd")
const NO_BINARY := "This plugin needs gdarch, a command-line tool that checks your project."

var _checker := Check.new()
var _button := Button.new()
var _status := Label.new()


func _init() -> void:
	title = "gdarch"
	# Without a key, Godot stores the dock's position under its title, which changes.
	layout_key = "gdarch"
	icon_name = &"NodeWarning"
	default_slot = DOCK_SLOT_BOTTOM
	available_layouts = DOCK_LAYOUT_ALL

	_button.text = "Check"
	_button.pressed.connect(_check)
	_status.size_flags_horizontal = SIZE_EXPAND_FILL
	# A long error is cut at the dock's edge, and the tooltip has all of it.
	_status.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
	_status.mouse_filter = MOUSE_FILTER_STOP
	var line := HBoxContainer.new()
	line.size_flags_vertical = SIZE_SHRINK_BEGIN
	line.add_child(_button)
	line.add_child(_status)
	add_child(line)


## gdarch outlives the editor, so a dock that goes away stops its check.
func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE:
		_checker.stop()


## Shows what `check.gd` returned: the counts, or the error. An error keeps the
## title, since `gdarch` alone means no violation.
func show_result(result: Dictionary) -> void:
	if result.has("error"):
		_show_status(result.error)
		return
	var errors := int(result.summary.errors)
	var warnings := int(result.summary.warnings)
	title = "gdarch (%d)" % (errors + warnings) if errors + warnings > 0 else "gdarch"
	_show_status("%s, %s" % [_count(errors, "error"), _count(warnings, "warning")])


func _check() -> void:
	var binary := Binary.find()
	if binary.is_empty():
		show_result({ "error": NO_BINARY })
		return
	_button.disabled = true
	_show_status("Checking...")
	show_result(await _checker.run(binary, ProjectSettings.globalize_path("res://")))
	_button.disabled = false


func _show_status(text: String) -> void:
	_status.text = text
	_status.tooltip_text = text


func _count(number: int, noun: String) -> String:
	return "%d %s%s" % [number, noun, "" if number == 1 else "s"]
