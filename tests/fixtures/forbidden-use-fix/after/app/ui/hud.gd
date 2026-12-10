extends CanvasLayer


func _ready() -> void:
	Score.changed.connect(show_points)


func show_points(points: int) -> void:
	print(points)
