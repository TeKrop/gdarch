@tool
extends EditorPlugin
## Adds the gdarch dock to the editor.

const Dock := preload("dock.gd")

var _dock: Dock


func _enter_tree() -> void:
	_dock = Dock.new()
	add_dock(_dock)


func _exit_tree() -> void:
	remove_dock(_dock)
	# The editor never frees a queued node when it quits, and the dock stops its check when freed.
	_dock.free()
