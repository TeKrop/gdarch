@tool
extends RefCounted
## PROTOTYPE. Runs gdarch, reads its JSON, opens files. Shared by the three variants.

## Placeholder texts. Where the real ones come from is #407.
const PLAIN := {
	"folder-cycle": ["Folders that depend on each other", "Each folder needs the other, so you can't change, move or reuse one alone."],
	"dependency-cycle": ["Files that depend on each other", "Each file needs the others to load, so a change in one can break them all."],
	"class-ref-cycle": ["Classes that name each other", "The files name each other's class, so you can't understand or reuse one alone."],
	"signal-by-name": ["Signal written as a string", "Godot can't check a string. If you rename the signal, this fails only when the game runs."],
	"upward-node-access": ["Script that reaches its parent", "The scene works only under this parent. Run it alone or move it, and it breaks."],
	"root-node-access": ["Node looked up from the root", "The path is the whole scene tree. Moving any node above it breaks this line."],
	"missing-resource-path": ["Path that leads to nothing", "The file was moved, renamed or deleted, so loading it fails."],
	"public-interface": ["Class with too many public members", "Other scripts can call all of them, so each is hard to change."],
}
const VERBS := {
	"extends": "extends", "class-ref": "names the class of", "preload": "preloads", "load": "loads",
	"attaches": "has the script", "instances": "instances", "signal-connect": "connects a signal with",
	"autoload": "uses the autoload", "node-path": "reads a node of", "resource-ref": "uses the resource",
}


static func title(v: Dictionary) -> String:
	return PLAIN[v.rule][0] if v.rule in PLAIN else v.rule


static func why(v: Dictionary) -> String:
	return PLAIN[v.rule][1] if v.rule in PLAIN else v.message


static func is_tangle(v: Dictionary) -> bool:
	return v.has("members")


static func place(v: Dictionary) -> String:
	return "%s:%d" % [v.path.get_file(), v.line] if v.has("line") else v.path.get_file()


## The code on the violation's line. gdarch doesn't send it, so this reads the file.
static func code(v: Dictionary) -> String:
	if not v.has("line"):
		return ""
	var lines := FileAccess.get_file_as_string("res://" + v.path).split("\n")
	return lines[int(v.line) - 1].strip_edges() if v.line <= lines.size() else ""


## Every link of a tangle, member to member, fewest places first: the first ones are the
## cheapest to cut.
static func links(v: Dictionary) -> Array[Dictionary]:
	var members := {}
	for m: String in v.members:
		members[m] = true
	var by_pair := {}
	for r: Dictionary in v.related:
		if not r.has("target"):
			continue
		var from := _member_of(r.path, members)
		var to := _member_of(r.target, members)
		if from != to:
			by_pair.get_or_add([from, to], []).append(r)
	var out: Array[Dictionary] = []
	for pair: Array in by_pair:
		out.append({"from": pair[0], "to": pair[1], "places": by_pair[pair]})
	out.sort_custom(func(a: Dictionary, b: Dictionary) -> bool: return a.places.size() < b.places.size())
	return out


## The one loop the message names, in order. The JSON has no field for it, so this parses the
## text, which a real plugin must not do.
static func loop(v: Dictionary, all: Array[Dictionary]) -> Array[Dictionary]:
	var names: PackedStringArray = v.message.substr(v.message.find(": ") + 2).split(" -> ")
	var out: Array[Dictionary] = []
	for i in names.size() - 1:
		for link in all:
			if link.from == names[i] and link.to == names[i + 1]:
				out.append(link)
	return out


static func _member_of(path: String, members: Dictionary) -> String:
	while not path in members:
		if not "/" in path:
			return "."
		path = path.get_base_dir()
	return path


static func open(item: Dictionary) -> String:
	var path := "res://" + str(item.path)
	var line := int(item.get("line", 1))
	match path.get_extension():
		"gd":
			var script := load(path) as Script
			if script:
				EditorInterface.edit_script(script, line, int(item.get("column", 1)))
				EditorInterface.set_main_screen_editor("Script")
				return "script %s, line %d" % [item.path, line]
		"tscn":
			EditorInterface.open_scene_from_path(path)
			var root := EditorInterface.get_edited_scene_root()
			var node_path := _node_at(path, line)
			var node := root.get_node_or_null(node_path) if root and item.has("line") else null
			if node:
				EditorInterface.get_selection().clear()
				EditorInterface.get_selection().add_node(node)
				if node is CanvasItem or node is Node3D:
					EditorInterface.set_main_screen_editor("3D" if node is Node3D else "2D")
				return "scene %s, node %s" % [item.path, node.name]
			return "scene %s, no node selected" % item.path
		"tres":
			EditorInterface.edit_resource(load(path))
			return "resource %s in the Inspector" % item.path
	EditorInterface.select_file(path)
	return "%s in the FileSystem dock" % item.path


## The node whose section holds `line`. gdarch sends the line, which Godot can't show for a scene.
static func _node_at(path: String, line: int) -> NodePath:
	var header := RegEx.create_from_string('^\\[node name="([^"]*)"(?:.*? parent="([^"]*)")?')
	var lines := FileAccess.get_file_as_string(path).split("\n")
	for i in range(mini(line, lines.size()) - 1, -1, -1):
		var found := header.search(lines[i])
		if found:
			if found.get_start(2) < 0:
				return ^"."
			return NodePath(found.get_string(2).path_join(found.get_string(1)))
	return ^"."


## Runs `gdarch check` without freezing the editor. Returns the document, or {"error": text}.
static func check(tree: SceneTree) -> Dictionary:
	var bin := OS.get_environment("GDARCH")
	if bin.is_empty():
		bin = OS.get_environment("HOME").path_join(".cargo/bin/gdarch")
	var file := OS.get_temp_dir().path_join("gdarch-prototype-%d.json" % OS.get_process_id())
	var args := ["check", "--format", "json", "--quiet", "-o", file, ProjectSettings.globalize_path("res://")]
	var process := OS.execute_with_pipe(bin, args, false)
	if process.is_empty():
		return {"error": "can't start " + bin}
	var errors := PackedByteArray()
	while OS.is_process_running(process.pid):
		process.stdio.get_buffer(65536)
		errors.append_array(process.stderr.get_buffer(65536))
		await tree.process_frame
	errors.append_array(process.stderr.get_buffer(65536))
	var status := OS.get_process_exit_code(process.pid)
	if status != 0 and status != 1:
		return {"error": "gdarch exited with %d\n%s" % [status, errors.get_string_from_utf8()]}
	var document: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(file))
	DirAccess.remove_absolute(file)
	return document
