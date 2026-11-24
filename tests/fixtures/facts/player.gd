class_name Player
extends Actor

signal died
const Bullet = preload("res://weapons/bullet.gd")
enum State { IDLE, RUN }
@export var speed := 10.0
static var count := 0
var _health: Health
var gun = load("weapons/gun.gd")


func shoot(target: Enemy) -> Projectile:
	if target is Boss:
		return Bullet.new()
	return Rocket.new() as Projectile


static func make() -> Player:
	return Player.new()


func _ready() -> void:
	var Health = 3
	print(Health, State.IDLE)
	var path := "res://weapons/bullet.gd"
	load(path)
	$Gun/Muzzle.show()
	owner.get_node("Hud").show()


class Inner extends "res://weapons/bullet.gd":
	var item: Item

	func _use(Item) -> void:
		Item.call("x")
		var f := func(Rocket): return Rocket
