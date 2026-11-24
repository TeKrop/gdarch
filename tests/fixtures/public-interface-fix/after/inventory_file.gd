class_name InventoryFile
extends RefCounted


static func save(inventory: Inventory, path: String) -> void:
	var file := FileAccess.open(path, FileAccess.WRITE)
	file.store_var(inventory.items)


static func load_into(inventory: Inventory, path: String) -> void:
	var file := FileAccess.open(path, FileAccess.READ)
	inventory.items.assign(file.get_var())
