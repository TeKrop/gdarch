@tool
extends VBoxContainer
## PROTOTYPE. The switcher, the summary line and the empty state around the three variants.

signal slot_wanted(slot: EditorDock.DockSlot)

const Data := preload("data.gd")
const VARIANTS := [
	["A: by file, unfolds in place", preload("variant_a.gd"), EditorDock.DOCK_SLOT_BOTTOM],
	["B: by rule, with a lesson", preload("variant_b.gd"), EditorDock.DOCK_SLOT_BOTTOM],
	["C: cards by folder", preload("variant_c.gd"), EditorDock.DOCK_SLOT_RIGHT_UL],
]

var current := 0
var at_side := false
var report := {}
var body: Control
var name_label := Label.new()
var summary := Label.new()
var opened := Label.new()
var accepted := CheckBox.new()
var pretend := CheckBox.new()


func _ready() -> void:
	if body:
		return  # The dock moved to another slot and entered the tree again.
	current = clampi("ABC".find(OS.get_environment("VARIANT")), 0, 2)
	size_flags_vertical = SIZE_EXPAND_FILL
	custom_minimum_size = Vector2(260, 260) * EditorInterface.get_editor_scale()
	_build_switcher()

	var header := HFlowContainer.new()
	add_child(header)
	_button(header, "Check again", refresh)
	accepted.text = "Show accepted"
	accepted.tooltip_text = "Also list the violations the baseline accepts"
	accepted.toggled.connect(func(_on: bool) -> void: draw_report())
	header.add_child(accepted)
	header.add_child(summary)

	body = PanelContainer.new()
	body.size_flags_vertical = SIZE_EXPAND_FILL
	add_child(body)
	_show_variant(0)
	refresh()


func _build_switcher() -> void:
	var panel := PanelContainer.new()
	var style := StyleBoxFlat.new()
	style.bg_color = Color("5b2a86")
	style.set_content_margin_all(4)
	panel.add_theme_stylebox_override("panel", style)
	add_child(panel)
	var bar := HFlowContainer.new()
	panel.add_child(bar)
	_button(bar, "<", _show_variant.bind(-1))
	bar.add_child(name_label)
	_button(bar, ">", _show_variant.bind(1))
	_button(bar, "Bottom / side", _swap_slot)
	pretend.text = "Pretend it's clean"
	pretend.toggled.connect(func(_on: bool) -> void: draw_report())
	bar.add_child(pretend)
	bar.add_child(opened)


func _button(parent: Control, text: String, action: Callable) -> void:
	var button := Button.new()
	button.text = text
	button.pressed.connect(action)
	parent.add_child(button)


func _show_variant(step: int) -> void:
	current = posmod(current + step, VARIANTS.size())
	name_label.text = "PROTOTYPE  " + VARIANTS[current][0]
	_want_slot(VARIANTS[current][2])
	draw_report()


func _swap_slot() -> void:
	_want_slot(EditorDock.DOCK_SLOT_BOTTOM if at_side else EditorDock.DOCK_SLOT_RIGHT_UL)
	draw_report()


func _want_slot(slot: EditorDock.DockSlot) -> void:
	at_side = slot != EditorDock.DOCK_SLOT_BOTTOM
	slot_wanted.emit.call_deferred(slot)


func refresh() -> void:
	summary.text = "Checking..."
	report = await Data.check(get_tree())
	draw_report()


func draw_report() -> void:
	for child in body.get_children():
		child.queue_free()
	if report.is_empty():
		return
	if report.has("error"):
		summary.text = "gdarch didn't run"
		_message(report.error)
		return
	var all: Array = [] if pretend.button_pressed else report.violations
	var shown := all.filter(func(v: Dictionary) -> bool: return accepted.button_pressed or not v.baselined)
	var hidden := all.size() - shown.size()
	summary.text = "%d violations, %d files checked" % [shown.size(), report.summary.files]
	if hidden > 0:
		summary.text += ", %d accepted by the baseline" % hidden
	if shown.is_empty():
		_clean(hidden)
		return
	var variant: Control = VARIANTS[current][1].new()
	variant.at_side = at_side
	variant.open_wanted.connect(func(item: Dictionary) -> void: opened.text = "Opened " + Data.open(item))
	body.add_child(variant)
	variant.show_violations(shown)


func _message(text: String) -> void:
	var label := Label.new()
	label.text = text
	label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	body.add_child(label)


## Nothing to report: a green check, a title, then what was checked.
func _clean(hidden: int) -> void:
	var box := VBoxContainer.new()
	box.alignment = BoxContainer.ALIGNMENT_CENTER
	body.add_child(box)
	var icon := TextureRect.new()
	icon.texture = get_theme_icon("StatusSuccess", "EditorIcons")
	icon.custom_minimum_size = Vector2(48, 48) * EditorInterface.get_editor_scale()
	icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	box.add_child(icon)
	var lines := ["No violations", "%d files checked with gdarch %s" % [report.summary.files, report.version]]
	if hidden:
		lines.append("The baseline accepts %d older violations. Tick \"Show accepted\" to read them." % hidden)
	for i in lines.size():
		var label := Label.new()
		label.text = lines[i]
		label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		if i == 0:
			label.add_theme_font_size_override("font_size", int(get_theme_default_font_size() * 1.5))
			label.add_theme_color_override("font_color", get_theme_color("success_color", "Editor"))
		box.add_child(label)
