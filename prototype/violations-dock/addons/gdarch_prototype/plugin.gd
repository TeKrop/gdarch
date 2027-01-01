@tool
extends EditorPlugin
## PROTOTYPE, throwaway. Three docks for gdarch's violations, switched from the purple bar.
## Question: what should the dock look like, and how does a reader move through it? (#405)

const Shell := preload("shell.gd")

var dock: EditorDock
var shell: Shell


func _enter_tree() -> void:
	shell = Shell.new()
	shell.name = "Shell"
	shell.slot_wanted.connect(_move_to)
	dock = EditorDock.new()
	dock.title = "gdarch"
	dock.layout_key = "gdarch_prototype"
	dock.icon_name = &"NodeWarning"
	dock.available_layouts = EditorDock.DOCK_LAYOUT_ALL
	dock.default_slot = EditorDock.DOCK_SLOT_BOTTOM
	dock.add_child(shell)
	add_dock(dock)
	dock.make_visible.call_deferred()


func _exit_tree() -> void:
	remove_dock(dock)
	dock.queue_free()


func _move_to(slot: EditorDock.DockSlot) -> void:
	if dock.default_slot == slot:
		return
	remove_dock(dock)
	dock.default_slot = slot
	add_dock(dock)
	dock.make_visible.call_deferred()
