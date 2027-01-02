extends Node

var board: Node
var game: Node


func _ready() -> void:
	self.board.piles[1][0] = null
	board.piles += [1]
	board.piles.append(
		1
	)
	board.set("piles", [])
	$Board.stock = []
	game.board.piles = []
	board.piles[0].size = 1
	if board.piles == [] or board.piles.size() == 1:
		pass
