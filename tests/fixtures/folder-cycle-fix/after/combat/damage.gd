class_name Damage
extends Node


static func color_for(amount: int) -> Color:
	return Palette.HURT if amount > 0 else Palette.HEAL
