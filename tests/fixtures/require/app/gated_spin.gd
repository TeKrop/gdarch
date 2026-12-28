extends CanvasItem

var _angle := 0.0


func _ready() -> void:
	visibility_changed.connect(_sync_spin)


func _sync_spin() -> void:
	self.set_process(is_visible_in_tree())


func _process(delta: float) -> void:
	_angle += delta
