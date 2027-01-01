@tool
extends Tree
## PROTOTYPE A. One tree, file > violation > explanation and links. Double-click opens.

signal open_wanted(item: Dictionary)

const Data := preload("data.gd")

var at_side := false


func show_violations(violations: Array) -> void:
	hide_root = true
	columns = 1 if at_side else 2
	if not at_side:
		set_column_expand_ratio(0, 4)
	item_activated.connect(_on_activated)
	item_collapsed.connect(_on_unfolded)
	var root := create_item()
	var files := {}
	for v: Dictionary in violations:
		files.get_or_add(v.path, []).append(v)
	for path: String in files:
		var row := _row(root, "%s  (%d)" % [path, files[path].size()], {"path": path})
		row.set_icon(0, get_theme_icon("Folder" if path.get_extension().is_empty() else "File", "EditorIcons"))
		for v: Dictionary in files[path]:
			_add_violation(row, v)


func _add_violation(parent: TreeItem, v: Dictionary) -> void:
	var start := "%d: " % v.line if v.has("line") else ""
	var row := _row(parent, start + v.message, v)
	row.set_icon(0, get_theme_icon("StatusError" if v.level == "error" else "StatusWarning", "EditorIcons"))
	if not at_side:
		row.set_text(1, v.rule)
	row.collapsed = true
	_row(row, "Why: " + Data.why(v), v)
	if v.has("help"):
		_row(row, "Fix: " + v.help, v)
	if Data.is_tangle(v):
		_fill_later(row, _add_links.bind(row, v))


func _add_links(row: TreeItem, v: Dictionary) -> void:
	for link in Data.links(v):
		var link_row := _row(row, "%s -> %s  (%d)" % [link.from, link.to, link.places.size()], {"path": link.from})
		link_row.collapsed = true
		create_item(link_row)
		_fill_later(link_row, _add_places.bind(link_row, link))


func _add_places(row: TreeItem, link: Dictionary) -> void:
	row.get_child(0).free()
	for r: Dictionary in link.places.slice(0, 100):
		_row(row, "%s:%d %s %s" % [r.path, r.line, Data.VERBS.get(r.mechanism, r.mechanism), r.target], r)


## Thousands of wrapped rows freeze the editor, so a row gets its links when it unfolds.
func _fill_later(row: TreeItem, fill: Callable) -> void:
	row.set_meta("fill", fill)


func _on_unfolded(row: TreeItem) -> void:
	if not row.collapsed and row.has_meta("fill"):
		var fill: Callable = row.get_meta("fill")
		row.remove_meta("fill")
		fill.call_deferred()


func _row(parent: TreeItem, text: String, item: Dictionary) -> TreeItem:
	var row := create_item(parent)
	row.set_text(0, text)
	row.set_autowrap_mode(0, TextServer.AUTOWRAP_WORD_SMART)
	row.set_metadata(0, item)
	return row


func _on_activated() -> void:
	open_wanted.emit(get_selected().get_metadata(0))
