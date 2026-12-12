extends Node


func _ready() -> void:
	get_tree().create_timer(
		1.0
	)
	var s := "print(1)"
	get_node("A").play()
	get_node("B").play()
	$Anim.play()
	print(s)  # print(s)
	self.print_rich(s)
	timeout.connect(print)
