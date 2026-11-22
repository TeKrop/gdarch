extends ProgressBar


func show_hit(amount: int) -> void:
	value -= amount
	modulate = Damage.color_for(amount)
