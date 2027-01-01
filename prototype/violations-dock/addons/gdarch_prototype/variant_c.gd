@tool
extends ScrollContainer
## PROTOTYPE C. Cards to read from top to bottom: tangles first, then one fold per folder. A card
## shows the code. Only its links open a file.

signal open_wanted(item: Dictionary)

const Data := preload("data.gd")

var at_side := false


func show_violations(violations: Array) -> void:
	horizontal_scroll_mode = SCROLL_MODE_DISABLED
	var list := VBoxContainer.new()
	list.size_flags_horizontal = SIZE_EXPAND_FILL
	add_child(list)
	var tangles := violations.filter(Data.is_tangle)
	if tangles:
		_add_fold(list, "Tangles", tangles, false)
	var folders := {}
	for v: Dictionary in violations:
		if not Data.is_tangle(v):
			folders.get_or_add(v.path.get_base_dir(), []).append(v)
	for folder: String in folders:
		_add_fold(list, folder if folder else "res://", folders[folder], not tangles.is_empty())


func _add_fold(list: Control, text: String, violations: Array, folded: bool) -> void:
	var fold := FoldableContainer.new()
	fold.title = "%s  (%d)" % [text, violations.size()]
	fold.folded = true
	var cards := VBoxContainer.new()
	fold.add_child(cards)
	# Hundreds of cards are slow to build, so a fold builds its own when it opens.
	fold.folding_changed.connect(func(is_folded: bool) -> void:
		if not is_folded and cards.get_child_count() == 0:
			for v: Dictionary in violations:
				_add_card(cards, v))
	list.add_child(fold)
	if not folded:
		fold.expand()


func _add_card(cards: Control, v: Dictionary) -> void:
	var panel := PanelContainer.new()
	panel.add_theme_stylebox_override("panel", get_theme_stylebox("panel", "Panel"))
	cards.add_child(panel)
	var text := RichTextLabel.new()
	text.fit_content = true
	text.bbcode_enabled = true
	panel.add_child(text)
	# A click on a link gives its index in `targets`.
	var targets: Array[Dictionary] = []
	text.meta_clicked.connect(func(meta: Variant) -> void:
		if str(meta) == "more":
			text.text = _card_text(v, targets, true)
		else:
			open_wanted.emit(targets[int(str(meta))]))
	text.text = _card_text(v, targets, false)


func _card_text(v: Dictionary, targets: Array[Dictionary], full: bool) -> String:
	targets.clear()
	var color := "tomato" if v.level == "error" else "gold"
	var out := "[color=%s]●[/color] [b]%s[/b]\n" % [color, Data.title(v)]
	if Data.is_tangle(v):
		out += _loop_text(v, targets, full)
	else:
		out += "%s\n[code]%s[/code]\n" % [_link(Data.place(v), v, targets), _escape(Data.code(v))]
	if full:
		out += "%s\n[b]Fix:[/b] %s" % [Data.why(v), _escape(v.get("help", v.message))]
	else:
		out += "[url=more]Why, and how to fix it[/url]"
	return out


## The loop drawn downwards. Each arrow names one place to look at.
func _loop_text(v: Dictionary, targets: Array[Dictionary], full: bool) -> String:
	var links := Data.links(v)
	var loop := Data.loop(v, links)
	var out := ""
	for link in loop:
		var r: Dictionary = link.places[0]
		out += "%s\n    ↓ %s" % [_link(link.from, {"path": link.from}, targets), _link(Data.place(r), r, targets)]
		out += " %s %s" % [Data.VERBS.get(r.mechanism, r.mechanism), r.target.get_file()]
		out += " [color=gray]+%d[/color]\n" % (link.places.size() - 1) if link.places.size() > 1 else "\n"
	if loop:
		out += "%s, back to the start\n" % loop[0].from
	if links.size() > loop.size():
		out += "[color=gray]%d members and %d links in all.[/color]\n" % [v.members.size(), links.size()]
	if full:
		out += "[b]Smallest links, the cheapest to cut:[/b]\n"
		for link in links.slice(0, 5):
			var r: Dictionary = link.places[0]
			out += "%s -> %s, %d at %s\n" % [link.from.get_file(), link.to.get_file(), link.places.size(), _link(Data.place(r), r, targets)]
	return out


func _link(text: String, item: Dictionary, targets: Array[Dictionary]) -> String:
	targets.append(item)
	return "[url=%d]%s[/url]" % [targets.size() - 1, text]


func _escape(text: String) -> String:
	return text.replace("[", "[lb]")
