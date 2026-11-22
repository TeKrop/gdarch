class_name Card

var debug: Debug


func refresh(hud: Hud) -> void:
	hud.queue_redraw()


func spare() -> Hud:
	return Hud.new() as Hud
