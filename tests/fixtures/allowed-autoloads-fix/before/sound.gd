extends AudioStreamPlayer


func play_effect(effect: AudioStream) -> void:
	stream = effect
	play()
