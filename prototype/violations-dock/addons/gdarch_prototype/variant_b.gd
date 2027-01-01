@tool
extends SplitContainer
## PROTOTYPE B. Rules on one side with their count, the picked rule's lesson and places on the
## other. A single click on a place opens it.

signal open_wanted(item: Dictionary)

const Data := preload("data.gd")

var at_side := false
var by_rule := {}
var rules := ItemList.new()
var lesson := RichTextLabel.new()
var places := Tree.new()


func show_violations(violations: Array) -> void:
	vertical = at_side
	for v: Dictionary in violations:
		by_rule.get_or_add(v.rule, []).append(v)
	var names := by_rule.keys()
	names.sort_custom(func(a: String, b: String) -> bool: return by_rule[a].size() > by_rule[b].size())
	for rule: String in names:
		var first: Dictionary = by_rule[rule][0]
		var icon := get_theme_icon("StatusError" if first.level == "error" else "StatusWarning", "EditorIcons")
		rules.set_item_metadata(rules.add_item("%d  %s" % [by_rule[rule].size(), Data.title(first)], icon), rule)
	rules.custom_minimum_size = Vector2(300, 110) * EditorInterface.get_editor_scale()
	rules.item_selected.connect(func(i: int) -> void: _show_rule(rules.get_item_metadata(i)))
	add_child(rules)

	var right := VBoxContainer.new()
	right.size_flags_horizontal = SIZE_EXPAND_FILL
	right.size_flags_vertical = SIZE_EXPAND_FILL
	add_child(right)
	lesson.fit_content = true
	lesson.bbcode_enabled = true
	lesson.meta_clicked.connect(func(url: Variant) -> void: OS.shell_open(url))
	right.add_child(lesson)
	places.hide_root = true
	places.size_flags_vertical = SIZE_EXPAND_FILL
	places.item_selected.connect(func() -> void: open_wanted.emit(places.get_selected().get_metadata(0)))
	places.item_collapsed.connect(_on_unfolded)
	right.add_child(places)
	rules.select(0)
	_show_rule(names[0])


func _show_rule(rule: String) -> void:
	var first: Dictionary = by_rule[rule][0]
	lesson.text = "[b]%s[/b]  [color=gray]%s[/color]\n%s\n[b]Fix:[/b] %s" % [
		Data.title(first), rule, Data.why(first), first.get("help", "")]
	if first.has("docs_url"):
		lesson.text += "  [url=%s]Read the rule's page[/url]" % first.docs_url
	places.clear()
	var root := places.create_item()
	for v: Dictionary in by_rule[rule]:
		if Data.is_tangle(v):
			_add_tangle(root, v)
		else:
			_row(root, "%s   %s" % [Data.place(v), Data.code(v)], v).set_tooltip_text(0, v.path + "\n" + v.message)


## The loop first, as numbered steps, then the other links.
func _add_tangle(root: TreeItem, v: Dictionary) -> void:
	var links := Data.links(v)
	var loop := Data.loop(v, links)
	var row := _row(root, "%s   %d members, %d links" % [v.path, v.members.size(), links.size()], v)
	for i in loop.size():
		_add_link(row, "%d. " % (i + 1), loop[i])
	var others := links.filter(func(l: Dictionary) -> bool: return not l in loop)
	if others.is_empty():
		return
	var rest := _row(row, "%d other links, smallest first" % others.size(), v)
	rest.collapsed = true
	places.create_item(rest)
	rest.set_meta("fill", func() -> void:
		rest.get_child(0).free()
		for link: Dictionary in others:
			_add_link(rest, "", link))


## A tangle can have thousands of places, so a row gets its children when it unfolds.
func _on_unfolded(row: TreeItem) -> void:
	if not row.collapsed and row.has_meta("fill"):
		var fill: Callable = row.get_meta("fill")
		row.remove_meta("fill")
		fill.call_deferred()


func _add_link(parent: TreeItem, start: String, link: Dictionary) -> void:
	var count: int = link.places.size()
	var row := _row(parent, "%s%s needs %s   %d place%s" % [
		start, link.from.get_file(), link.to.get_file(), count, "" if count == 1 else "s"], link.places[0])
	row.collapsed = true
	places.create_item(row)
	row.set_meta("fill", func() -> void:
		row.get_child(0).free()
		for r: Dictionary in link.places.slice(0, 100):
			_row(row, "%s   %s" % [Data.place(r), Data.code(r)], r).set_tooltip_text(0, r.path + " -> " + r.target))


func _row(parent: TreeItem, text: String, item: Dictionary) -> TreeItem:
	var row := places.create_item(parent)
	row.set_text(0, text)
	row.set_metadata(0, item)
	return row
