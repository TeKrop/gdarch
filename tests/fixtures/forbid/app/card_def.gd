extends Resource

const LIMIT := 3

@export var title := ""
@export_range(0, 9) var cost := 0
@export
var art := ""
@export_group("State")
var face_up := false
@onready var label := 1
static var made := 0
var total: int:
	get:
		return cost


static func _unhandled_key_input(_event: InputEvent) -> void:
	var local := LIMIT
	made += local


class Front:
	@export var text := ""
	var seen := false

	func _input(event: InputEvent) -> void:
		for step in 2:
			var inner := step
			seen = event.is_pressed() and inner > 0


class Back:
	func _input(event: InputEvent) -> void:
		Front.new()._input(event)
