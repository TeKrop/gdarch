class_name Audio
extends RefCounted


static func play(event: String) -> void:
	FmodApi.play(event)
